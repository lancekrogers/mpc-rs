//! Pad expression for every pad source: a hit velocity at touch-down, then a continuous
//! pressure while held. A touch's velocity follows [`TouchVelocity`]: full, where on the pad
//! it landed, or the platform's force (else contact size) once its touch-down readings have
//! proven to vary with the hit. A touch never sounds below [`AUDIBLE_FLOOR`]. Pressure follows
//! force or size, or without either, the contact's height on the pad it went down on.
//!
//! Pressure is smoothed with a one-pole filter of time constant [`PRESSURE_TAU`] (5 ms, under
//! the engine's own 15 ms Pad FX ramp) and sent at most once per [`MIN_INTERVAL`] per contact.

mod midi;
mod range;
#[cfg(test)]
mod tests;

pub use midi::aftertouch;
pub use range::{MIN_SPREAD, Range, TRUSTED_AFTER};

use crate::fx::FxCommand;
use crate::midi::{VelocityCurve, curve_velocity};

pub const PRESSURE_TAU: f64 = 0.005;
pub const MIN_INTERVAL: f64 = 0.004;
/// Pressure changes smaller than this are not sent.
pub const DEADBAND: f64 = 1.0 / 256.0;
/// The device key MIDI contacts are filed under.
pub const MIDI_DEVICE: u64 = u64::MAX;
/// The softest velocity a touch plays: about -20 dB at full velocity sensitivity.
pub const AUDIBLE_FLOOR: u8 = 40;
/// Touch-down readings needed before force or size may set velocity.
pub const PROVEN_AFTER: u32 = 6;
/// The touch-down range, as a share of the axis, that shows a reading follows the hit.
pub const PROVEN_SPAN: f64 = 0.05;

/// How a touch on a pad sets its velocity. Keys and MIDI keep their own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TouchVelocity {
    /// Every touch at 127, the pad's full level.
    #[default]
    Full,
    /// Higher on the pad is louder, from [`AUDIBLE_FLOOR`] at the bottom edge.
    Position,
    /// The touch-down force (else size) where the device has shown it varies; else Position.
    Pressure,
}

impl TouchVelocity {
    pub const ALL: [TouchVelocity; 3] = [
        TouchVelocity::Full,
        TouchVelocity::Position,
        TouchVelocity::Pressure,
    ];

    pub fn key(self) -> &'static str {
        match self {
            TouchVelocity::Full => "full",
            TouchVelocity::Position => "position",
            TouchVelocity::Pressure => "pressure",
        }
    }

    pub fn parse(s: &str) -> Option<TouchVelocity> {
        Self::ALL.into_iter().find(|t| t.key() == s)
    }
}

/// One reading of a contact. `up` is the height in the pad it went down on, 0 at the
/// bottom edge and 1 at the top (outside the pad goes past). `force` and `area` are the
/// platform's, 0..1, when it reports them. `time` is in seconds on one clock for all.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Sample {
    pub time: f64,
    pub up: f32,
    pub force: Option<f64>,
    pub area: Option<f64>,
}

/// A contact: the device it came from (each learns its own range) and its id there.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct ContactKey {
    pub device: u64,
    pub id: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VelocitySource {
    Full,
    Force,
    Area,
    Position,
    Key,
    Midi,
}

impl VelocitySource {
    pub fn label(self) -> &'static str {
        match self {
            VelocitySource::Full => "full",
            VelocitySource::Force => "force",
            VelocitySource::Area => "area",
            VelocitySource::Position => "position",
            VelocitySource::Key => "key",
            VelocitySource::Midi => "midi",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Settings {
    pub curve: VelocityCurve,
    /// Gain on the measured strength before the curve: above 1 reaches loud hits sooner.
    pub sensitivity: f64,
    /// Every hit at 127.
    pub full_level: bool,
    pub touch: TouchVelocity,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            curve: VelocityCurve::Linear,
            sensitivity: 1.0,
            full_level: false,
            touch: TouchVelocity::Full,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hit {
    pub pad: usize,
    /// 1-127.
    pub velocity: u8,
    pub source: VelocitySource,
    /// The pressure the press starts with, 0..1.
    pub pressure: f64,
    /// Pressure was asked for but the device has not shown usable readings: played by position.
    pub fallback: bool,
}

impl Hit {
    /// For a Pad FX pad (0-15).
    pub fn pad_fx_down(&self) -> FxCommand {
        FxCommand::PadFxDown {
            pad: self.pad,
            pressure: self.pressure,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PressureUpdate {
    pub pad: usize,
    pub pressure: f64,
}

impl PressureUpdate {
    pub fn pad_fx(&self) -> FxCommand {
        FxCommand::PadFxPressure {
            pad: self.pad,
            pressure: self.pressure,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Measure {
    Force,
    Area,
    Slide,
    Fixed,
}

/// What one device has shown: ranges at touch-down and while held, for force and for size.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct DeviceRanges {
    pub hit_force: Range,
    pub hold_force: Range,
    pub hit_area: Range,
    pub hold_area: Range,
}

#[derive(Debug, Clone, Copy)]
struct Live {
    key: ContactKey,
    pad: usize,
    measure: Measure,
    /// The newest reading as a pressure, and the filter before and after it.
    raw: f64,
    prev: f64,
    smooth: f64,
    alpha: f64,
    read_at: f64,
    /// The filter's output as of the last reading or tick.
    value: f64,
    sent: f64,
    sent_at: f64,
    /// The force and size seen while held, whatever is measured, to teach the hold ranges.
    force: Option<(f64, f64)>,
    area: Option<(f64, f64)>,
}

fn widen(span: &mut Option<(f64, f64)>, v: Option<f64>) {
    if let Some(v) = v.filter(|v| v.is_finite() && *v > 0.0) {
        *span = Some(span.map_or((v, v), |(lo, hi)| (lo.min(v), hi.max(v))));
    }
}

/// The last press and the pressure since, for the probe readout.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Readout {
    pub pad: usize,
    pub velocity: u8,
    pub source: VelocitySource,
    pub force: Option<f64>,
    pub area: Option<f64>,
    pub pressure: f64,
    pub fallback: bool,
    /// Readings learned and whether the range is in use, for the source measured.
    pub learned: Option<(u32, bool, (f64, f64))>,
}

#[derive(Debug, Clone, Default)]
pub struct ExpressionEngine {
    pub settings: Settings,
    devices: Vec<(u64, DeviceRanges)>,
    live: Vec<Live>,
    pub last: Option<Readout>,
}

impl ExpressionEngine {
    pub fn new(settings: Settings) -> Self {
        ExpressionEngine {
            settings,
            ..Self::default()
        }
    }

    pub fn ranges(&self, device: u64) -> Option<&DeviceRanges> {
        self.devices
            .iter()
            .find(|(d, _)| *d == device)
            .map(|(_, r)| r)
    }

    fn ranges_mut(&mut self, device: u64) -> &mut DeviceRanges {
        let i = match self.devices.iter().position(|(d, _)| *d == device) {
            Some(i) => i,
            None => {
                self.devices.push((device, DeviceRanges::default()));
                self.devices.len() - 1
            }
        };
        &mut self.devices[i].1
    }

    /// 0..1 strength to a touch's velocity: sensitivity and the curve over the audible range,
    /// never below [`AUDIBLE_FLOOR`], Full Level on top.
    fn velocity(&self, strength: f32) -> u8 {
        if self.settings.full_level {
            return 127;
        }
        let mut n = if strength.is_nan() {
            1.0
        } else {
            strength.clamp(0.0, 1.0)
        };
        let gain = self.settings.sensitivity as f32;
        if gain.is_finite() && gain >= 0.0 && gain != 1.0 {
            n = (n * gain).clamp(0.0, 1.0);
        }
        let span = f32::from(127 - AUDIBLE_FLOOR);
        let v = (f32::from(AUDIBLE_FLOOR) + n * span).round() as u8;
        curve_velocity(self.settings.curve, v).clamp(AUDIBLE_FLOOR, 127)
    }

    /// A fixed velocity (a key), with Full Level.
    pub fn fixed_velocity(&self, velocity: u8) -> u8 {
        if self.settings.full_level {
            127
        } else {
            velocity.clamp(1, 127)
        }
    }

    /// A contact went down on `pad`.
    pub fn down(&mut self, key: ContactKey, pad: usize, s: Sample) -> Hit {
        self.forget(key);
        let r = *self.ranges_mut(key.device);
        let reading = |v: Option<f64>| v.filter(|v| v.is_finite() && *v > 0.0);
        let (force, area) = (reading(s.force), reading(s.area));
        let mode = self.settings.touch;
        let (source, strength) = match (mode, force, area) {
            (TouchVelocity::Full, _, _) => (VelocitySource::Full, 1.0),
            (TouchVelocity::Pressure, Some(f), _) if proven(&r.hit_force) => {
                (VelocitySource::Force, r.hit_force.norm(f) as f32)
            }
            (TouchVelocity::Pressure, _, Some(a)) if proven(&r.hit_area) => {
                (VelocitySource::Area, r.hit_area.norm(a) as f32)
            }
            _ => (VelocitySource::Position, s.up),
        };
        let fallback = mode == TouchVelocity::Pressure && source == VelocitySource::Position;
        let (measure, m) = match (mode, force, area) {
            (TouchVelocity::Full, _, _) => (Measure::Fixed, 0.0),
            (TouchVelocity::Pressure, Some(f), _)
                if proven(&r.hit_force) || proven(&r.hold_force) =>
            {
                (Measure::Force, f)
            }
            (TouchVelocity::Pressure, _, Some(a))
                if proven(&r.hit_area) || proven(&r.hold_area) =>
            {
                (Measure::Area, a)
            }
            _ => (Measure::Slide, 0.0),
        };
        let learned = match (source, force, area) {
            (VelocitySource::Area, _, _) | (_, None, Some(_)) => Some(r.hit_area),
            (_, Some(_), _) => Some(r.hit_force),
            _ => None,
        };
        let ranges = self.ranges_mut(key.device);
        if let Some(f) = force {
            ranges.hit_force.learn(f);
        }
        if let Some(a) = area {
            ranges.hit_area.learn(a);
        }
        let velocity = if source == VelocitySource::Full {
            127
        } else {
            self.velocity(strength)
        };
        let raw = match measure {
            Measure::Slide => height(s.up),
            Measure::Fixed => 1.0,
            _ => self.pressure_of(key.device, measure, m),
        };
        self.live.push(Live {
            key,
            pad,
            measure,
            raw,
            prev: raw,
            smooth: raw,
            alpha: 1.0,
            read_at: s.time,
            value: raw,
            sent: raw,
            sent_at: s.time,
            force: force.map(|f| (f, f)),
            area: area.map(|a| (a, a)),
        });
        self.last = Some(Readout {
            pad,
            velocity,
            source,
            force,
            area,
            pressure: raw,
            fallback,
            learned: learned.map(|r| (r.count(), proven(&r), r.bounds())),
        });
        Hit {
            pad,
            velocity,
            source,
            pressure: raw,
            fallback,
        }
    }

    /// A key or a MIDI note: the given velocity; pressure full for a key, the velocity's for
    /// a note until its aftertouch says otherwise.
    pub fn press(
        &mut self,
        key: ContactKey,
        pad: usize,
        velocity: u8,
        source: VelocitySource,
        now: f64,
    ) -> Hit {
        self.forget(key);
        let velocity = self.fixed_velocity(velocity);
        let pressure = if source == VelocitySource::Midi {
            f64::from(velocity) / 127.0
        } else {
            1.0
        };
        self.live.push(Live {
            key,
            pad,
            measure: Measure::Fixed,
            raw: pressure,
            prev: pressure,
            smooth: pressure,
            alpha: 1.0,
            read_at: now,
            value: pressure,
            sent: pressure,
            sent_at: f64::NEG_INFINITY,
            force: None,
            area: None,
        });
        Hit {
            pad,
            velocity,
            source,
            pressure,
            fallback: false,
        }
    }

    fn pressure_of(&self, device: u64, measure: Measure, m: f64) -> f64 {
        let Some(r) = self.ranges(device) else {
            return 0.0;
        };
        let (hold, hit) = match measure {
            Measure::Force => (r.hold_force, r.hit_force),
            Measure::Area => (r.hold_area, r.hit_area),
            _ => return 0.0,
        };
        if hold.trusted() {
            hold.norm(m)
        } else {
            hit.norm(m)
        }
    }

    /// A held contact's pressure follows its height on the pad from now on, whatever the
    /// touch mode (a mouse has nothing else). The pressure it starts with.
    pub fn follow_height(&mut self, key: ContactKey, up: f32) -> Option<f64> {
        let l = self.live.iter_mut().find(|l| l.key == key)?;
        let raw = height(up);
        l.measure = Measure::Slide;
        (l.raw, l.prev, l.smooth, l.value, l.sent) = (raw, raw, raw, raw, raw);
        if let Some(r) = self.last.as_mut().filter(|r| r.pad == l.pad) {
            r.pressure = raw;
        }
        Some(raw)
    }

    /// A new reading for a held contact. The pressure to send, if it is due.
    pub fn moved(&mut self, key: ContactKey, s: Sample) -> Option<PressureUpdate> {
        let i = self.live.iter().position(|l| l.key == key)?;
        let l = &mut self.live[i];
        widen(&mut l.force, s.force);
        widen(&mut l.area, s.area);
        let l = self.live[i];
        let m = match l.measure {
            Measure::Force => s.force,
            Measure::Area => s.area,
            Measure::Slide => Some(height(s.up)),
            Measure::Fixed => None,
        }
        .filter(|m| m.is_finite())?;
        let raw = match l.measure {
            Measure::Slide => m,
            _ => self.pressure_of(key.device, l.measure, m),
        };
        self.read(i, raw, s.time)
    }

    /// Externally measured pressure for a held contact (MIDI aftertouch), 0..1.
    pub fn pressure(&mut self, key: ContactKey, pressure: f64, now: f64) -> Option<PressureUpdate> {
        let i = self.live.iter().position(|l| l.key == key)?;
        if !pressure.is_finite() {
            return None;
        }
        self.read(i, pressure.clamp(0.0, 1.0), now)
    }

    /// One-pole smoothing per reading, its step set by the time since the previous one.
    /// Readings at one instant replace each other, so the last of a frame wins.
    fn read(&mut self, i: usize, raw: f64, now: f64) -> Option<PressureUpdate> {
        let l = &mut self.live[i];
        let dt = now - l.read_at;
        if dt > 0.0 {
            l.prev = l.smooth;
            l.alpha = 1.0 - (-dt / PRESSURE_TAU).exp();
            l.read_at = now;
        }
        l.raw = raw;
        l.smooth = l.prev + (raw - l.prev) * l.alpha;
        self.advance(i, now)
    }

    /// The filter's output at `now` (it keeps settling on the last reading), sent if due.
    fn advance(&mut self, i: usize, now: f64) -> Option<PressureUpdate> {
        let l = &mut self.live[i];
        let since = (now - l.read_at).max(0.0);
        let mut v = l.raw + (l.smooth - l.raw) * (-since / PRESSURE_TAU).exp();
        if (v - l.raw).abs() < DEADBAND / 2.0 {
            v = l.raw;
        }
        l.value = v;
        if let Some(r) = self.last.as_mut().filter(|r| r.pad == l.pad) {
            r.pressure = v;
        }
        if (v - l.sent).abs() < DEADBAND || now - l.sent_at < MIN_INTERVAL {
            return None;
        }
        l.sent = v;
        l.sent_at = now;
        Some(PressureUpdate {
            pad: l.pad,
            pressure: v,
        })
    }

    /// Once a frame: lets each held contact's filter settle up to `now` and sends what the
    /// rate limit held back.
    pub fn tick(&mut self, now: f64, mut out: impl FnMut(PressureUpdate)) {
        for i in 0..self.live.len() {
            if let Some(u) = self.advance(i, now) {
                out(u);
            }
        }
    }

    /// The contact let go: the pad it held. Its readings while held teach the device's range.
    pub fn up(&mut self, key: ContactKey) -> Option<usize> {
        let i = self.live.iter().position(|l| l.key == key)?;
        let l = self.live.remove(i);
        let ranges = self.ranges_mut(key.device);
        for (span, range) in [
            (l.force, &mut ranges.hold_force),
            (l.area, &mut ranges.hold_area),
        ] {
            if let Some((lo, hi)) = span {
                range.learn(lo);
                range.learn(hi);
            }
        }
        Some(l.pad)
    }

    fn forget(&mut self, key: ContactKey) {
        self.live.retain(|l| l.key != key);
    }

    /// Pads held now, by any contact.
    pub fn held(&self) -> impl Iterator<Item = (ContactKey, usize)> + '_ {
        self.live.iter().map(|l| (l.key, l.pad))
    }

    /// The smoothed pressure of the newest contact on `pad`.
    pub fn pressure_on(&self, pad: usize) -> Option<f64> {
        self.live
            .iter()
            .rev()
            .find(|l| l.pad == pad)
            .map(|l| l.value)
    }
}

/// Touch-down readings that follow the hit: enough of them, spread over a real share of the
/// axis. A screen that reports one value at every touch-down never proves itself.
pub fn proven(r: &Range) -> bool {
    let (lo, hi) = r.bounds();
    r.trusted() && r.count() >= PROVEN_AFTER && hi - lo >= PROVEN_SPAN
}

/// The height on the pad as a 0..1 pressure; nothing usable reads as the bottom.
fn height(up: f32) -> f64 {
    if up.is_nan() {
        0.0
    } else {
        f64::from(up.clamp(0.0, 1.0))
    }
}
