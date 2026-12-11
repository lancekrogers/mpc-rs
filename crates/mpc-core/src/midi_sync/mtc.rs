//! MIDI Time Code at 30 frames per second, non-drop: quarter-frame messages generated from
//! the audio clock, and a follower that turns them back into a position and a transport.
//! Positions are seconds of playing from the start of the sequence. No allocation.

use super::TICKS_PER_QUARTER;
use super::clock_out::BlockTransport;

pub const FPS: u32 = 30;
/// The rate code in the hours byte: 30 fps non-drop.
const RATE_CODE: u8 = 3;
const QUARTERS_PER_SECOND: f64 = (FPS * 4) as f64;
/// The transport stops when no quarter frame came for this long.
pub const MTC_GAP_US: u64 = 250_000;
/// A full-frame (locate) message: `F0 7F 7F 01 01 hh mm ss ff F7`.
pub const FULL_FRAME_LEN: usize = 10;

fn hmsf(frame: u64) -> [u8; 4] {
    let fps = FPS as u64;
    let secs = frame / fps;
    [
        ((secs / 3600) % 24) as u8,
        ((secs / 60) % 60) as u8,
        (secs % 60) as u8,
        (frame % fps) as u8,
    ]
}

/// The full-frame message for a position.
pub fn full_frame(seconds: f64) -> [u8; FULL_FRAME_LEN] {
    let [h, m, s, f] = hmsf((seconds.max(0.0) * FPS as f64 + 1e-6).floor() as u64);
    [
        0xF0,
        0x7F,
        0x7F,
        0x01,
        0x01,
        RATE_CODE << 5 | h,
        m,
        s,
        f,
        0xF7,
    ]
}

/// Quarter frame `q` (counted from zero time): piece `q % 8` of the time at its group's start.
pub fn quarter_frame(q: u64) -> [u8; 2] {
    let piece = (q % 8) as u8;
    let [h, m, s, f] = hmsf((q - piece as u64) / 4);
    let nibble = match piece {
        0 => f & 0x0F,
        1 => f >> 4,
        2 => s & 0x0F,
        3 => s >> 4,
        4 => m & 0x0F,
        5 => m >> 4,
        6 => h & 0x0F,
        _ => (h >> 4) & 1 | RATE_CODE << 1,
    };
    [0xF1, piece << 4 | nibble]
}

/// Seconds from the sequence start for a tick at a steady tempo.
pub fn seconds_at(tick: f64, bpm: f64) -> f64 {
    if bpm > 0.0 {
        tick.max(0.0) * 60.0 / (bpm * TICKS_PER_QUARTER)
    } else {
        0.0
    }
}

/// Ticks for seconds of playing at a steady tempo.
pub fn ticks_at(seconds: f64, bpm: f64) -> f64 {
    seconds * bpm * TICKS_PER_QUARTER / 60.0
}

/// Sends MTC while the transport runs: a full frame where it starts, then quarter frames.
#[derive(Debug, Clone)]
pub struct MtcGen {
    rate: f64,
    running: bool,
    next: u64,
    /// Frames from the block start to the next quarter frame.
    until: f64,
}

impl MtcGen {
    pub fn new(rate: u32) -> Self {
        Self {
            rate: rate.max(1) as f64,
            running: false,
            next: 0,
            until: 0.0,
        }
    }

    /// `emit(frame_in_block, message)`, as `ClockGen::block`.
    pub fn block(&mut self, t: BlockTransport, frames: usize, mut emit: impl FnMut(u32, &[u8])) {
        let run = t.playing && !t.count_in;
        if run && !self.running {
            let secs = seconds_at(t.tick, t.bpm);
            emit(0, &full_frame(secs));
            let q = (secs * QUARTERS_PER_SECOND).ceil();
            self.next = q as u64;
            self.until = (q / QUARTERS_PER_SECOND - secs) * self.rate;
        }
        self.running = run;
        if !run {
            return;
        }
        let step = self.rate / QUARTERS_PER_SECOND;
        while self.until < frames as f64 {
            emit(self.until.max(0.0) as u32, &quarter_frame(self.next));
            self.next += 1;
            self.until += step;
        }
        self.until -= frames as f64;
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MtcAction {
    /// Quarter frames began: play from this many seconds.
    Start(f64),
    /// Where the master is now, in seconds (every two frames while running).
    Position(f64),
    /// A full frame while stopped: move the playhead here.
    Locate(f64),
    Stop,
}

/// Follows MTC at any of its four rates: eight quarter frames in order give a time; the
/// first one after a pause starts the transport, and a pause of `MTC_GAP_US` stops it.
#[derive(Debug, Clone, Default)]
pub struct MtcFollower {
    pieces: [u8; 8],
    have: u8,
    quarter: bool,
    sysex: [u8; FULL_FRAME_LEN],
    sysex_len: usize,
    in_sysex: bool,
    last_us: Option<u64>,
    running: bool,
}

/// One frame in seconds at rate code `rate` (0: 24, 1: 25, 2: 29.97 drop-frame, 3: 30).
fn frame_seconds(rate: u8) -> f64 {
    match rate & 3 {
        0 => 1.0 / 24.0,
        1 => 1.0 / 25.0,
        2 => 1001.0 / 30_000.0,
        _ => 1.0 / 30.0,
    }
}

/// Seconds of real time for a time code label at rate code `rate`.
fn decode(rate: u8, h: u8, m: u8, s: u8, f: u8) -> f64 {
    let (h, m, s, f) = (
        (h & 0x1F) as u64,
        (m & 0x3F) as u64,
        (s & 0x3F) as u64,
        f as u64,
    );
    let whole = h * 3600 + m * 60 + s;
    if rate & 3 == 2 {
        let minutes = h * 60 + m;
        let frame = (whole * 30 + f).saturating_sub(2 * (minutes - minutes / 10));
        return frame as f64 * frame_seconds(2);
    }
    whole as f64 + f as f64 * frame_seconds(rate)
}

impl MtcFollower {
    pub fn running(&self) -> bool {
        self.running
    }

    pub fn feed(&mut self, time_us: u64, bytes: &[u8], mut act: impl FnMut(MtcAction)) {
        for &b in bytes {
            match b {
                0xF8..=0xFF => {}
                0xF1 => {
                    self.quarter = true;
                    self.in_sysex = false;
                }
                0xF0 => {
                    self.quarter = false;
                    self.in_sysex = true;
                    self.sysex[0] = b;
                    self.sysex_len = 1;
                }
                0xF7 => {
                    if self.in_sysex && self.sysex_len == FULL_FRAME_LEN - 1 {
                        self.full_frame(&mut act);
                    }
                    self.in_sysex = false;
                }
                0x80..=0xF6 => {
                    self.quarter = false;
                    self.in_sysex = false;
                }
                _ if self.quarter => {
                    self.quarter = false;
                    self.piece(time_us, b, &mut act);
                }
                _ if self.in_sysex && self.sysex_len < FULL_FRAME_LEN => {
                    self.sysex[self.sysex_len] = b;
                    self.sysex_len += 1;
                }
                _ => {}
            }
        }
    }

    /// No quarter frame since `MTC_GAP_US` before `time_us`: the master stopped.
    pub fn idle(&mut self, time_us: u64, mut act: impl FnMut(MtcAction)) {
        if self.running
            && self
                .last_us
                .is_some_and(|t| time_us.saturating_sub(t) > MTC_GAP_US)
        {
            self.running = false;
            self.have = 0;
            act(MtcAction::Stop);
        }
    }

    fn full_frame(&mut self, act: &mut impl FnMut(MtcAction)) {
        let x = &self.sysex;
        if x[1] != 0x7F || x[3] != 0x01 || x[4] != 0x01 {
            return;
        }
        let secs = decode(x[5] >> 5, x[5], x[6], x[7], x[8]);
        act(if self.running {
            MtcAction::Position(secs)
        } else {
            MtcAction::Locate(secs)
        });
    }

    fn piece(&mut self, time_us: u64, data: u8, act: &mut impl FnMut(MtcAction)) {
        let piece = data >> 4 & 7;
        self.pieces[piece as usize] = data & 0x0F;
        self.have = if piece == 0 {
            1
        } else if self.have & (1 << (piece - 1)) != 0 {
            self.have | 1 << piece
        } else {
            0
        };
        if self
            .last_us
            .is_some_and(|t| time_us.saturating_sub(t) > MTC_GAP_US)
        {
            self.running = false;
        }
        self.last_us = Some(time_us);
        if self.have != 0xFF {
            return;
        }
        self.have = 0;
        let p = &self.pieces;
        let rate = p[7] >> 1;
        let secs = decode(
            rate,
            p[6] | (p[7] & 1) << 4,
            p[4] | p[5] << 4,
            p[2] | p[3] << 4,
            p[0] | p[1] << 4,
        ) + 1.75 * frame_seconds(rate);
        if self.running {
            act(MtcAction::Position(secs));
        } else {
            self.running = true;
            act(MtcAction::Start(secs));
        }
    }
}
