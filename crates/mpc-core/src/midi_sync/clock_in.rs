//! Following an external MIDI clock: Start, Stop, Continue and Song Position become
//! transport actions, and the tempo is a least-squares fit over the last pulses, so the
//! jitter of single pulses averages out. Start and Continue take effect on the next pulse,
//! the master's downbeat. Fixed-size state; never allocates.

use super::{PPQ_PER_PULSE, PULSES_PER_QUARTER};

/// Pulses the tempo is fitted over (four beats).
pub const FIT_PULSES: usize = 96;
/// Pulses needed before a tempo is given (one beat).
pub const MIN_PULSES: usize = PULSES_PER_QUARTER;
/// Tempos are sent rounded to this, which bounds the time-stretch renders a tempo needs.
pub const BPM_STEP: f64 = 0.1;
/// A tempo is sent again only when the fit moved this far from the last one sent.
pub const BPM_HYSTERESIS: f64 = 0.75 * BPM_STEP;
/// A pause this long between pulses starts the fit afresh.
pub const GAP_US: u64 = 500_000;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SyncAction {
    /// Play from the start.
    Start,
    /// Play on from the playhead (after `Locate` when a Song Position came first).
    Continue,
    Stop,
    /// Move the playhead to this tick (960 per quarter).
    Locate(f64),
    Bpm(f64),
}

#[derive(Debug, Clone)]
pub struct ClockFollower {
    times: [f64; FIT_PULSES],
    count: usize,
    next: usize,
    last_us: Option<u64>,
    sent_bpm: Option<f64>,
    running: bool,
    /// Pulses since Start or Continue, and the tick they count from.
    pulses: u64,
    from_tick: f64,
    song_position: Option<f64>,
    pending: Option<SyncAction>,
    sysex: bool,
    common: u8,
    data: [u8; 2],
    have: u8,
}

impl Default for ClockFollower {
    fn default() -> Self {
        Self {
            times: [0.0; FIT_PULSES],
            count: 0,
            next: 0,
            last_us: None,
            sent_bpm: None,
            running: false,
            pulses: 0,
            from_tick: 0.0,
            song_position: None,
            pending: None,
            sysex: false,
            common: 0,
            data: [0; 2],
            have: 0,
        }
    }
}

impl ClockFollower {
    pub fn running(&self) -> bool {
        self.running
    }

    /// The fitted tempo, once enough pulses arrived.
    pub fn bpm(&self) -> Option<f64> {
        let n = self.count;
        if n < MIN_PULSES {
            return None;
        }
        let (mut sx, mut sy, mut sxx, mut sxy) = (0.0, 0.0, 0.0, 0.0);
        let first = (self.next + FIT_PULSES - n) % FIT_PULSES;
        let t0 = self.times[first];
        for k in 0..n {
            let x = k as f64;
            let y = self.times[(first + k) % FIT_PULSES] - t0;
            sx += x;
            sy += y;
            sxx += x * x;
            sxy += x * y;
        }
        let nf = n as f64;
        let slope = (nf * sxy - sx * sy) / (nf * sxx - sx * sx);
        (slope > 0.0).then(|| 60e6 / (slope * PULSES_PER_QUARTER as f64))
    }

    /// Where the master is, in ticks: the first pulse after Start or Continue is the
    /// position it started from.
    pub fn master_tick(&self) -> f64 {
        self.from_tick + self.pulses.saturating_sub(1) as f64 * PPQ_PER_PULSE
    }

    /// Pulses since Start or Continue.
    pub fn pulses(&self) -> u64 {
        self.pulses
    }

    /// Raw bytes as they came (real-time bytes may sit inside other messages); `time_us`
    /// is the driver's timestamp for the bytes.
    pub fn feed(&mut self, time_us: u64, bytes: &[u8], mut act: impl FnMut(SyncAction)) {
        for &b in bytes {
            self.byte(time_us, b, &mut act);
        }
    }

    fn byte(&mut self, time_us: u64, b: u8, act: &mut impl FnMut(SyncAction)) {
        match b {
            0xF8 => self.pulse(time_us, act),
            0xFA => {
                self.song_position = None;
                self.begin(0.0);
                self.pending = Some(SyncAction::Start);
            }
            0xFB => {
                let from = self.song_position.take();
                if let Some(tick) = from {
                    act(SyncAction::Locate(tick));
                }
                self.begin(from.unwrap_or(f64::NAN));
                self.pending = Some(SyncAction::Continue);
            }
            0xFC => {
                self.running = false;
                self.pending = None;
                act(SyncAction::Stop);
            }
            0xF9..=0xFF => {}
            0xF0 => self.sysex = true,
            0xF7 => self.sysex = false,
            0xF2 => {
                self.sysex = false;
                self.common = 0xF2;
                self.have = 0;
            }
            0x80..=0xF6 => {
                self.sysex = false;
                self.common = 0;
            }
            _ if self.common == 0xF2 && !self.sysex => {
                self.data[self.have as usize] = b;
                self.have += 1;
                if self.have == 2 {
                    self.common = 0;
                    let sixteenths = self.data[0] as u32 | (self.data[1] as u32) << 7;
                    let tick = sixteenths as f64 * PPQ_PER_PULSE * 6.0;
                    self.song_position = Some(tick);
                    if !self.running {
                        act(SyncAction::Locate(tick));
                    }
                }
            }
            _ => {}
        }
    }

    /// `from` NaN: continue from wherever the playhead is (no Song Position came).
    fn begin(&mut self, from: f64) {
        self.running = true;
        self.pulses = 0;
        self.from_tick = from;
    }

    fn pulse(&mut self, time_us: u64, act: &mut impl FnMut(SyncAction)) {
        if self
            .last_us
            .is_some_and(|t| time_us.saturating_sub(t) > GAP_US)
        {
            self.count = 0;
        }
        self.last_us = Some(time_us);
        self.times[self.next] = time_us as f64;
        self.next = (self.next + 1) % FIT_PULSES;
        self.count = (self.count + 1).min(FIT_PULSES);
        if self.running {
            self.pulses += 1;
        }
        if let Some(bpm) = self.bpm()
            && self
                .sent_bpm
                .is_none_or(|s| (bpm - s).abs() > BPM_HYSTERESIS)
        {
            let q = (bpm / BPM_STEP).round() * BPM_STEP;
            self.sent_bpm = Some(q);
            act(SyncAction::Bpm(q));
        }
        if let Some(a) = self.pending.take() {
            act(a);
        }
    }

    /// The tempo last sent.
    pub fn sent_bpm(&self) -> Option<f64> {
        self.sent_bpm
    }

    /// The master's position relative to the playhead `tick` of a sequence `length` ticks
    /// long, wrapped to the nearest: positive when the playhead is ahead. None before the
    /// first pulse after Start, or after a Continue without a Song Position.
    pub fn phase_error(&self, tick: f64, length: f64) -> Option<f64> {
        if !self.running || self.pulses == 0 || !self.from_tick.is_finite() || length <= 0.0 {
            return None;
        }
        let d = (tick - self.master_tick()).rem_euclid(length);
        Some(if d > length / 2.0 { d - length } else { d })
    }
}
