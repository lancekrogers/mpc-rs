//! Knob FX filters and drives: HP/LP/BP Filter, Amp Sim, Tube Drive, Soft Clipper.

use std::f64::consts::FRAC_PI_2;

use crate::fx::blocks::{Biquad, BiquadKind, Svf, clamp, coef, db_gain, jmax, safe_clip, tanhish};
use crate::fx::{Ctx, Unit};
use crate::params::js_round;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilterKind {
    Lp,
    Hp,
    Bp,
}

pub struct Filter {
    sr: f64,
    svf: Svf,
    kind: FilterKind,
}

impl Filter {
    pub fn new(kind: FilterKind, sr: f64) -> Self {
        let mut svf = Svf::default();
        svf.mode = match kind {
            FilterKind::Lp => 0,
            FilterKind::Bp => 1,
            FilterKind::Hp => 2,
        };
        Self { sr, svf, kind }
    }
}

impl Unit for Filter {
    fn set(&mut self, v: &[f64]) {
        let q = if self.kind == FilterKind::Bp {
            v[1]
        } else {
            0.707 + (clamp(v[1], 0.0, 100.0) / 100.0) * 11.3
        };
        self.svf.set(v[0], q, self.sr);
    }
    fn run(&mut self, l: &mut [f32], r: &mut [f32], from: usize, to: usize, _ctx: &Ctx) {
        for i in from..to {
            l[i] = safe_clip(self.svf.left(l[i] as f64)) as f32;
            r[i] = safe_clip(self.svf.right(r[i] as f64)) as f32;
        }
    }
    fn reset(&mut self) {
        self.svf.reset();
    }
}

type Band = (BiquadKind, f64, f64, f64);

/// Speaker/cabinet colouring per model: (kind, Hz, Q, dB).
const CAB_EQ: [&[Band]; 11] = {
    use BiquadKind::{Hp, Lp, Peak};
    [
        &[],
        &[
            (Hp, 90.0, 0.7, 0.0),
            (Peak, 1800.0, 1.2, 4.0),
            (Lp, 5200.0, 0.8, 0.0),
        ],
        &[
            (Hp, 180.0, 0.7, 0.0),
            (Peak, 1200.0, 1.5, 5.0),
            (Lp, 3800.0, 0.9, 0.0),
        ],
        &[
            (Hp, 100.0, 0.7, 0.0),
            (Peak, 2200.0, 1.1, 3.0),
            (Lp, 5000.0, 0.8, 0.0),
        ],
        &[
            (Hp, 110.0, 0.7, 0.0),
            (Peak, 2600.0, 1.0, 3.0),
            (Lp, 5800.0, 0.8, 0.0),
        ],
        &[
            (Hp, 80.0, 0.7, 0.0),
            (Peak, 1500.0, 1.0, 3.0),
            (Lp, 5500.0, 0.8, 0.0),
        ],
        &[
            (Hp, 75.0, 0.7, 0.0),
            (Peak, 900.0, 0.9, 2.0),
            (Lp, 6000.0, 0.8, 0.0),
        ],
        &[
            (Hp, 70.0, 0.7, 0.0),
            (Peak, 120.0, 1.0, 3.0),
            (Lp, 4800.0, 0.8, 0.0),
        ],
        &[
            (Hp, 40.0, 0.7, 0.0),
            (Peak, 90.0, 1.0, 4.0),
            (Lp, 3000.0, 0.8, 0.0),
        ],
        &[
            (Hp, 45.0, 0.7, 0.0),
            (Peak, 250.0, 1.0, 3.0),
            (Lp, 4200.0, 0.8, 0.0),
        ],
        &[
            (Hp, 400.0, 0.8, 0.0),
            (Peak, 1600.0, 1.4, 6.0),
            (Lp, 3200.0, 1.0, 0.0),
        ],
    ]
};

pub struct AmpSim {
    sr: f64,
    cab: [Biquad; 3],
    cab_bands: usize,
    bass: Biquad,
    mid: Biquad,
    treble: Biquad,
    pre: f64,
    soft: f64,
}

impl AmpSim {
    pub fn new(sr: f64) -> Self {
        Self {
            sr,
            cab: [Biquad::default(); 3],
            cab_bands: 0,
            bass: Biquad::default(),
            mid: Biquad::default(),
            treble: Biquad::default(),
            pre: 1.0,
            soft: 0.5,
        }
    }

    fn clip(&self, x: f64) -> f64 {
        let hard = x.clamp(-1.0, 1.0);
        hard + self.soft * (tanhish(x) - hard)
    }
}

impl Unit for AmpSim {
    fn set(&mut self, v: &[f64]) {
        let sr = self.sr;
        let eq = CAB_EQ[clamp(js_round(v[0]), 0.0, (CAB_EQ.len() - 1) as f64) as usize];
        self.cab_bands = eq.len();
        for (i, &(kind, hz, q, db)) in eq.iter().enumerate() {
            self.cab[i].set(kind, hz, q, db, sr);
        }
        self.pre = db_gain(v[1] * 4.0);
        self.soft = v[2] / 100.0;
        self.bass.set(BiquadKind::LowShelf, 120.0, 0.707, v[3], sr);
        self.mid.set(BiquadKind::Peak, 800.0, 0.8, v[4], sr);
        self.treble
            .set(BiquadKind::HighShelf, 3200.0, 0.707, v[5], sr);
    }
    fn run(&mut self, l: &mut [f32], r: &mut [f32], from: usize, to: usize, _ctx: &Ctx) {
        for i in from..to {
            let mut yl = self.clip(l[i] as f64 * self.pre);
            let mut yr = self.clip(r[i] as f64 * self.pre);
            yl = self.treble.left(self.mid.left(self.bass.left(yl)));
            yr = self.treble.right(self.mid.right(self.bass.right(yr)));
            for k in 0..self.cab_bands {
                yl = self.cab[k].left(yl);
                yr = self.cab[k].right(yr);
            }
            l[i] = safe_clip(yl * 0.5) as f32;
            r[i] = safe_clip(yr * 0.5) as f32;
        }
    }
    fn reset(&mut self) {
        for b in &mut self.cab {
            b.reset();
        }
        self.bass.reset();
        self.mid.reset();
        self.treble.reset();
    }
}

/// Asymmetric tube curve: Headroom sets where clipping starts, Saturation adds even harmonics.
pub struct TubeDrive {
    pre: f64,
    post: f64,
    bias: f64,
    tone: Biquad,
}

impl TubeDrive {
    pub fn new(sr: f64) -> Self {
        let mut tone = Biquad::default();
        tone.set(BiquadKind::Lp, 9000.0, 0.707, 0.0, sr);
        Self {
            pre: 1.0,
            post: 1.0,
            bias: 0.0,
            tone,
        }
    }
}

impl Unit for TubeDrive {
    fn set(&mut self, v: &[f64]) {
        let room = db_gain(v[1]);
        self.pre = (1.0 + (v[0] / 100.0) * 29.0) / room;
        self.post = room / (1.0 + (v[0] / 100.0) * 4.0);
        self.bias = (v[2] / 100.0) * 0.4;
    }
    fn run(&mut self, l: &mut [f32], r: &mut [f32], from: usize, to: usize, _ctx: &Ctx) {
        let b = self.bias;
        let tb = tanhish(b);
        for i in from..to {
            let xl = (tanhish(l[i] as f64 * self.pre + b) - tb) * self.post;
            l[i] = safe_clip(self.tone.left(xl)) as f32;
            let xr = (tanhish(r[i] as f64 * self.pre + b) - tb) * self.post;
            r[i] = safe_clip(self.tone.right(xr)) as f32;
        }
    }
    fn reset(&mut self) {
        self.tone.reset();
    }
}

pub struct SoftClipper {
    sr: f64,
    drive: f64,
    shape: f64,
    true_peak: bool,
    rel: f64,
    post: f64,
    g: f64,
    pl: f64,
    pr: f64,
}

impl SoftClipper {
    pub fn new(sr: f64) -> Self {
        Self {
            sr,
            drive: 1.0,
            shape: 0.0,
            true_peak: false,
            rel: 1.0,
            post: 1.0,
            g: 1.0,
            pl: 0.0,
            pr: 0.0,
        }
    }

    fn clip(&self, x: f64) -> f64 {
        let u = x * self.drive;
        if self.shape == 0.0 {
            return tanhish(u);
        }
        if self.shape == 1.0 {
            return if u > FRAC_PI_2 {
                1.0
            } else if u < -FRAC_PI_2 {
                -1.0
            } else {
                u.sin()
            };
        }
        if u > 2.0 {
            1.0
        } else if u < -2.0 {
            -1.0
        } else {
            u - (u * u.abs()) / 4.0
        }
    }
}

impl Unit for SoftClipper {
    fn set(&mut self, v: &[f64]) {
        self.drive = v[0] / 100.0;
        self.shape = js_round(v[1]);
        self.true_peak = v[3] >= 1.0;
        self.rel = coef(v[4] / 1000.0, self.sr);
        self.post = db_gain(v[5]);
    }
    fn run(&mut self, l: &mut [f32], r: &mut [f32], from: usize, to: usize, _ctx: &Ctx) {
        for i in from..to {
            let mut yl = self.clip(l[i] as f64);
            let mut yr = self.clip(r[i] as f64);
            if self.true_peak {
                // Inter-sample peak estimate from the midpoint to the previous sample.
                let p = jmax(
                    jmax(yl.abs(), yr.abs()),
                    jmax(((yl + self.pl) * 0.5).abs(), ((yr + self.pr) * 0.5).abs()),
                );
                self.pl = yl;
                self.pr = yr;
                let need = if p > 0.98 { 0.98 / p } else { 1.0 };
                self.g = need.min(self.g + self.rel * (1.0 - self.g));
                yl *= self.g;
                yr *= self.g;
            }
            l[i] = (yl * self.post) as f32;
            r[i] = (yr * self.post) as f32;
        }
    }
    fn reset(&mut self) {
        self.g = 1.0;
        self.pl = 0.0;
        self.pr = 0.0;
    }
}
