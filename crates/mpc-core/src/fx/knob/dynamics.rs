//! Knob FX dynamics: Bus Compressor, Limiter, Pumper, Transient, Noise Gate.

use super::specs::PUMP_SPEEDS;
use crate::fx::blocks::{Follower, clamp, coef, db_gain, flush, frames_per_beat, safe_clip};
use crate::fx::pad_units::listed_beats;
use crate::fx::{Ctx, Unit};
use crate::params::js_round;

/// 0-100 knob to seconds on an exponential scale.
fn time_of(v: f64, lo: f64, hi: f64) -> f64 {
    lo * (hi / lo).powf(clamp(v, 0.0, 100.0) / 100.0)
}

fn peak(l: f32, r: f32) -> f64 {
    (l as f64).abs().max((r as f64).abs())
}

pub struct BusCompressor {
    sr: f64,
    env: Follower,
    thr: f64,
    slope: f64,
    out: f64,
}

impl BusCompressor {
    pub fn new(sr: f64) -> Self {
        Self {
            sr,
            env: Follower::default(),
            thr: -18.0,
            slope: 0.75,
            out: 1.0,
        }
    }
}

impl Unit for BusCompressor {
    fn set(&mut self, v: &[f64]) {
        self.env.set(
            time_of(v[0], 0.0001, 0.1),
            time_of(v[1], 0.01, 2.0),
            self.sr,
        );
        self.thr = v[2];
        self.slope = 1.0 - 1.0 / 1f64.max(v[3]);
        self.out = db_gain(v[4]);
    }
    fn run(&mut self, l: &mut [f32], r: &mut [f32], from: usize, to: usize, _ctx: &Ctx) {
        for i in from..to {
            let e = self.env.process(peak(l[i], r[i]));
            let over = if e > 1e-6 {
                20.0 * e.log10() - self.thr
            } else {
                -1.0
            };
            let g = if over > 0.0 {
                10f64.powf((-over * self.slope) / 20.0)
            } else {
                1.0
            } * self.out;
            l[i] = safe_clip(l[i] as f64 * g) as f32;
            r[i] = safe_clip(r[i] as f64 * g) as f32;
        }
    }
    fn reset(&mut self) {
        self.env.reset();
    }
}

/// Instant-attack peak limiter: the output never passes the ceiling.
pub struct Limiter {
    sr: f64,
    gain: f64,
    ceil: f64,
    rel: f64,
    g: f64,
}

impl Limiter {
    pub fn new(sr: f64) -> Self {
        Self {
            sr,
            gain: 1.0,
            ceil: 1.0,
            rel: 1.0,
            g: 1.0,
        }
    }
}

impl Unit for Limiter {
    fn set(&mut self, v: &[f64]) {
        self.gain = db_gain(v[0]);
        self.ceil = db_gain(v[1]);
        self.rel = coef(v[2] / 1000.0, self.sr);
    }
    fn run(&mut self, l: &mut [f32], r: &mut [f32], from: usize, to: usize, _ctx: &Ctx) {
        for i in from..to {
            let xl = l[i] as f64 * self.gain;
            let xr = r[i] as f64 * self.gain;
            let p = xl.abs().max(xr.abs());
            let need = if p > self.ceil { self.ceil / p } else { 1.0 };
            self.g = need.min(self.g + self.rel * (1.0 - self.g));
            l[i] = (xl * self.g) as f32;
            r[i] = (xr * self.g) as f32;
        }
    }
    fn reset(&mut self) {
        self.g = 1.0;
    }
}

/// Tempo-synced ducking: drop at each division (Attack), stay down (Hold), recover (Release)
/// along Shape.
pub struct Pumper {
    sr: f64,
    beats: f64,
    curve: f64,
    depth: f64,
    a: f64,
    h: f64,
    rel: f64,
    free: f64,
    period: f64,
    start: f64,
    on: bool,
}

impl Pumper {
    pub fn new(sr: f64) -> Self {
        Self {
            sr,
            beats: 1.0,
            curve: 1.0,
            depth: 0.7,
            a: 0.05,
            h: 0.05,
            rel: 0.5,
            free: 0.0,
            period: 1.0,
            start: 0.0,
            on: false,
        }
    }

    fn gain_at(&self, ph: f64) -> f64 {
        let d = self.depth;
        if ph < self.a {
            return 1.0 - (d * ph) / self.a;
        }
        if ph < self.a + self.h {
            return 1.0 - d;
        }
        let u = (ph - self.a - self.h) / self.rel;
        if u < 1.0 {
            return 1.0 - d + d * u.powf(self.curve);
        }
        1.0
    }
}

impl Unit for Pumper {
    fn set(&mut self, v: &[f64]) {
        self.beats = listed_beats(&PUMP_SPEEDS, v[0], "1/4");
        self.curve = 2f64.powf((v[1] / 100.0 - 0.5) * 4.0);
        self.depth = v[2] / 100.0;
        self.a = 0.01 + 0.24 * (v[3] / 100.0);
        self.h = 0.5 * (v[4] / 100.0) * (1.0 - self.a);
        self.rel = (1.0 - self.a - self.h) * (0.2 + 0.8 * (v[5] / 100.0));
    }
    fn begin(&mut self, _n: usize, ctx: &Ctx) {
        self.on = self.depth != 0.0;
        if !self.on {
            return;
        }
        self.period = frames_per_beat(ctx.bpm, self.sr) * self.beats;
        self.start = if ctx.playing {
            ((ctx.tick / 960.0) % self.beats) * (self.period / self.beats)
        } else {
            self.free
        };
    }
    fn run(&mut self, l: &mut [f32], r: &mut [f32], from: usize, to: usize, _ctx: &Ctx) {
        if !self.on {
            return;
        }
        for i in from..to {
            let ph = ((self.start + i as f64) % self.period) / self.period;
            let g = self.gain_at(ph);
            l[i] = (l[i] as f64 * g) as f32;
            r[i] = (r[i] as f64 * g) as f32;
        }
    }
    fn end(&mut self, n: usize) {
        if self.on {
            self.free = (self.start + n as f64) % self.period;
        }
    }
    fn reset(&mut self) {
        self.free = 0.0;
    }
}

/// Boosts or cuts attacks and sustain from the gap between a fast and a slow envelope.
pub struct Transient {
    sr: f64,
    fast: Follower,
    slow: Follower,
    attack: f64,
    sustain: f64,
}

impl Transient {
    pub fn new(sr: f64) -> Self {
        let mut fast = Follower::default();
        fast.set(0.0005, 0.03, sr);
        Self {
            sr,
            fast,
            slow: Follower::default(),
            attack: 0.0,
            sustain: 0.0,
        }
    }
}

impl Unit for Transient {
    fn set(&mut self, v: &[f64]) {
        self.attack = v[0] / 100.0;
        self.sustain = v[2] / 100.0;
        self.slow.set(0.005 + (v[1] / 100.0) * 0.06, 0.2, self.sr);
    }
    fn run(&mut self, l: &mut [f32], r: &mut [f32], from: usize, to: usize, _ctx: &Ctx) {
        if self.attack == 0.0 && self.sustain == 0.0 {
            return;
        }
        for i in from..to {
            let x = peak(l[i], r[i]);
            let f = self.fast.process(x);
            let s = self.slow.process(x);
            let diff = 20.0 * ((f + 1e-9) / (s + 1e-9)).log10();
            let db = clamp(
                if diff > 0.0 {
                    self.attack * diff * 2.0
                } else {
                    self.sustain * -diff * 2.0
                },
                -24.0,
                12.0,
            );
            let g = 10f64.powf(db / 20.0);
            l[i] = safe_clip(l[i] as f64 * g) as f32;
            r[i] = safe_clip(r[i] as f64 * g) as f32;
        }
    }
    fn reset(&mut self) {
        self.fast.reset();
        self.slow.reset();
    }
}

pub struct NoiseGate {
    sr: f64,
    env: Follower,
    thr: f64,
    floor: f64,
    att: f64,
    rel: f64,
    hold_frames: f64,
    held: f64,
    g: f64,
}

impl NoiseGate {
    pub fn new(sr: f64) -> Self {
        let mut env = Follower::default();
        env.set(0.0001, 0.01, sr);
        Self {
            sr,
            env,
            thr: 0.0,
            floor: 0.0,
            att: 1.0,
            rel: 1.0,
            hold_frames: 0.0,
            held: 0.0,
            g: 1.0,
        }
    }
}

impl Unit for NoiseGate {
    fn set(&mut self, v: &[f64]) {
        self.thr = db_gain(v[0]);
        self.floor = db_gain(v[1]);
        self.att = coef(v[3] / 1000.0, self.sr);
        self.hold_frames = js_round((v[4] / 1000.0) * self.sr);
        self.rel = coef(v[5] / 1000.0, self.sr);
    }
    fn run(&mut self, l: &mut [f32], r: &mut [f32], from: usize, to: usize, _ctx: &Ctx) {
        if self.floor == 1.0 {
            return;
        }
        for i in from..to {
            let e = self.env.process(peak(l[i], r[i]));
            let mut open = e >= self.thr;
            if open {
                self.held = self.hold_frames;
            } else if self.held > 0.0 {
                self.held -= 1.0;
                open = true;
            }
            let target = if open { 1.0 } else { self.floor };
            let k = if target > self.g { self.att } else { self.rel };
            self.g = flush(self.g + k * (target - self.g));
            l[i] = (l[i] as f64 * self.g) as f32;
            r[i] = (r[i] as f64 * self.g) as f32;
        }
    }
    fn reset(&mut self) {
        self.env.reset();
        self.g = 1.0;
        self.held = 0.0;
    }
}
