//! Recording a take as a pure state machine: idle, armed on a threshold, recording, stopped.
//! Fed stereo frames at the source's rate; no device, clock or thread.

use crate::limits::MAX_SAMPLE_SECONDS;
use crate::resample::convert;

/// A threshold at or below this starts recording as soon as the recorder is armed.
pub const THRESHOLD_MIN_DB: f64 = -96.0;
pub const DEFAULT_MAX_SECONDS: f64 = 30.0;
pub const DEFAULT_PRE_ROLL_SECONDS: f64 = 0.02;
pub const METER_HOLD_SECONDS: f64 = 1.5;

pub fn db_to_gain(db: f64) -> f64 {
    10f64.powf(db / 20.0)
}

pub fn gain_to_db(gain: f64) -> f64 {
    if gain <= 0.0 {
        f64::NEG_INFINITY
    } else {
        20.0 * gain.log10()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RecConfig {
    /// -96 to 0 dB; -96 starts at once.
    pub threshold_db: f64,
    /// Cap on a take, pre-roll included.
    pub max_seconds: f64,
    /// Audio kept from before the threshold crossing.
    pub pre_roll_seconds: f64,
}

impl Default for RecConfig {
    fn default() -> Self {
        Self {
            threshold_db: THRESHOLD_MIN_DB,
            max_seconds: DEFAULT_MAX_SECONDS,
            pre_roll_seconds: DEFAULT_PRE_ROLL_SECONDS,
        }
    }
}

impl RecConfig {
    fn clamped(mut self) -> Self {
        self.threshold_db = if self.threshold_db.is_nan() {
            THRESHOLD_MIN_DB
        } else {
            self.threshold_db.clamp(THRESHOLD_MIN_DB, 0.0)
        };
        if self.max_seconds.is_nan() || self.max_seconds <= 0.0 {
            self.max_seconds = DEFAULT_MAX_SECONDS;
        }
        self.max_seconds = self.max_seconds.min(MAX_SAMPLE_SECONDS);
        if self.pre_roll_seconds.is_nan() || self.pre_roll_seconds < 0.0 {
            self.pre_roll_seconds = 0.0;
        }
        self
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecState {
    Idle,
    /// Waiting for the input to cross the threshold.
    Armed,
    Recording,
    /// A result is waiting to be collected with `take_finished`.
    Stopped,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StopReason {
    Manual,
    /// The length cap was reached.
    Length,
    /// The input device went away; the take keeps what arrived.
    DeviceLost,
    /// Memory ran out; the take keeps what fit.
    Memory,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Take {
    pub rate: u32,
    pub l: Vec<f32>,
    pub r: Vec<f32>,
    pub reason: StopReason,
    /// Frames at the start that came from before the threshold crossing.
    pub pre_roll: usize,
    /// Frames lost to overruns while armed or recording; recorded as silence.
    pub dropped_frames: u64,
    /// Under/overruns the device reported while armed or recording (length unknown).
    pub xruns: u64,
    pub peak: f32,
}

impl Take {
    pub fn frames(&self) -> usize {
        self.l.len()
    }

    pub fn seconds(&self) -> f64 {
        self.frames() as f64 / self.rate.max(1) as f64
    }

    /// The audio at another rate (4-point Hermite, see `resample`).
    pub fn at_rate(&self, rate: u32) -> (Vec<f32>, Vec<f32>) {
        convert(&self.l, &self.r, self.rate, rate)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Finished {
    Take(Take),
    /// Stopped with nothing recorded; `armed` says it was still waiting for the threshold.
    Nothing {
        reason: StopReason,
        armed: bool,
    },
}

#[derive(Debug, Clone)]
pub struct Recorder {
    rate: u32,
    config: RecConfig,
    state: RecState,
    gain: f32,
    pre_l: Vec<f32>,
    pre_r: Vec<f32>,
    pre_at: usize,
    pre_len: usize,
    l: Vec<f32>,
    r: Vec<f32>,
    limit: usize,
    spilled: usize,
    pre_roll: usize,
    dropped: u64,
    xruns: u64,
    peak: f32,
    finished: Option<Finished>,
    /// The take so far as one peak per `ENVELOPE_STEP` frames, for the display.
    envelope: Vec<f32>,
    env_peak: f32,
    env_n: usize,
}

/// Frames per point of a take's envelope.
pub const ENVELOPE_STEP: usize = 512;

impl Recorder {
    pub fn new(rate: u32, config: RecConfig) -> Self {
        let mut rec = Self {
            rate: rate.max(1),
            config: RecConfig::default(),
            state: RecState::Idle,
            gain: 0.0,
            pre_l: Vec::new(),
            pre_r: Vec::new(),
            pre_at: 0,
            pre_len: 0,
            l: Vec::new(),
            r: Vec::new(),
            limit: 1,
            spilled: 0,
            pre_roll: 0,
            dropped: 0,
            xruns: 0,
            peak: 0.0,
            finished: None,
            envelope: Vec::new(),
            env_peak: 0.0,
            env_n: 0,
        };
        rec.apply(config);
        rec
    }

    fn apply(&mut self, config: RecConfig) {
        self.config = config.clamped();
        self.gain = db_to_gain(self.config.threshold_db) as f32;
        let rate = self.rate as f64;
        self.limit = ((self.config.max_seconds * rate).round() as usize).max(1);
        let pre = ((self.config.pre_roll_seconds * rate).round() as usize).min(self.limit - 1);
        self.pre_l = vec![0.0; pre];
        self.pre_r = vec![0.0; pre];
        self.pre_at = 0;
        self.pre_len = 0;
    }

    pub fn rate(&self) -> u32 {
        self.rate
    }

    pub fn config(&self) -> RecConfig {
        self.config
    }

    /// Changes the settings while idle; false (and unchanged) otherwise.
    pub fn set_config(&mut self, config: RecConfig) -> bool {
        if self.state != RecState::Idle {
            return false;
        }
        self.apply(config);
        true
    }

    pub fn state(&self) -> RecState {
        self.state
    }

    pub fn recorded_frames(&self) -> usize {
        self.spilled + self.l.len()
    }

    /// Hands the frames recorded so far to `f` and forgets them, keeping the count and the
    /// cap, so a long take can go to disk as it records. A take that drained is finished
    /// with only what came after the last drain (it may be empty).
    pub fn drain_recorded(&mut self, f: impl FnOnce(&[f32], &[f32])) {
        if self.state == RecState::Recording && !self.l.is_empty() {
            f(&self.l, &self.r);
            self.spilled += self.l.len();
            self.l.clear();
            self.r.clear();
        }
    }

    /// Frames handed out by `drain_recorded` during the current take.
    pub fn drained_frames(&self) -> usize {
        self.spilled
    }

    pub fn limit_frames(&self) -> usize {
        self.limit
    }

    pub fn pre_roll_frames(&self) -> usize {
        self.pre_l.len()
    }

    /// Waits for the threshold, or records at once when it is at the minimum.
    /// False while recording or while a result waits to be collected.
    pub fn arm(&mut self) -> bool {
        if !matches!(self.state, RecState::Idle | RecState::Armed) {
            return false;
        }
        self.clear();
        self.state = if self.config.threshold_db <= THRESHOLD_MIN_DB {
            RecState::Recording
        } else {
            RecState::Armed
        };
        true
    }

    /// Records from now, without pre-roll, whether idle or armed.
    pub fn start(&mut self) -> bool {
        if !matches!(self.state, RecState::Idle | RecState::Armed) {
            return false;
        }
        self.clear();
        self.state = RecState::Recording;
        true
    }

    pub fn stop(&mut self) -> bool {
        self.end(StopReason::Manual)
    }

    /// The device is gone: a running take ends with what was captured.
    pub fn device_lost(&mut self) -> bool {
        self.end(StopReason::DeviceLost)
    }

    /// Drops an armed wait or a running take without a result.
    pub fn cancel(&mut self) {
        if matches!(self.state, RecState::Armed | RecState::Recording) {
            self.clear();
            self.state = RecState::Idle;
        }
    }

    /// The take so far, one peak per [`ENVELOPE_STEP`] frames; empty when not recording.
    pub fn envelope(&self) -> &[f32] {
        if self.state == RecState::Recording {
            &self.envelope
        } else {
            &[]
        }
    }

    pub fn take_finished(&mut self) -> Option<Finished> {
        let f = self.finished.take();
        if self.state == RecState::Stopped {
            self.state = RecState::Idle;
        }
        f
    }

    pub fn push(&mut self, l: &[f32], r: &[f32]) {
        let n = l.len().min(r.len());
        let mut i = 0;
        while i < n {
            match self.state {
                RecState::Armed => {
                    let (a, b) = (l[i], r[i]);
                    if a.abs() >= self.gain || b.abs() >= self.gain {
                        self.trigger();
                    } else {
                        self.remember(a, b);
                        i += 1;
                    }
                }
                RecState::Recording => {
                    let k = (n - i).min(self.limit - self.recorded_frames());
                    if !self.append(&l[i..i + k], &r[i..i + k]) {
                        self.finish(StopReason::Memory);
                        return;
                    }
                    i += k;
                    if self.recorded_frames() >= self.limit {
                        self.finish(StopReason::Length);
                    }
                }
                RecState::Idle | RecState::Stopped => return,
            }
        }
    }

    /// `frames` frames were lost upstream: counted, and kept as silence so time stays true.
    pub fn gap(&mut self, frames: usize) {
        match self.state {
            RecState::Armed => {
                self.dropped += frames as u64;
                for _ in 0..frames.min(self.pre_l.len()) {
                    self.remember(0.0, 0.0);
                }
            }
            RecState::Recording => {
                self.dropped += frames as u64;
                let k = frames.min(self.limit - self.recorded_frames());
                if !self.room(k) {
                    self.finish(StopReason::Memory);
                    return;
                }
                self.l.resize(self.l.len() + k, 0.0);
                self.r.resize(self.r.len() + k, 0.0);
                if self.recorded_frames() >= self.limit {
                    self.finish(StopReason::Length);
                }
            }
            RecState::Idle | RecState::Stopped => {}
        }
    }

    /// The device reported `count` glitches it could not say the length of.
    pub fn xrun(&mut self, count: u64) {
        if matches!(self.state, RecState::Armed | RecState::Recording) {
            self.xruns += count;
        }
    }

    fn clear(&mut self) {
        self.l = Vec::new();
        self.r = Vec::new();
        self.envelope = Vec::new();
        self.env_peak = 0.0;
        self.env_n = 0;
        self.spilled = 0;
        self.pre_at = 0;
        self.pre_len = 0;
        self.pre_roll = 0;
        self.dropped = 0;
        self.xruns = 0;
        self.peak = 0.0;
    }

    fn remember(&mut self, l: f32, r: f32) {
        let size = self.pre_l.len();
        if size == 0 {
            return;
        }
        self.pre_l[self.pre_at] = l;
        self.pre_r[self.pre_at] = r;
        self.pre_at = (self.pre_at + 1) % size;
        self.pre_len = (self.pre_len + 1).min(size);
    }

    fn trigger(&mut self) {
        let size = self.pre_l.len();
        let n = self.pre_len;
        let begin = (self.pre_at + size - n) % size.max(1);
        self.l.reserve(self.rate as usize);
        self.r.reserve(self.rate as usize);
        for k in 0..n {
            let at = (begin + k) % size;
            let (a, b) = (self.pre_l[at], self.pre_r[at]);
            let _ = self.append(&[a], &[b]);
        }
        self.pre_roll = n;
        self.state = RecState::Recording;
    }

    /// Room for `n` more frames on both channels, without aborting when memory runs out.
    fn room(&mut self, n: usize) -> bool {
        let grow = |v: &mut Vec<f32>| v.try_reserve(n).or_else(|_| v.try_reserve_exact(n)).is_ok();
        grow(&mut self.l) && grow(&mut self.r)
    }

    /// False when there was no memory for the frames; nothing is appended then.
    fn append(&mut self, l: &[f32], r: &[f32]) -> bool {
        if !self.room(l.len()) {
            return false;
        }
        for (&a, &b) in l.iter().zip(r) {
            let v = a.abs().max(b.abs());
            self.peak = self.peak.max(v);
            self.env_peak = self.env_peak.max(v);
            self.env_n += 1;
            if self.env_n == ENVELOPE_STEP {
                if self.envelope.try_reserve(1).is_ok() {
                    self.envelope.push(self.env_peak);
                }
                self.env_peak = 0.0;
                self.env_n = 0;
            }
        }
        self.l.extend_from_slice(l);
        self.r.extend_from_slice(r);
        true
    }

    fn end(&mut self, reason: StopReason) -> bool {
        match self.state {
            RecState::Recording => {
                self.finish(reason);
                true
            }
            RecState::Armed => {
                self.clear();
                self.finished = Some(Finished::Nothing {
                    reason,
                    armed: true,
                });
                self.state = RecState::Stopped;
                true
            }
            RecState::Idle | RecState::Stopped => false,
        }
    }

    fn finish(&mut self, reason: StopReason) {
        let l = std::mem::take(&mut self.l);
        let r = std::mem::take(&mut self.r);
        self.finished = Some(if l.is_empty() && self.spilled == 0 {
            Finished::Nothing {
                reason,
                armed: false,
            }
        } else {
            Finished::Take(Take {
                rate: self.rate,
                l,
                r,
                reason,
                pre_roll: self.pre_roll,
                dropped_frames: self.dropped,
                xruns: self.xruns,
                peak: self.peak,
            })
        });
        self.clear();
        self.state = RecState::Stopped;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct MeterReading {
    /// Loudest sample since the last reading, 0..
    pub peak: f32,
    /// Loudest sample of the last `METER_HOLD_SECONDS`, or the current level after that.
    pub hold: f32,
    /// A sample reached full scale since the clip was last cleared.
    pub clipped: bool,
}

/// Peak meter with hold, counted in frames.
#[derive(Debug, Clone)]
pub struct PeakMeter {
    hold_frames: u64,
    peak: f32,
    hold: f32,
    age: u64,
    clipped: bool,
}

impl PeakMeter {
    pub fn new(rate: u32) -> Self {
        Self {
            hold_frames: (METER_HOLD_SECONDS * rate.max(1) as f64) as u64,
            peak: 0.0,
            hold: 0.0,
            age: 0,
            clipped: false,
        }
    }

    pub fn push(&mut self, l: &[f32], r: &[f32]) {
        for (&a, &b) in l.iter().zip(r) {
            let v = a.abs().max(b.abs());
            self.peak = self.peak.max(v);
            self.clipped |= v >= 1.0;
            if v >= self.hold || self.age >= self.hold_frames {
                self.hold = v;
                self.age = 0;
            } else {
                self.age += 1;
            }
        }
    }

    pub fn read(&mut self) -> MeterReading {
        let out = MeterReading {
            peak: self.peak,
            hold: self.hold,
            clipped: self.clipped,
        };
        self.peak = 0.0;
        out
    }

    pub fn clear_clip(&mut self) {
        self.clipped = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SR: u32 = 48_000;

    #[test]
    fn a_take_that_cannot_grow_ends_with_what_it_has() {
        let mut rec = Recorder::new(SR, cfg(THRESHOLD_MIN_DB, 1.0, 0.0));
        assert!(rec.start());
        rec.push(&[0.5; 100], &[0.5; 100]);
        assert!(
            !rec.room(usize::MAX / 2),
            "no room is an answer, not an abort"
        );
        rec.finish(StopReason::Memory);
        match rec.take_finished() {
            Some(Finished::Take(t)) => {
                assert_eq!(t.reason, StopReason::Memory);
                assert_eq!(t.l.len(), 100);
            }
            other => panic!("{other:?}"),
        }
    }

    fn cfg(threshold_db: f64, max_seconds: f64, pre: f64) -> RecConfig {
        RecConfig {
            threshold_db,
            max_seconds,
            pre_roll_seconds: pre,
        }
    }

    fn take(rec: &mut Recorder) -> Take {
        match rec.take_finished() {
            Some(Finished::Take(t)) => t,
            other => panic!("expected a take, got {other:?}"),
        }
    }

    #[test]
    fn minimum_threshold_records_at_once_and_stop_returns_the_frames() {
        let mut rec = Recorder::new(SR, RecConfig::default());
        assert!(rec.arm());
        assert_eq!(rec.state(), RecState::Recording);
        rec.push(&[0.0, 0.25, -0.5], &[0.0, 0.25, -0.5]);
        assert!(rec.stop());
        assert_eq!(rec.state(), RecState::Stopped);
        assert!(!rec.arm(), "a waiting result must be collected first");
        let t = take(&mut rec);
        assert_eq!(rec.state(), RecState::Idle);
        assert_eq!(t.l, vec![0.0, 0.25, -0.5]);
        assert_eq!((t.reason, t.pre_roll, t.peak), (StopReason::Manual, 0, 0.5));
    }

    #[test]
    fn threshold_start_keeps_the_pre_roll() {
        let mut rec = Recorder::new(SR, cfg(-20.0, 30.0, 0.01));
        assert_eq!(rec.pre_roll_frames(), 480);
        rec.arm();
        let mut x: Vec<f32> = (0..2000).map(|i| (i % 7) as f32 * 1e-3).collect();
        x[1500] = 0.2;
        for c in x.chunks(64) {
            rec.push(c, c);
        }
        assert_eq!(rec.state(), RecState::Recording);
        rec.stop();
        let t = take(&mut rec);
        assert_eq!(t.pre_roll, 480);
        assert_eq!(t.frames(), 480 + 500);
        assert_eq!(t.l[480], 0.2);
        assert_eq!(&t.l[..480], &x[1020..1500]);
    }

    #[test]
    fn an_early_crossing_has_only_the_history_that_exists() {
        let mut rec = Recorder::new(SR, cfg(-6.0, 30.0, 0.1));
        rec.arm();
        rec.push(&[0.0, 0.0, 0.0, 0.9, 0.1], &[0.0, 0.0, 0.0, 0.0, 0.0]);
        rec.stop();
        let t = take(&mut rec);
        assert_eq!(t.pre_roll, 3);
        assert_eq!(t.l, vec![0.0, 0.0, 0.0, 0.9, 0.1]);
    }

    #[test]
    fn the_cap_ends_the_take_at_exactly_the_limit() {
        let mut rec = Recorder::new(1000, cfg(THRESHOLD_MIN_DB, 0.5, 0.0));
        rec.arm();
        let x = vec![0.1f32; 300];
        rec.push(&x, &x);
        rec.push(&x, &x);
        assert_eq!(rec.state(), RecState::Stopped);
        rec.push(&x, &x);
        let t = take(&mut rec);
        assert_eq!((t.frames(), t.reason), (500, StopReason::Length));
    }

    #[test]
    fn gaps_are_counted_and_kept_as_silence_within_the_cap() {
        let mut rec = Recorder::new(1000, cfg(THRESHOLD_MIN_DB, 1.0, 0.0));
        rec.gap(5);
        rec.arm();
        rec.push(&[0.5; 10], &[0.5; 10]);
        rec.xrun(2);
        rec.gap(20);
        rec.push(&[0.5; 10], &[0.5; 10]);
        rec.stop();
        let t = take(&mut rec);
        assert_eq!(t.frames(), 40);
        assert_eq!((t.dropped_frames, t.xruns), (20, 2));
        assert!(t.l[10..30].iter().all(|&v| v == 0.0));
        rec.arm();
        rec.gap(5_000);
        let t = take(&mut rec);
        assert_eq!((t.frames(), t.reason), (1000, StopReason::Length));
    }

    #[test]
    fn device_loss_keeps_what_was_captured_and_an_armed_stop_says_nothing() {
        let mut rec = Recorder::new(SR, RecConfig::default());
        rec.arm();
        rec.push(&[0.3; 100], &[0.3; 100]);
        assert!(rec.device_lost());
        let t = take(&mut rec);
        assert_eq!((t.frames(), t.reason), (100, StopReason::DeviceLost));

        let mut rec = Recorder::new(SR, cfg(-12.0, 30.0, 0.02));
        rec.arm();
        rec.push(&[0.01; 100], &[0.01; 100]);
        assert!(rec.stop());
        assert_eq!(
            rec.take_finished(),
            Some(Finished::Nothing {
                reason: StopReason::Manual,
                armed: true
            })
        );
        rec.start();
        rec.cancel();
        assert_eq!(rec.state(), RecState::Idle);
        assert_eq!(rec.take_finished(), None);
        assert!(!rec.stop());
    }

    #[test]
    fn settings_change_only_while_idle_and_are_clamped() {
        let mut rec = Recorder::new(SR, cfg(5.0, -1.0, -3.0));
        assert_eq!(rec.config(), cfg(0.0, DEFAULT_MAX_SECONDS, 0.0));
        rec.start();
        assert!(!rec.set_config(RecConfig::default()));
        rec.cancel();
        assert!(rec.set_config(cfg(-200.0, 2.0, 0.5)));
        assert_eq!(rec.config().threshold_db, THRESHOLD_MIN_DB);
        assert_eq!(rec.limit_frames(), 96_000);
    }

    #[test]
    fn meter_holds_the_peak_then_falls_to_the_level() {
        let mut m = PeakMeter::new(100);
        m.push(&[0.9, -0.2], &[0.0, 0.0]);
        let r = m.read();
        assert_eq!((r.peak, r.hold, r.clipped), (0.9, 0.9, false));
        m.push(&[0.1; 100], &[0.1; 100]);
        assert_eq!(m.read().hold, 0.9);
        m.push(&[0.1; 100], &[0.1; 100]);
        let r = m.read();
        assert_eq!((r.peak, r.hold), (0.1, 0.1));
        m.push(&[0.0], &[-1.0]);
        assert!(m.read().clipped);
        m.clear_clip();
        assert!(!m.read().clipped);
        assert!((gain_to_db(db_to_gain(-12.0)) + 12.0).abs() < 1e-9);
    }
}
