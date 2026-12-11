//! Knob FX modulation: Ensemble, Multi-Chorus, Phaser, Flanger, Auto-Wah, Auto-Pan. All render
//! wet only (each has a Mix the slot applies).

use std::f64::consts::{PI, SQRT_2};

use crate::fx::blocks::{Allpass1, DelayLine, Follower, Lfo, Svf, allpass_coef, clamp, safe_clip};
use crate::fx::{Ctx, Unit};

fn index_of(v: f64) -> Option<usize> {
    (v >= 0.0 && v.fract() == 0.0).then_some(v as usize)
}

/// Three detuned voices; Shimmer adds a fast second LFO, Width spreads the voices.
pub struct Ensemble {
    sr: f64,
    dl: DelayLine,
    dr: DelayLine,
    lfo: [Lfo; 3],
    fast: [Lfo; 3],
    rate: f64,
    depth: f64,
    base: f64,
    shimmer: f64,
    width: f64,
}

impl Ensemble {
    pub fn new(sr: f64) -> Self {
        Self {
            sr,
            dl: DelayLine::new(4096),
            dr: DelayLine::new(4096),
            lfo: std::array::from_fn(|k| Lfo {
                phase: k as f64 / 3.0,
            }),
            fast: std::array::from_fn(|k| Lfo {
                phase: k as f64 / 3.0 + 0.1,
            }),
            rate: 0.8,
            depth: 4.0,
            base: 8.0,
            shimmer: 0.3,
            width: 0.8,
        }
    }
}

impl Unit for Ensemble {
    fn set(&mut self, v: &[f64]) {
        let ms = self.sr / 1000.0;
        self.rate = v[0];
        self.depth = v[1] * ms;
        self.base = v[3] * ms;
        self.shimmer = v[4] / 100.0;
        self.width = v[5] / 100.0;
    }
    fn run(&mut self, l: &mut [f32], r: &mut [f32], from: usize, to: usize, _ctx: &Ctx) {
        let sr = self.sr;
        let ms = sr / 1000.0;
        let pan = [-self.width, 0.0, self.width];
        for i in from..to {
            self.dl.write(l[i] as f64);
            self.dr.write(r[i] as f64);
            let mut yl = 0.0;
            let mut yr = 0.0;
            for (k, &p) in pan.iter().enumerate() {
                let s = self.lfo[k].sine(self.rate, sr);
                let f = self.fast[k].sine(self.rate * 7.3, sr);
                let d = self.base
                    + self.depth * (0.5 + 0.5 * s)
                    + self.shimmer * 0.4 * ms * (0.5 + 0.5 * f);
                yl += self.dl.read(d) * (1.0 - p);
                yr += self.dr.read(d) * (1.0 + p);
            }
            l[i] = (yl / 3.0) as f32;
            r[i] = (yr / 3.0) as f32;
        }
    }
    fn reset(&mut self) {
        self.dl.reset();
        self.dr.reset();
    }
}

const VOICES: [usize; 3] = [3, 4, 6];

pub struct MultiChorus {
    sr: f64,
    dl: DelayLine,
    dr: DelayLine,
    lfo: [Lfo; 6],
    voices: usize,
    rate: f64,
    depth: f64,
    base: f64,
}

impl MultiChorus {
    pub fn new(sr: f64) -> Self {
        Self {
            sr,
            dl: DelayLine::new(4096),
            dr: DelayLine::new(4096),
            lfo: [Lfo::default(); 6],
            voices: 4,
            rate: 0.6,
            depth: 3.0,
            base: 10.0,
        }
    }
}

impl Unit for MultiChorus {
    fn set(&mut self, v: &[f64]) {
        let ms = self.sr / 1000.0;
        self.rate = v[0];
        self.depth = v[1] * ms;
        self.voices = index_of(v[3])
            .and_then(|i| VOICES.get(i).copied())
            .unwrap_or(4);
        self.base = v[4] * ms;
        for (k, o) in self.lfo.iter_mut().enumerate() {
            o.phase = k as f64 / self.voices as f64;
        }
    }
    fn run(&mut self, l: &mut [f32], r: &mut [f32], from: usize, to: usize, _ctx: &Ctx) {
        let sr = self.sr;
        let ms = sr / 1000.0;
        let n = self.voices;
        let nl = 1.0 / n.div_ceil(2) as f64;
        let nr = 1.0 / (n / 2) as f64;
        for i in from..to {
            self.dl.write(l[i] as f64);
            self.dr.write(r[i] as f64);
            let mut yl = 0.0;
            let mut yr = 0.0;
            for k in 0..n {
                let s = self.lfo[k].sine(self.rate * (1.0 + k as f64 * 0.07), sr);
                let d = self.base + self.depth * (0.5 + 0.5 * s) + k as f64 * 0.3 * ms;
                if k & 1 == 1 {
                    yr += self.dr.read(d);
                } else {
                    yl += self.dl.read(d);
                }
            }
            l[i] = (yl * nl) as f32;
            r[i] = (yr * nr) as f32;
        }
    }
    fn reset(&mut self) {
        self.dl.reset();
        self.dr.reset();
    }
}

/// (stages, centre Hz, sweep octaves, built-in feedback) per model.
const PHASERS: [(usize, f64, f64, f64); 4] = [
    (4, 700.0, 2.5, 0.0),
    (4, 900.0, 3.0, 0.25),
    (4, 1000.0, 3.5, 0.0),
    (8, 600.0, 4.0, 0.4),
];

pub struct Phaser {
    sr: f64,
    al: [Allpass1; 8],
    ar: [Allpass1; 8],
    lfo: Lfo,
    rate: f64,
    depth: f64,
    model: (usize, f64, f64, f64),
    fb: f64,
    last_l: f64,
    last_r: f64,
    a: f64,
    b: f64,
}

impl Phaser {
    pub fn new(sr: f64) -> Self {
        Self {
            sr,
            al: [Allpass1::default(); 8],
            ar: [Allpass1::default(); 8],
            lfo: Lfo::default(),
            rate: 0.5,
            depth: 0.7,
            model: PHASERS[0],
            fb: 0.0,
            last_l: 0.0,
            last_r: 0.0,
            a: 0.0,
            b: 0.0,
        }
    }
}

impl Unit for Phaser {
    fn set(&mut self, v: &[f64]) {
        self.rate = v[0];
        self.depth = v[1] / 100.0;
        self.model = index_of(v[3])
            .and_then(|i| PHASERS.get(i).copied())
            .unwrap_or(PHASERS[0]);
        self.fb = 0.9f64.min(self.model.3 + (v[4] / 100.0) * 0.8);
    }
    fn begin(&mut self, _n: usize, _ctx: &Ctx) {
        self.a = 0.0;
        self.b = 0.0;
    }
    fn run(&mut self, l: &mut [f32], r: &mut [f32], from: usize, to: usize, _ctx: &Ctx) {
        let sr = self.sr;
        let (stages, centre, oct, _) = self.model;
        for i in from..to {
            let s = self.lfo.sine(self.rate, sr);
            if i & 15 == 0 {
                self.a = allpass_coef(centre * 2f64.powf(self.depth * oct * 0.5 * s), sr);
                self.b = allpass_coef(centre * 2f64.powf(self.depth * oct * 0.5 * -s), sr);
            }
            let mut xl = l[i] as f64 + self.fb * self.last_l;
            let mut xr = r[i] as f64 + self.fb * self.last_r;
            for k in 0..stages {
                xl = self.al[k].process(xl, self.a);
                xr = self.ar[k].process(xr, self.b);
            }
            self.last_l = safe_clip(xl);
            self.last_r = safe_clip(xr);
            l[i] = self.last_l as f32;
            r[i] = self.last_r as f32;
        }
    }
    fn reset(&mut self) {
        for x in self.al.iter_mut().chain(self.ar.iter_mut()) {
            x.reset();
        }
        self.lfo.reset();
        self.last_l = 0.0;
        self.last_r = 0.0;
    }
}

pub struct Flanger {
    sr: f64,
    dl: DelayLine,
    dr: DelayLine,
    lfo: Lfo,
    rate: f64,
    depth: f64,
    fb: f64,
}

impl Flanger {
    pub fn new(sr: f64) -> Self {
        Self {
            sr,
            dl: DelayLine::new(1024),
            dr: DelayLine::new(1024),
            lfo: Lfo::default(),
            rate: 0.25,
            depth: 0.6,
            fb: 0.5,
        }
    }
}

impl Unit for Flanger {
    fn set(&mut self, v: &[f64]) {
        self.rate = v[0];
        self.depth = v[1] / 100.0;
        self.fb = (v[3] / 100.0) * 0.9;
    }
    fn run(&mut self, l: &mut [f32], r: &mut [f32], from: usize, to: usize, _ctx: &Ctx) {
        let sr = self.sr;
        let ms = sr / 1000.0;
        for i in from..to {
            let ph = self.lfo.phase;
            let s = self.lfo.sine(self.rate, sr);
            let c = (2.0 * PI * (ph + 0.25)).sin();
            let yl = self
                .dl
                .read(0.3 * ms + self.depth * 6.0 * ms * (0.5 + 0.5 * s));
            let yr = self
                .dr
                .read(0.3 * ms + self.depth * 6.0 * ms * (0.5 + 0.5 * c));
            let (xl, xr) = (l[i] as f64, r[i] as f64);
            self.dl.write(safe_clip(xl + self.fb * yl));
            self.dr.write(safe_clip(xr + self.fb * yr));
            // The wet path carries the input too, so a 50% mix gives the classic comb.
            l[i] = ((xl + yl) * 0.5) as f32;
            r[i] = ((xr + yr) * 0.5) as f32;
        }
    }
    fn reset(&mut self) {
        self.dl.reset();
        self.dr.reset();
        self.lfo.reset();
    }
}

pub struct AutoWah {
    sr: f64,
    env: Follower,
    svf: Svf,
    sens: f64,
    q: f64,
    centre: f64,
}

impl AutoWah {
    pub fn new(sr: f64) -> Self {
        Self {
            sr,
            env: Follower::default(),
            svf: Svf::default(),
            sens: 0.6,
            q: 3.0,
            centre: 500.0,
        }
    }
}

impl Unit for AutoWah {
    fn set(&mut self, v: &[f64]) {
        self.sens = v[0] / 100.0;
        self.q = 0.707 + (v[1] / 100.0) * 9.0;
        self.centre = 200.0 * 10f64.powf(v[3] / 100.0);
        self.env.set(
            0.001 * 100f64.powf(v[4] / 100.0),
            0.01 * 100f64.powf(v[5] / 100.0),
            self.sr,
        );
    }
    fn run(&mut self, l: &mut [f32], r: &mut [f32], from: usize, to: usize, _ctx: &Ctx) {
        for i in from..to {
            let e = self
                .env
                .process((l[i] as f64).abs().max((r[i] as f64).abs()));
            if i & 7 == 0 {
                let hz = self.centre * 2f64.powf(self.sens * 5.0 * 1f64.min(e * 3.0));
                self.svf.set(clamp(hz, 40.0, 18000.0), self.q, self.sr);
            }
            l[i] = safe_clip(self.svf.left(l[i] as f64)) as f32;
            r[i] = safe_clip(self.svf.right(r[i] as f64)) as f32;
        }
    }
    fn reset(&mut self) {
        self.env.reset();
        self.svf.reset();
    }
}

pub struct AutoPan {
    sr: f64,
    lfo: Lfo,
    hz: f64,
}

impl AutoPan {
    pub fn new(sr: f64) -> Self {
        Self {
            sr,
            lfo: Lfo::default(),
            hz: 0.0,
        }
    }
}

impl Unit for AutoPan {
    fn set(&mut self, v: &[f64]) {
        self.hz = if v[0] == 0.0 {
            0.0
        } else {
            0.05 * 200f64.powf(v[0] / 100.0)
        };
    }
    fn run(&mut self, l: &mut [f32], r: &mut [f32], from: usize, to: usize, _ctx: &Ctx) {
        for i in from..to {
            let s = self.lfo.sine(self.hz, self.sr);
            let a = ((1.0 + s) * PI) / 4.0;
            l[i] = (l[i] as f64 * (a.cos() * SQRT_2)) as f32;
            r[i] = (r[i] as f64 * (a.sin() * SQRT_2)) as f32;
        }
    }
    fn reset(&mut self) {
        self.lfo.reset();
    }
}
