//! MIDI output on its own thread: clock messages and sequenced pad notes at the time their
//! frame is heard (a one-shot's Note Off after its length), live pad notes and MIDI Thru as
//! soon as they come. Nothing here runs on the audio thread.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use mpc_core::midi_sync::PadMidiOut;

use crate::sync::{ClockFeed, ClockMsg};

/// Longest wait before the thread looks for pad notes again.
const IDLE: Duration = Duration::from_millis(1);

/// Where MIDI bytes go: an OS port, the app's virtual port, or a fake in tests.
pub trait MidiSink: Send {
    fn send(&mut self, message: &[u8]) -> Result<(), String>;
}

/// Counters of the output thread.
#[derive(Debug, Default)]
pub struct OutStats {
    sent: AtomicU64,
    errors: AtomicU64,
    late_us: AtomicU64,
}

impl OutStats {
    pub fn sent(&self) -> u64 {
        self.sent.load(Ordering::Relaxed)
    }
    pub fn errors(&self) -> u64 {
        self.errors.load(Ordering::Relaxed)
    }
    /// The latest a clock message has gone out after its time, in microseconds.
    pub fn worst_late_us(&self) -> u64 {
        self.late_us.load(Ordering::Relaxed)
    }
}

/// Pad notes for a channel and a Pad MIDI Out setting.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PadNotes {
    /// 0-15.
    pub channel: u8,
    pub mode: PadMidiOut,
}

impl PadNotes {
    /// Whether a pad with or without a sample sends notes.
    pub fn sends(&self, has_sample: bool) -> bool {
        match self.mode {
            PadMidiOut::Never => false,
            PadMidiOut::Always => true,
            PadMidiOut::Empty => !has_sample,
        }
    }
}

/// The handle: send now, or let the clock feed run; stops the thread when dropped.
pub struct MidiOut {
    tx: Option<mpsc::Sender<Vec<u8>>>,
    stats: Arc<OutStats>,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl MidiOut {
    /// Starts the output thread; `clock` may be None when nothing sends clock.
    pub fn spawn(sink: Box<dyn MidiSink>, clock: Option<ClockFeed>) -> std::io::Result<MidiOut> {
        let (tx, rx) = mpsc::channel();
        let stats = Arc::new(OutStats::default());
        let stop = Arc::new(AtomicBool::new(false));
        let (st, flag) = (stats.clone(), stop.clone());
        let thread = std::thread::Builder::new()
            .name("midi-out".into())
            .spawn(move || run(sink, clock, rx, st, flag))?;
        Ok(MidiOut {
            tx: Some(tx),
            stats,
            stop,
            thread: Some(thread),
        })
    }

    /// Bytes to send as soon as possible (pad notes, MIDI Thru).
    pub fn send(&self, message: &[u8]) {
        if let Some(tx) = &self.tx {
            let _ = tx.send(message.to_vec());
        }
    }

    /// A sender for another thread (the MIDI input's Thru).
    pub fn sender(&self) -> Option<mpsc::Sender<Vec<u8>>> {
        self.tx.clone()
    }

    /// A pad hit: a Note On on `notes.channel`, when Pad MIDI Out lets this pad send.
    pub fn pad_hit(&self, notes: PadNotes, note: u8, velocity: u8, has_sample: bool) {
        if notes.sends(has_sample) && velocity > 0 {
            self.send(&[
                0x90 | (notes.channel & 0x0F),
                note & 0x7F,
                velocity.min(127),
            ]);
        }
    }

    pub fn pad_release(&self, notes: PadNotes, note: u8, has_sample: bool) {
        if notes.sends(has_sample) {
            self.send(&[0x80 | (notes.channel & 0x0F), note & 0x7F, 0]);
        }
    }

    pub fn stats(&self) -> &Arc<OutStats> {
        &self.stats
    }
}

impl Drop for MidiOut {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        self.tx = None;
        if let Some(t) = self.thread.take() {
            t.thread().unpark();
            let _ = t.join();
        }
    }
}

fn run(
    mut sink: Box<dyn MidiSink>,
    mut clock: Option<ClockFeed>,
    rx: mpsc::Receiver<Vec<u8>>,
    stats: Arc<OutStats>,
    stop: Arc<AtomicBool>,
) {
    let send = |sink: &mut Box<dyn MidiSink>, m: &[u8]| match sink.send(m) {
        Ok(()) => stats.sent.fetch_add(1, Ordering::Relaxed),
        Err(_) => stats.errors.fetch_add(1, Ordering::Relaxed),
    };
    let mut queue: Vec<ClockMsg> = Vec::new();
    let insert = |queue: &mut Vec<ClockMsg>, msg: ClockMsg| {
        let at = queue.partition_point(|m| m.frame <= msg.frame);
        queue.insert(at, msg);
    };
    while !stop.load(Ordering::Relaxed) {
        while let Ok(m) = rx.try_recv() {
            send(&mut sink, &m);
        }
        let mut wait = IDLE;
        if let Some(feed) = &mut clock {
            while let Ok(msg) = feed.rx.pop() {
                insert(&mut queue, msg);
            }
            while let Some(&msg) = queue.first() {
                let now = Instant::now();
                let due = feed.shared.due(msg.frame).unwrap_or(now);
                if due > now {
                    wait = wait.min(due - now);
                    break;
                }
                let late = (now - due).as_micros() as u64;
                stats.late_us.fetch_max(late, Ordering::Relaxed);
                queue.remove(0);
                send(&mut sink, msg.bytes());
                if msg.off_after > 0 {
                    let [status, note, _] = msg.bytes;
                    insert(
                        &mut queue,
                        ClockMsg {
                            frame: msg.frame + msg.off_after as u64,
                            len: 3,
                            bytes: [0x80 | (status & 0x0F), note, 0],
                            off_after: 0,
                        },
                    );
                }
            }
        }
        std::thread::park_timeout(wait);
    }
}
