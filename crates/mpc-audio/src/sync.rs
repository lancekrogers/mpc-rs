//! MIDI clock and time code out from the audio clock. The engine stamps each message with the
//! frame it belongs to and pushes it into a lock-free ring; each callback also publishes when
//! its first frame will be heard, so the MIDI output thread can turn frames into times.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use mpc_core::midi_sync::{BlockTransport, ClockGen, FULL_FRAME_LEN, MtcGen};
use mpc_core::seq::SeqState;

/// Clock messages waiting for the output thread (about 20 s of clock at 300 BPM).
pub const CLOCK_RING: usize = 4096;

/// A clock message and the output frame it belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClockMsg {
    pub frame: u64,
    pub len: u8,
    pub bytes: [u8; FULL_FRAME_LEN],
    /// A Note On whose Note Off the output thread sends this many frames later (0: none).
    pub off_after: u32,
}

impl ClockMsg {
    pub fn new(frame: u64, message: &[u8], off_after: u32) -> Self {
        let mut bytes = [0u8; FULL_FRAME_LEN];
        let len = message.len().min(FULL_FRAME_LEN);
        bytes[..len].copy_from_slice(&message[..len]);
        Self {
            frame,
            len: len as u8,
            bytes,
            off_after,
        }
    }

    pub fn bytes(&self) -> &[u8] {
        &self.bytes[..self.len as usize]
    }
}

/// Where output frames are in time, published by the audio callback.
#[derive(Debug)]
pub struct ClockShared {
    epoch: Instant,
    rate: u32,
    version: AtomicU64,
    frame: AtomicU64,
    nanos: AtomicU64,
    enabled: AtomicBool,
    mtc: AtomicBool,
    dropped: AtomicU64,
    pub(crate) pads: crate::pad_notes::PadOut,
}

impl ClockShared {
    fn new(rate: u32) -> Self {
        Self {
            epoch: Instant::now(),
            rate: rate.max(1),
            version: AtomicU64::new(0),
            frame: AtomicU64::new(0),
            nanos: AtomicU64::new(0),
            enabled: AtomicBool::new(false),
            mtc: AtomicBool::new(false),
            dropped: AtomicU64::new(0),
            pads: crate::pad_notes::PadOut::default(),
        }
    }

    /// MIDI Sync Out on or off; off sends nothing (not even Stop).
    pub fn set_enabled(&self, on: bool) {
        self.enabled.store(on, Ordering::Relaxed);
    }

    pub fn enabled(&self) -> bool {
        self.enabled.load(Ordering::Relaxed)
    }

    /// MIDI Sync Out MTC: time code instead of clock.
    pub fn set_mtc(&self, on: bool) {
        self.mtc.store(on, Ordering::Relaxed);
    }

    pub fn mtc(&self) -> bool {
        self.mtc.load(Ordering::Relaxed)
    }

    /// Times the audio callback has said when its frames are heard.
    pub fn anchors(&self) -> u64 {
        self.version.load(Ordering::Relaxed) / 2
    }

    /// Messages lost because the output thread fell behind.
    pub fn dropped(&self) -> u64 {
        self.dropped.load(Ordering::Relaxed)
    }

    /// Frame `frame` is heard at `at` (callers: the audio callback, or a test).
    pub fn anchor(&self, frame: u64, at: Instant) {
        let nanos = at.saturating_duration_since(self.epoch).as_nanos() as u64;
        self.version.fetch_add(1, Ordering::AcqRel);
        self.frame.store(frame, Ordering::Relaxed);
        self.nanos.store(nanos, Ordering::Relaxed);
        self.version.fetch_add(1, Ordering::AcqRel);
    }

    /// When output frame `frame` is heard, from the last anchor; None before the first.
    pub fn due(&self, frame: u64) -> Option<Instant> {
        loop {
            let v = self.version.load(Ordering::Acquire);
            if v == 0 {
                return None;
            }
            if v % 2 == 1 {
                std::hint::spin_loop();
                continue;
            }
            let (f, n) = (
                self.frame.load(Ordering::Relaxed),
                self.nanos.load(Ordering::Relaxed),
            );
            std::sync::atomic::fence(Ordering::Acquire);
            if self.version.load(Ordering::Relaxed) != v {
                continue;
            }
            let offset = (frame as f64 - f as f64) / self.rate as f64;
            let at = n as f64 / 1e9 + offset;
            return Some(self.epoch + Duration::from_secs_f64(at.max(0.0)));
        }
    }
}

/// The audio side: owned by the engine.
pub struct ClockOut {
    generator: ClockGen,
    time_code: MtcGen,
    tx: rtrb::Producer<ClockMsg>,
    shared: Arc<ClockShared>,
    rate: u32,
    rendered: u64,
    /// The first frame of the block `block` saw last.
    pub(crate) base: u64,
    /// Sequenced Note On pads sounding on the MIDI output: their note, or `NO_NOTE`.
    pub(crate) held: [u8; mpc_core::PAD_COUNT],
    pub(crate) held_channel: u8,
    anchored: bool,
}

/// The output thread's side.
pub struct ClockFeed {
    pub rx: rtrb::Consumer<ClockMsg>,
    pub shared: Arc<ClockShared>,
}

/// A clock for an engine rendering at `rate`; enable it with `ClockShared::set_enabled`.
pub fn clock_pair(rate: u32) -> (ClockOut, ClockFeed) {
    let (tx, rx) = rtrb::RingBuffer::new(CLOCK_RING);
    let shared = Arc::new(ClockShared::new(rate));
    (
        ClockOut {
            generator: ClockGen::new(rate),
            time_code: MtcGen::new(rate),
            tx,
            shared: shared.clone(),
            rate,
            rendered: 0,
            base: 0,
            held: [crate::pad_notes::NO_NOTE; mpc_core::PAD_COUNT],
            held_channel: 0,
            anchored: false,
        },
        ClockFeed { rx, shared },
    )
}

impl ClockOut {
    pub fn shared(&self) -> &Arc<ClockShared> {
        &self.shared
    }

    pub(crate) fn push(&mut self, msg: ClockMsg) {
        if self.tx.push(msg).is_err() {
            self.shared.dropped.fetch_add(1, Ordering::Relaxed);
        }
    }

    pub(crate) fn rate(&self) -> u32 {
        self.rate
    }

    /// The device callback starts outputting frame `frame`, heard after `latency` frames.
    /// Only the first call of a callback counts: later chunks of the same buffer would
    /// stamp later frames with the same time.
    pub fn begin_callback(&mut self, frame: u64, latency: u32) {
        if self.anchored {
            return;
        }
        self.anchored = true;
        let at = Instant::now() + Duration::from_secs_f64(latency as f64 / self.rate as f64);
        self.shared.anchor(frame, at);
    }

    pub fn end_callback(&mut self) {
        self.anchored = false;
    }

    /// One rendered block of `frames`, with the transport it starts with.
    pub fn block(&mut self, state: &SeqState, frames: usize) {
        let base = self.rendered;
        self.base = base;
        self.rendered += frames as u64;
        let (clock, mtc) = (self.shared.enabled(), self.shared.mtc());
        if !clock && !mtc {
            return;
        }
        let t = BlockTransport {
            playing: state.playing,
            count_in: state.count_in,
            tick: state.tick,
            bpm: state.bpm,
        };
        let Self {
            generator,
            time_code,
            tx,
            shared,
            ..
        } = self;
        let mut emit = |f: u32, m: &[u8]| {
            if tx.push(ClockMsg::new(base + f as u64, m, 0)).is_err() {
                shared.dropped.fetch_add(1, Ordering::Relaxed);
            }
        };
        if mtc {
            time_code.block(t, frames, &mut emit);
        } else {
            generator.block(t, frames, &mut emit);
        }
    }
}
