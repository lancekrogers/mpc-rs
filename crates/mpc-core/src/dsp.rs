//! DSP building blocks on preallocated state: nothing here allocates.

use std::f64::consts::PI;

use crate::pad::FilterType;
use crate::params::{cutoff_hz, reso_q};

/// Per-sample coefficient of a one-pole smoother reaching ~63% in `seconds`.
pub fn smooth_coef(seconds: f64, rate: f64) -> f64 {
    1.0 - (-1.0 / (seconds.max(1e-4) * rate)).exp()
}

/// Rational tanh approximation.
pub fn soft_clip(x: f64) -> f64 {
    if x > 3.0 {
        return 1.0;
    }
    if x < -3.0 {
        return -1.0;
    }
    let x2 = x * x;
    (x * (27.0 + x2)) / (27.0 + 9.0 * x2)
}

/// 4-point, 3rd-order Hermite interpolation at fractional index `pos`.
pub fn hermite(buf: &[f32], pos: f64) -> f64 {
    let last = buf.len() as i64 - 1;
    let i = pos.floor();
    let f = pos - i;
    let i = i as i64;
    let at = |k: i64| buf[k.clamp(0, last) as usize] as f64;
    let (xm1, x0, x1, x2) = (at(i - 1), at(i), at(i + 1), at(i + 2));
    let c1 = 0.5 * (x1 - xm1);
    let c2 = xm1 - 2.5 * x0 + 2.0 * x1 - 0.5 * x2;
    let c3 = 0.5 * (x2 - xm1) + 1.5 * (x0 - x1);
    ((c3 * f + c2) * f + c1) * f + x0
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Mode {
    #[default]
    Low,
    /// Unity peak.
    Band,
    High,
}

/// Topology-preserving state-variable filter (Simper), stereo.
#[derive(Debug, Clone, Copy, Default)]
struct Svf {
    a1: f64,
    a2: f64,
    a3: f64,
    k: f64,
    s: [[f64; 2]; 2],
    mode: Mode,
}

impl Svf {
    fn set(&mut self, hz: f64, q: f64, rate: f64) {
        let fc = hz.min(rate * 0.45);
        let g = (PI * fc / rate).tan();
        self.k = 1.0 / q;
        self.a1 = 1.0 / (1.0 + g * (g + self.k));
        self.a2 = g * self.a1;
        self.a3 = g * self.a2;
    }

    fn reset(&mut self) {
        self.s = [[0.0; 2]; 2];
    }

    fn tick(&mut self, ch: usize, v0: f64) -> f64 {
        let [s1, s2] = self.s[ch];
        let v3 = v0 - s2;
        let v1 = self.a1 * s1 + self.a2 * v3;
        let v2 = s2 + self.a2 * s1 + self.a3 * v3;
        self.s[ch] = [2.0 * v1 - s1, 2.0 * v2 - s2];
        match self.mode {
            Mode::Low => v2,
            Mode::Band => self.k * v1,
            Mode::High => v0 - self.k * v1 - v2,
        }
    }
}

/// The pad filter: one SVF for 2-pole types, two in series for 4-pole ones.
/// Classic is a resonant 4-pole low-pass with a saturated input.
#[derive(Debug, Clone, Copy, Default)]
pub struct PadFilter {
    a: Svf,
    b: Svf,
    kind: FilterType,
    poles: u8,
    drive: bool,
}

impl PadFilter {
    pub fn set_type(&mut self, kind: FilterType) {
        if kind == self.kind {
            return;
        }
        self.kind = kind;
        self.poles = match kind {
            FilterType::Off => 0,
            FilterType::Classic | FilterType::Lpf4 | FilterType::Hpf4 | FilterType::Bpf4 => 4,
            _ => 2,
        };
        self.drive = kind == FilterType::Classic;
        let mode = match kind {
            FilterType::Hpf2 | FilterType::Hpf4 => Mode::High,
            FilterType::Bpf2 | FilterType::Bpf4 => Mode::Band,
            _ => Mode::Low,
        };
        self.a.mode = mode;
        self.b.mode = mode;
        self.reset();
    }

    /// `cutoff` and `reso` are 0..127.
    pub fn set(&mut self, cutoff: f64, reso: f64, rate: f64) {
        if self.poles == 0 {
            return;
        }
        let hz = cutoff_hz(cutoff);
        let q = reso_q(reso);
        self.a.set(hz, q, rate);
        if self.poles == 4 {
            let q2 = if self.drive {
                (q * 0.5).max(0.707)
            } else {
                0.707
            };
            self.b.set(hz, q2, rate);
        }
    }

    pub fn active(&self) -> bool {
        self.poles > 0
    }

    pub fn reset(&mut self) {
        self.a.reset();
        self.b.reset();
    }

    /// Channel 0 is left, 1 is right.
    pub fn tick(&mut self, ch: usize, x: f64) -> f64 {
        let x = if self.drive {
            soft_clip(x * 1.4) / 1.4
        } else {
            x
        };
        let y = self.a.tick(ch, x);
        if self.poles == 4 {
            self.b.tick(ch, y)
        } else {
            y
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone_gain(kind: FilterType, cutoff: f64, hz: f64) -> f64 {
        let rate = 44_100.0;
        let mut f = PadFilter::default();
        f.set_type(kind);
        f.set(cutoff, 0.0, rate);
        let mut peak = 0.0f64;
        for i in 0..8192 {
            let y = f.tick(0, (2.0 * PI * hz * i as f64 / rate).sin());
            if i > 4096 {
                peak = peak.max(y.abs());
            }
        }
        peak
    }

    #[test]
    fn filter_types_pass_and_stop_the_right_bands() {
        let c = 64.0;
        assert!(tone_gain(FilterType::Lpf2, c, 50.0) > 0.9);
        assert!(tone_gain(FilterType::Lpf4, c, 12_000.0) < 0.01);
        assert!(tone_gain(FilterType::Hpf2, c, 12_000.0) > 0.9);
        assert!(tone_gain(FilterType::Hpf4, c, 50.0) < 0.01);
        let center = cutoff_hz(c);
        assert!(tone_gain(FilterType::Bpf2, c, center) > 0.9);
        assert!(tone_gain(FilterType::Bpf4, c, 50.0) < 0.05);
        assert!(tone_gain(FilterType::Classic, c, 12_000.0) < 0.01);
    }

    #[test]
    fn hermite_hits_the_samples_and_clamps_the_ends() {
        let buf = [0.0f32, 1.0, 0.0, -1.0];
        assert_eq!(hermite(&buf, 1.0), 1.0);
        assert_eq!(hermite(&buf, 3.0), -1.0);
        assert_eq!(hermite(&buf, -1.0), 0.0);
    }
}
