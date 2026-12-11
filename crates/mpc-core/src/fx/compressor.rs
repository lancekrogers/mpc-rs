//! The master compressor: a pumping bus compressor with one Amount control (threshold and ratio
//! together), automatic make-up gain and a tape Color.

use super::blocks::{Biquad, BiquadKind, DelayLine, Lfo, coef, flush, safe_clip, tanhish};
use super::params::{EffectSpec, ParamSpec, exp, lin, param_value, unit01};

fn attack() -> ParamSpec {
    exp("Attack", 0.1, 150.0, "ms", 3, 0.3)
}
fn release() -> ParamSpec {
    exp("Release", 3.0, 300.0, "ms", 1, 0.3)
}
fn amount() -> ParamSpec {
    lin("Amount", 0.0, 100.0, "%", 2, 0.0)
}
fn in_boost() -> ParamSpec {
    lin("In Boost", 0.0, 12.0, "dB", 1, 0.0)
}

/// K1 Attack, K2 Release, K3 Amount, SHIFT+K3 In Boost; B1 Color, B3 Bypass.
pub fn compressor_spec() -> EffectSpec {
    EffectSpec {
        name: "Compressor",
        params: vec![
            Some(attack()),
            Some(release()),
            Some(amount()),
            None,
            None,
            Some(in_boost()),
        ],
    }
}

/// The compressor as a project stores it: switches and normalised 0..1 parameters.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CompressorSettings {
    pub bypass: bool,
    pub color: bool,
    pub attack: f64,
    pub release: f64,
    pub amount: f64,
    pub in_boost: f64,
}

impl Default for CompressorSettings {
    fn default() -> Self {
        Self {
            bypass: true,
            color: false,
            attack: 0.3,
            release: 0.3,
            amount: 0.0,
            in_boost: 0.0,
        }
    }
}

/// A partial update; non-finite numbers are ignored.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct CompressorPatch {
    pub bypass: Option<bool>,
    pub color: Option<bool>,
    pub attack: Option<f64>,
    pub release: Option<f64>,
    pub amount: Option<f64>,
    pub in_boost: Option<f64>,
}

impl CompressorSettings {
    /// Applies a partial update of normalised settings; non-finite values are ignored.
    pub fn patch(&mut self, patch: CompressorPatch) {
        if let Some(b) = patch.bypass {
            self.bypass = b;
        }
        if let Some(c) = patch.color {
            self.color = c;
        }
        for (value, field) in [
            (patch.attack, &mut self.attack),
            (patch.release, &mut self.release),
            (patch.amount, &mut self.amount),
            (patch.in_boost, &mut self.in_boost),
        ] {
            if let Some(v) = value.and_then(unit01) {
                *field = v;
            }
        }
    }
}

impl From<CompressorSettings> for CompressorPatch {
    fn from(s: CompressorSettings) -> Self {
        Self {
            bypass: Some(s.bypass),
            color: Some(s.color),
            attack: Some(s.attack),
            release: Some(s.release),
            amount: Some(s.amount),
            in_boost: Some(s.in_boost),
        }
    }
}

const KNEE_DB: f64 = 6.0;

pub struct Compressor {
    sr: f64,
    settings: CompressorSettings,
    specs: [ParamSpec; 4],
    thr: f64,
    ratio: f64,
    boost: f64,
    att: f64,
    rel: f64,
    makeup_max: f64,
    gr: f64,
    /// Slowly released input peak level (dB): make-up follows how hard the input drives the curve.
    held: f64,
    held_release: f64,
    bass_l: Biquad,
    bass_r: Biquad,
    dl: DelayLine,
    dr: DelayLine,
    wow: Lfo,
    idle: bool,
}

impl Compressor {
    pub fn new(sr: f64) -> Self {
        let mut c = Self {
            sr,
            settings: CompressorSettings::default(),
            specs: [attack(), release(), amount(), in_boost()],
            thr: 0.0,
            ratio: 1.0,
            boost: 1.0,
            att: 1.0,
            rel: 1.0,
            makeup_max: 0.0,
            gr: 0.0,
            held: -120.0,
            held_release: 20.0 / (1.5 * sr),
            bass_l: Biquad::default(),
            bass_r: Biquad::default(),
            dl: DelayLine::new(256),
            dr: DelayLine::new(256),
            wow: Lfo::default(),
            idle: true,
        };
        c.bass_l.set(BiquadKind::Lp, 110.0, 0.707, 0.0, sr);
        c.bass_r.set(BiquadKind::Lp, 110.0, 0.707, 0.0, sr);
        c.update();
        c
    }

    pub fn settings(&self) -> CompressorSettings {
        self.settings
    }

    /// Applies a partial update of normalised settings.
    pub fn set(&mut self, patch: CompressorPatch) {
        self.settings.patch(patch);
        self.update();
    }

    fn update(&mut self) {
        let s = self.settings;
        let [att, rel, amt, boost] = &self.specs;
        let amount = param_value(amt, s.amount) / 100.0;
        self.thr = -36.0 * amount;
        self.ratio = 1.0 + 9.0 * amount;
        self.boost = 10f64.powf(param_value(boost, s.in_boost) / 20.0);
        self.att = coef(param_value(att, s.attack) / 1000.0, self.sr);
        self.rel = coef(param_value(rel, s.release) / 1000.0, self.sr);
        self.makeup_max = -self.thr * (1.0 - 1.0 / self.ratio) * 0.75;
    }

    fn is_idle(&self) -> bool {
        let s = &self.settings;
        s.bypass || (s.amount == 0.0 && s.in_boost == 0.0 && !s.color && self.gr == 0.0)
    }

    /// Gain reduction in dB for a detector level in dB (soft knee).
    fn curve(&self, db: f64) -> f64 {
        let over = db - self.thr;
        if over <= -KNEE_DB / 2.0 {
            return 0.0;
        }
        let slope = 1.0 - 1.0 / self.ratio;
        if over >= KNEE_DB / 2.0 {
            return over * slope;
        }
        let k = over + KNEE_DB / 2.0;
        (slope * k * k) / (2.0 * KNEE_DB)
    }

    /// Gain reduction now, in dB (0 or more).
    pub fn reduction_db(&self) -> f64 {
        self.gr.max(0.0)
    }

    pub(super) fn begin(&mut self) {
        self.idle = self.is_idle();
    }

    pub(super) fn run(&mut self, l: &mut [f32], r: &mut [f32], from: usize, to: usize) {
        if self.idle {
            return;
        }
        let color = self.settings.color;
        let boost = self.boost;
        for i in from..to {
            let mut xl = l[i] as f64 * boost;
            let mut xr = r[i] as f64 * boost;
            if color {
                let d = self.sr * (0.002 + 0.00015 * self.wow.sine(0.7, self.sr));
                self.dl.write(xl);
                self.dr.write(xr);
                xl = self.dl.read(d);
                xr = self.dr.read(d);
                xl = 0.7 * xl + 0.25 * tanhish(1.2 * xl) + 0.5 * self.bass_l.left(xl);
                xr = 0.7 * xr + 0.25 * tanhish(1.2 * xr) + 0.5 * self.bass_r.right(xr);
            }
            let al = if xl < 0.0 { -xl } else { xl };
            let ar = if xr < 0.0 { -xr } else { xr };
            let peak = al.max(ar);
            let db = if peak > 1e-6 {
                20.0 * peak.log10()
            } else {
                -120.0
            };
            let target = self.curve(db);
            let k = if target > self.gr { self.att } else { self.rel };
            self.gr = flush(self.gr + k * (target - self.gr));
            self.held = if db > self.held {
                db
            } else {
                (-120f64).max(self.held - self.held_release)
            };
            let makeup = self.makeup_max.min(0.75 * self.curve(self.held));
            let g = 10f64.powf((makeup - self.gr) / 20.0);
            l[i] = safe_clip(xl * g) as f32;
            r[i] = safe_clip(xr * g) as f32;
        }
    }

    pub fn reset(&mut self) {
        self.gr = 0.0;
        self.held = -120.0;
        self.bass_l.reset();
        self.bass_r.reset();
        self.dl.reset();
        self.dr.reset();
        self.wow.reset();
    }
}
