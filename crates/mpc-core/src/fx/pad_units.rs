//! DSP for Pad FX 1-11. Each unit renders its full effect in place; the Pad FX slot blends it
//! with the dry signal by pad pressure.

use std::f64::consts::PI;

use super::blocks::{
    Allpass1, Biquad, BiquadKind, Capture, DelayLine, JumpReader, Lfo, OnePole, Rng, Svf,
    allpass_coef, clamp, division_beats, flush, frames_per_beat, safe_clip, tanhish,
};
use super::pad_specs::{COLOR_MODES, SPEEDS};
use super::{Ctx, Unit};
use crate::params::js_round;

fn pick<'a>(list: &[&'a str], v: f64, fallback: &'a str) -> &'a str {
    if v >= 0.0 && v.fract() == 0.0 {
        list.get(v as usize).copied().unwrap_or(fallback)
    } else {
        fallback
    }
}

pub(super) fn speed_beats(v: f64, fallback: &str) -> f64 {
    division_beats(pick(&SPEEDS, v, fallback))
}

pub(super) fn listed_beats(list: &[&str], v: f64, fallback: &str) -> f64 {
    division_beats(pick(list, v, fallback))
}

fn mix_into(x: &mut f32, amount: f64, y: f64) {
    let v = *x as f64;
    *x = (v + amount * (y - v)) as f32;
}

const HALF_SPEEDS: [f64; 3] = [1.5, 2.0, 4.0];

pub struct HalfSpeed {
    sr: f64,
    cap: Capture,
    reader: JumpReader,
    speed: f64,
    mix: f64,
    seg_start: i64,
    seg_out: f64,
    seg: f64,
}

impl HalfSpeed {
    pub fn new(sr: f64) -> Self {
        Self {
            sr,
            cap: Capture::new(1 << 19),
            reader: JumpReader::default(),
            speed: 2.0,
            mix: 1.0,
            seg_start: -1,
            seg_out: 0.0,
            seg: 0.0,
        }
    }
}

impl Unit for HalfSpeed {
    fn set(&mut self, v: &[f64]) {
        self.speed = if v[0] >= 0.0 && v[0].fract() == 0.0 {
            HALF_SPEEDS.get(v[0] as usize).copied().unwrap_or(2.0)
        } else {
            2.0
        };
        self.mix = v[1] / 100.0;
    }
    fn begin(&mut self, _n: usize, ctx: &Ctx) {
        self.seg = js_round(frames_per_beat(ctx.bpm, self.sr));
    }
    fn run(&mut self, l: &mut [f32], r: &mut [f32], from: usize, to: usize, _ctx: &Ctx) {
        for i in from..to {
            self.cap.write(l[i] as f64, r[i] as f64);
            if self.seg_start < 0 || self.seg_out >= self.seg {
                self.seg_start = self.cap.pos - 1;
                self.seg_out = 0.0;
            }
            let p = self.seg_start as f64 + self.seg_out / self.speed;
            self.reader.read(&mut self.cap, p);
            self.seg_out += 1.0;
            mix_into(&mut l[i], self.mix, self.reader.l);
            mix_into(&mut r[i], self.mix, self.reader.r);
        }
    }
    fn reset(&mut self) {
        self.cap.reset();
        self.reader.reset();
        self.seg_start = -1;
    }
}

/// Chorus and Flanger.
pub struct ModDelay {
    sr: f64,
    dl: DelayLine,
    dr: DelayLine,
    lfo: Lfo,
    rate: f64,
    depth: f64,
    fb: f64,
    base: f64,
    sweep: f64,
    max_fb: f64,
}

impl ModDelay {
    pub fn new(base_ms: f64, sweep_ms: f64, max_fb: f64, sr: f64) -> Self {
        Self {
            sr,
            dl: DelayLine::new(2048),
            dr: DelayLine::new(2048),
            lfo: Lfo::default(),
            rate: 1.0,
            depth: 0.5,
            fb: 0.0,
            base: (base_ms / 1000.0) * sr,
            sweep: (sweep_ms / 1000.0) * sr,
            max_fb,
        }
    }
}

impl Unit for ModDelay {
    fn set(&mut self, v: &[f64]) {
        self.rate = v[0];
        self.depth = v[1] / 100.0;
        self.fb = (v[2] / 100.0) * self.max_fb;
    }
    fn run(&mut self, l: &mut [f32], r: &mut [f32], from: usize, to: usize, _ctx: &Ctx) {
        for i in from..to {
            let ph = self.lfo.phase;
            let s = self.lfo.sine(self.rate, self.sr);
            let c = (2.0 * PI * (ph + 0.25)).sin();
            let yl = self
                .dl
                .read(self.base + self.depth * self.sweep * (0.5 + 0.5 * s));
            let yr = self
                .dr
                .read(self.base + self.depth * self.sweep * (0.5 + 0.5 * c));
            let (xl, xr) = (l[i] as f64, r[i] as f64);
            self.dl.write(safe_clip(xl + self.fb * yl));
            self.dr.write(safe_clip(xr + self.fb * yr));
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

const STAGES: usize = 6;

pub struct Phaser {
    sr: f64,
    al: [Allpass1; STAGES],
    ar: [Allpass1; STAGES],
    lfo: Lfo,
    fb: f64,
    beats: f64,
    range: f64,
    last_l: f64,
    last_r: f64,
    hz: f64,
    a: f64,
}

impl Phaser {
    pub fn new(sr: f64) -> Self {
        Self {
            sr,
            al: [Allpass1::default(); STAGES],
            ar: [Allpass1::default(); STAGES],
            lfo: Lfo::default(),
            fb: 0.0,
            beats: 1.0,
            range: 0.7,
            last_l: 0.0,
            last_r: 0.0,
            hz: 0.0,
            a: 0.0,
        }
    }
}

impl Unit for Phaser {
    fn set(&mut self, v: &[f64]) {
        self.fb = (v[0] / 100.0) * 0.85;
        self.beats = speed_beats(v[1], "1/4");
        self.range = v[2] / 100.0;
    }
    fn begin(&mut self, _n: usize, ctx: &Ctx) {
        self.lfo.sync(ctx.playing, ctx.tick, self.beats);
        self.hz = ctx.bpm / 60.0 / self.beats;
        self.a = 0.0;
    }
    fn run(&mut self, l: &mut [f32], r: &mut [f32], from: usize, to: usize, _ctx: &Ctx) {
        for i in from..to {
            let s = self.lfo.sine(self.hz, self.sr);
            if i & 15 == 0 {
                self.a = allpass_coef(500.0 * 2f64.powf(self.range * 4.0 * s), self.sr);
            }
            let (il, ir) = (l[i] as f64, r[i] as f64);
            let mut xl = il + self.fb * self.last_l;
            let mut xr = ir + self.fb * self.last_r;
            for k in 0..STAGES {
                xl = self.al[k].process(xl, self.a);
                xr = self.ar[k].process(xr, self.a);
            }
            self.last_l = safe_clip(xl);
            self.last_r = safe_clip(xr);
            l[i] = ((il + self.last_l) * 0.5) as f32;
            r[i] = ((ir + self.last_r) * 0.5) as f32;
        }
    }
    fn reset(&mut self) {
        for a in self.al.iter_mut().chain(self.ar.iter_mut()) {
            a.reset();
        }
        self.lfo.reset();
        self.last_l = 0.0;
        self.last_r = 0.0;
    }
}

pub struct Comb {
    sr: f64,
    dl: DelayLine,
    dr: DelayLine,
    lfo: Lfo,
    beats: f64,
    hz: f64,
}

impl Comb {
    pub fn new(sr: f64) -> Self {
        Self {
            sr,
            dl: DelayLine::new(1024),
            dr: DelayLine::new(1024),
            lfo: Lfo::default(),
            beats: 1.0,
            hz: 0.0,
        }
    }
}

impl Unit for Comb {
    fn set(&mut self, v: &[f64]) {
        self.beats = speed_beats(v[0], "1/4");
    }
    fn begin(&mut self, _n: usize, ctx: &Ctx) {
        self.lfo.sync(ctx.playing, ctx.tick, self.beats);
        self.hz = ctx.bpm / 60.0 / self.beats;
    }
    fn run(&mut self, l: &mut [f32], r: &mut [f32], from: usize, to: usize, _ctx: &Ctx) {
        for i in from..to {
            let s = self.lfo.sine(self.hz, self.sr);
            let d = self.sr * (0.001 + 0.0045 * (1.0 + s));
            let yl = self.dl.read(d);
            let yr = self.dr.read(d * 1.01);
            let (xl, xr) = (l[i] as f64, r[i] as f64);
            self.dl.write(safe_clip(xl + 0.55 * yl));
            self.dr.write(safe_clip(xr + 0.55 * yr));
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SweepKind {
    Lp,
    Hp,
    Bp,
}

/// Pressure moves the cutoff; the LFO sweeps around it by Range at Speed.
pub struct SweepFilter {
    sr: f64,
    amount: f64,
    svf: Svf,
    lfo: Lfo,
    q: f64,
    beats: f64,
    range: f64,
    kind: SweepKind,
    hz: f64,
    base: f64,
}

impl SweepFilter {
    pub fn new(kind: SweepKind, sr: f64) -> Self {
        let mut svf = Svf::default();
        svf.mode = match kind {
            SweepKind::Lp => 0,
            SweepKind::Bp => 1,
            SweepKind::Hp => 2,
        };
        Self {
            sr,
            amount: 0.0,
            svf,
            lfo: Lfo::default(),
            q: 0.707,
            beats: 4.0,
            range: 0.3,
            kind,
            hz: 0.0,
            base: 0.0,
        }
    }

    fn base(&self) -> f64 {
        let a = self.amount;
        match self.kind {
            SweepKind::Lp => 18000.0 * 2f64.powf(-7.5 * a),
            SweepKind::Hp => 20.0 * 2f64.powf(8.5 * a),
            SweepKind::Bp => 150.0 * 2f64.powf(5.5 * a),
        }
    }
}

impl Unit for SweepFilter {
    fn set(&mut self, v: &[f64]) {
        self.q = 0.707 + (v[0] / 100.0) * 9.3;
        self.beats = speed_beats(v[1], "1 bar");
        self.range = v[2] / 100.0;
    }
    fn set_amount(&mut self, amount: f64) {
        self.amount = amount;
    }
    fn begin(&mut self, _n: usize, ctx: &Ctx) {
        self.lfo.sync(ctx.playing, ctx.tick, self.beats);
        self.hz = ctx.bpm / 60.0 / self.beats;
        self.base = self.base();
    }
    fn run(&mut self, l: &mut [f32], r: &mut [f32], from: usize, to: usize, _ctx: &Ctx) {
        for i in from..to {
            let s = self.lfo.sine(self.hz, self.sr);
            if i & 15 == 0 {
                let hz = clamp(self.base * 2f64.powf(self.range * 3.0 * s), 20.0, 20000.0);
                self.svf.set(hz, self.q, self.sr);
            }
            l[i] = safe_clip(self.svf.left(l[i] as f64)) as f32;
            r[i] = safe_clip(self.svf.right(r[i] as f64)) as f32;
        }
    }
    fn reset(&mut self) {
        self.svf.reset();
        self.lfo.reset();
    }
}

pub struct RingMod {
    sr: f64,
    amount: f64,
    lfo: Lfo,
    max: f64,
    hz: f64,
}

impl RingMod {
    pub fn new(sr: f64) -> Self {
        Self {
            sr,
            amount: 0.0,
            lfo: Lfo::default(),
            max: 200.0,
            hz: 0.0,
        }
    }
}

impl Unit for RingMod {
    fn set(&mut self, v: &[f64]) {
        self.max = v[0];
    }
    fn set_amount(&mut self, amount: f64) {
        self.amount = amount;
    }
    fn begin(&mut self, _n: usize, _ctx: &Ctx) {
        self.hz = self.max * self.amount * self.amount;
    }
    fn run(&mut self, l: &mut [f32], r: &mut [f32], from: usize, to: usize, _ctx: &Ctx) {
        for i in from..to {
            let m = self.lfo.sine(self.hz, self.sr);
            l[i] = (l[i] as f64 * m) as f32;
            r[i] = (r[i] as f64 * m) as f32;
        }
    }
    fn reset(&mut self) {
        self.lfo.reset();
    }
}

pub struct LoFi {
    q: f64,
    hold: f64,
    phase: f64,
    hl: f64,
    hr: f64,
}

impl LoFi {
    pub fn new() -> Self {
        Self {
            q: 128.0,
            hold: 1.0,
            phase: 1.0,
            hl: 0.0,
            hr: 0.0,
        }
    }
}

impl Unit for LoFi {
    fn set(&mut self, v: &[f64]) {
        self.q = 2f64.powf(clamp(v[0], 1.0, 24.0) - 1.0);
        self.hold = 1.0 + (v[1] / 100.0) * 31.0;
    }
    fn run(&mut self, l: &mut [f32], r: &mut [f32], from: usize, to: usize, _ctx: &Ctx) {
        let q = self.q;
        for i in from..to {
            self.phase += 1.0 / self.hold;
            if self.phase >= 1.0 {
                self.phase -= self.phase.floor();
                self.hl = js_round(l[i] as f64 * q) / q;
                self.hr = js_round(r[i] as f64 * q) / q;
            }
            l[i] = self.hl as f32;
            r[i] = self.hr as f32;
        }
    }
    fn reset(&mut self) {
        self.phase = 1.0;
        self.hl = 0.0;
        self.hr = 0.0;
    }
}

const COLOR_EQ: [(f64, f64, f64); 6] = [
    (40.0, 7500.0, 2.0),
    (20.0, 18000.0, 0.0),
    (30.0, 9000.0, 3.0),
    (45.0, 10000.0, 1.0),
    (20.0, 16000.0, 0.0),
    (450.0, 3000.0, 0.0),
];

pub struct Color {
    sr: f64,
    mode: usize,
    configured: bool,
    dl: DelayLine,
    dr: DelayLine,
    slow: Lfo,
    fast: Lfo,
    hp: Biquad,
    lp: Biquad,
    shelf: Biquad,
    rng: Rng,
    crackle: f64,
    hiss_lp: OnePole,
}

impl Color {
    pub fn new(sr: f64) -> Self {
        Self {
            sr,
            mode: 0,
            configured: false,
            dl: DelayLine::new(512),
            dr: DelayLine::new(512),
            slow: Lfo::default(),
            fast: Lfo::default(),
            hp: Biquad::default(),
            lp: Biquad::default(),
            shelf: Biquad::default(),
            rng: Rng::new(77),
            crackle: 0.0,
            hiss_lp: OnePole::default(),
        }
    }
}

impl Unit for Color {
    fn set(&mut self, v: &[f64]) {
        let mode = clamp(js_round(v[0]), 0.0, (COLOR_MODES.len() - 1) as f64) as usize;
        if mode == self.mode && self.configured {
            return;
        }
        self.mode = mode;
        self.configured = true;
        let (hp_hz, lp_hz, shelf_db) = COLOR_EQ[mode];
        let sr = self.sr;
        self.hp.set(BiquadKind::Hp, hp_hz, 0.707, 0.0, sr);
        let q = if mode == 5 { 1.2 } else { 0.707 };
        self.lp.set(BiquadKind::Lp, lp_hz, q, 0.0, sr);
        self.shelf
            .set(BiquadKind::LowShelf, 150.0, 0.707, shelf_db, sr);
        self.hiss_lp.set_hz(6000.0, sr);
    }
    fn run(&mut self, l: &mut [f32], r: &mut [f32], from: usize, to: usize, _ctx: &Ctx) {
        let m = self.mode;
        let wow = match m {
            0 => 0.0012,
            1 => 0.0008,
            3 => 0.0006,
            _ => 0.0,
        };
        let flutter = match m {
            1 => 0.0004,
            0 => 0.0001,
            _ => 0.0,
        };
        let noise = match m {
            0 => 0.004,
            3 => 0.002,
            5 => 0.006,
            _ => 0.0,
        };
        let sr = self.sr;
        for i in from..to {
            let mut xl = l[i] as f64;
            let mut xr = r[i] as f64;
            if wow > 0.0 || flutter > 0.0 {
                let s = self.slow.sine(if m == 1 { 0.9 } else { 0.5 }, sr);
                let f = self.fast.sine(if m == 1 { 7.0 } else { 11.0 }, sr);
                let d = sr * (0.003 + wow * (1.0 + s) + flutter * (1.0 + f));
                self.dl.write(xl);
                self.dr.write(xr);
                xl = self.dl.read(d);
                xr = self.dr.read(d);
            }
            match m {
                2 => {
                    xl = (tanhish(1.8 * xl + 0.15) - 0.1488) * 0.7;
                    xr = (tanhish(1.8 * xr + 0.15) - 0.1488) * 0.7;
                }
                4 => {
                    xl = tanhish(2.5 * xl) * 0.6;
                    xr = tanhish(2.5 * xr) * 0.6;
                }
                5 => {
                    xl = tanhish(3.0 * xl) * 0.5;
                    xr = tanhish(3.0 * xr) * 0.5;
                }
                0 => {
                    xl = tanhish(1.3 * xl) * 0.85;
                    xr = tanhish(1.3 * xr) * 0.85;
                }
                _ => {}
            }
            if noise > 0.0 {
                let n = self.rng.noise();
                let h = self.hiss_lp.lp(n) * noise;
                xl += h;
                xr += h;
            }
            if m == 3 {
                if self.crackle > 0.0 {
                    self.crackle *= 0.6;
                } else if self.rng.noise() > 0.9997 {
                    self.crackle = 0.15 * self.rng.noise();
                }
                self.crackle = flush(self.crackle);
                xl += self.crackle;
                xr += self.crackle;
            }
            l[i] = self.lp.left(self.hp.left(self.shelf.left(xl))) as f32;
            r[i] = self.lp.right(self.hp.right(self.shelf.right(xr))) as f32;
        }
    }
    fn reset(&mut self) {
        self.dl.reset();
        self.dr.reset();
        self.hp.reset();
        self.lp.reset();
        self.shelf.reset();
        self.hiss_lp.reset();
        self.crackle = 0.0;
    }
}
