//! DSP for Pad FX 12-16: grains, repeats, delay and reverb.

use std::f64::consts::PI;

use super::blocks::{Capture, DelayLine, JumpReader, Rng, Svf, clamp, frames_per_beat, safe_clip};
use super::pad_specs::{DELAY_DIVS, REPEAT_DIVS};
use super::pad_units::listed_beats;
use super::reverb::{Fdn, ReverbSettings};
use super::{Ctx, Unit};
use crate::params::js_round;

const GRAINS: usize = 48;

pub struct Granulator {
    sr: f64,
    cap: Capture,
    rng: Rng,
    pos: [f64; GRAINS],
    age: [i32; GRAINS],
    len: [i32; GRAINS],
    pan: [f64; GRAINS],
    live: [bool; GRAINS],
    density: f64,
    fb: f64,
    grain_len: f64,
    until_next: f64,
    last_l: f64,
    last_r: f64,
    norm: f64,
}

impl Granulator {
    pub fn new(sr: f64) -> Self {
        Self {
            sr,
            cap: Capture::new(1 << 17),
            rng: Rng::new(1234),
            pos: [0.0; GRAINS],
            age: [0; GRAINS],
            len: [0; GRAINS],
            pan: [0.0; GRAINS],
            live: [false; GRAINS],
            density: 30.0,
            fb: 0.0,
            grain_len: 4410.0,
            until_next: 0.0,
            last_l: 0.0,
            last_r: 0.0,
            norm: 1.0,
        }
    }

    fn spawn(&mut self) {
        let Some(g) = self.live.iter().position(|&l| !l) else {
            return;
        };
        let len = self.grain_len;
        let back = len + js_round((0.5 + 0.5 * self.rng.noise()) * 0.3 * self.sr);
        self.pos[g] = (self.cap.pos - 1) as f64 - back;
        self.age[g] = 0;
        self.len[g] = len as i32;
        self.pan[g] = self.rng.noise() * 0.5;
        self.live[g] = true;
    }
}

impl Unit for Granulator {
    fn set(&mut self, v: &[f64]) {
        self.density = clamp(v[0], 1.0, 300.0);
        self.fb = (v[1] / 100.0) * 0.9;
        self.grain_len = js_round((clamp(v[2], 10.0, 200.0) / 1000.0) * self.sr);
    }
    fn begin(&mut self, _n: usize, _ctx: &Ctx) {
        let overlap = 1f64.max((self.density * self.grain_len) / self.sr);
        self.norm = 1.0 / overlap.sqrt();
    }
    fn run(&mut self, l: &mut [f32], r: &mut [f32], from: usize, to: usize, _ctx: &Ctx) {
        for i in from..to {
            self.cap.write(
                safe_clip(l[i] as f64 + self.fb * self.last_l),
                safe_clip(r[i] as f64 + self.fb * self.last_r),
            );
            self.until_next -= 1.0;
            if self.until_next <= 0.0 {
                let j = self.rng.noise();
                self.until_next = 1f64.max(js_round(
                    (self.sr / self.density) * (0.75 + 0.5 * (0.5 + 0.5 * j)),
                ));
                self.spawn();
            }
            let mut sl = 0.0;
            let mut sr = 0.0;
            for g in 0..GRAINS {
                if !self.live[g] {
                    continue;
                }
                let t = self.age[g] as f64 / self.len[g] as f64;
                let w = 0.5 - 0.5 * (2.0 * PI * t).cos();
                self.cap.read(self.pos[g] + self.age[g] as f64);
                sl += self.cap.out_l * w * (1.0 - self.pan[g]);
                sr += self.cap.out_r * w * (1.0 + self.pan[g]);
                self.age[g] += 1;
                if self.age[g] >= self.len[g] {
                    self.live[g] = false;
                }
            }
            self.last_l = safe_clip(sl * self.norm);
            self.last_r = safe_clip(sr * self.norm);
            l[i] = self.last_l as f32;
            r[i] = self.last_r as f32;
        }
    }
    fn reset(&mut self) {
        self.cap.reset();
        self.live = [false; GRAINS];
        self.until_next = 0.0;
        self.last_l = 0.0;
        self.last_r = 0.0;
    }
}

pub struct BeatRepeat {
    sr: f64,
    cap: Capture,
    reader: JumpReader,
    svf: Svf,
    beats: f64,
    reverse: bool,
    res: f64,
    start: i64,
    slice_len: i64,
    t: i64,
}

impl BeatRepeat {
    pub fn new(sr: f64) -> Self {
        Self {
            sr,
            cap: Capture::new(1 << 18),
            reader: JumpReader::default(),
            svf: Svf::default(),
            beats: 0.25,
            reverse: false,
            res: 0.0,
            start: -1,
            slice_len: 0,
            t: 0,
        }
    }
}

impl Unit for BeatRepeat {
    fn set(&mut self, v: &[f64]) {
        self.beats = listed_beats(&REPEAT_DIVS, v[0], "1/16");
        self.reverse = v[1] >= 1.0;
        self.res = v[2] / 100.0;
        self.svf.set(1400.0, 0.707 + self.res * 11.0, self.sr);
    }
    fn run(&mut self, l: &mut [f32], r: &mut [f32], from: usize, to: usize, ctx: &Ctx) {
        for i in from..to {
            if self.start < 0 {
                self.start = self.cap.pos;
                self.slice_len =
                    32f64.max(js_round(frames_per_beat(ctx.bpm, self.sr) * self.beats)) as i64;
                self.t = 0;
            }
            // Only the first slice is kept, so a long hold never overwrites what it repeats.
            if self.t < self.slice_len {
                self.cap.write(l[i] as f64, r[i] as f64);
            }
            let len = self.slice_len;
            let p = if self.t < len {
                self.start + self.t
            } else {
                let k = (self.t - len) % len;
                if self.reverse {
                    self.start + len - 1 - k
                } else {
                    self.start + k
                }
            };
            self.t += 1;
            self.reader.read(&mut self.cap, p as f64);
            let mut yl = self.reader.l;
            let mut yr = self.reader.r;
            if self.res > 0.0 {
                yl = safe_clip(self.svf.left(yl));
                yr = safe_clip(self.svf.right(yr));
            }
            l[i] = yl as f32;
            r[i] = yr as f32;
        }
    }
    fn reset(&mut self) {
        self.cap.reset();
        self.reader.reset();
        self.svf.reset();
        self.start = -1;
    }
}

pub struct RevStepper {
    sr: f64,
    cap: Capture,
    reader: JumpReader,
    beats: f64,
    repeats: i64,
    start: i64,
    t: i64,
    len: i64,
}

impl RevStepper {
    pub fn new(sr: f64) -> Self {
        Self {
            sr,
            cap: Capture::new(1 << 20),
            reader: JumpReader::default(),
            beats: 0.5,
            repeats: 4,
            start: -1,
            t: 0,
            len: 0,
        }
    }
}

impl Unit for RevStepper {
    fn set(&mut self, v: &[f64]) {
        self.beats = listed_beats(&REPEAT_DIVS, v[0], "1/8");
        self.repeats = clamp(js_round(v[1]), 2.0, 8.0) as i64;
    }
    fn run(&mut self, l: &mut [f32], r: &mut [f32], from: usize, to: usize, ctx: &Ctx) {
        for i in from..to {
            self.cap.write(l[i] as f64, r[i] as f64);
            if self.start < 0 {
                self.start = self.cap.pos - 1;
                self.t = 0;
            }
            if self.t % (self.len * self.repeats).max(1) == 0 {
                // Picks up tempo and parameter changes at each cycle.
                self.len =
                    32f64.max(js_round(frames_per_beat(ctx.bpm, self.sr) * self.beats)) as i64;
                self.start += self.t;
                self.t = 0;
            }
            let d = self.len;
            let j = self.t / d;
            let k = self.t % d;
            let p = if j == 0 || j % 2 == 0 {
                self.start + k
            } else {
                self.start + d - 1 - k
            };
            self.t += 1;
            self.reader.read(&mut self.cap, p as f64);
            l[i] = self.reader.l as f32;
            r[i] = self.reader.r as f32;
        }
    }
    fn reset(&mut self) {
        self.cap.reset();
        self.reader.reset();
        self.start = -1;
        self.len = 0;
    }
}

/// Wet only: the slot feeds it a pressure-scaled send.
pub struct PadDelay {
    sr: f64,
    dl: DelayLine,
    dr: DelayLine,
    beats: f64,
    fb: f64,
    mode: f64,
    d: f64,
    target: f64,
    k: f64,
}

impl PadDelay {
    pub fn new(sr: f64) -> Self {
        Self {
            sr,
            dl: DelayLine::new(1 << 19),
            dr: DelayLine::new(1 << 19),
            beats: 0.5,
            fb: 0.4,
            mode: 0.0,
            d: -1.0,
            target: 0.0,
            k: 0.0,
        }
    }
}

impl Unit for PadDelay {
    fn set(&mut self, v: &[f64]) {
        self.beats = listed_beats(&DELAY_DIVS, v[0], "1/8");
        self.fb = (v[1] / 100.0) * 0.95;
        self.mode = v[2];
    }
    fn tail_frames(&self, ctx: &Ctx) -> f64 {
        self.dl
            .max()
            .min(frames_per_beat(ctx.bpm, self.sr) * self.beats)
            + 256.0
    }
    fn begin(&mut self, _n: usize, ctx: &Ctx) {
        self.target = self
            .dl
            .max()
            .min(frames_per_beat(ctx.bpm, self.sr) * self.beats);
        if self.d < 0.0 {
            self.d = self.target;
        }
        self.k = 1.0 - (-1.0 / (0.05 * self.sr)).exp();
    }
    fn run(&mut self, l: &mut [f32], r: &mut [f32], from: usize, to: usize, _ctx: &Ctx) {
        for i in from..to {
            self.d += self.k * (self.target - self.d);
            let yl = self.dl.read(self.d - 1.0);
            let yr = self.dr.read(self.d - 1.0);
            let (xl, xr) = (l[i] as f64, r[i] as f64);
            if self.mode == 0.0 {
                self.dl.write(safe_clip(xl + self.fb * yl));
                self.dr.write(safe_clip(xr + self.fb * yr));
            } else if self.mode == 1.0 {
                self.dl.write(safe_clip(xl + self.fb * yr));
                self.dr.write(safe_clip(xr + self.fb * yl));
            } else {
                self.dl.write(safe_clip((xl + xr) * 0.5 + self.fb * yr));
                self.dr.write(safe_clip(self.fb * yl));
            }
            l[i] = yl as f32;
            r[i] = yr as f32;
        }
    }
    fn reset(&mut self) {
        self.dl.reset();
        self.dr.reset();
        self.d = -1.0;
    }
}

pub struct PadReverb {
    sr: f64,
    fdn: Fdn,
    pre: f64,
}

impl PadReverb {
    pub fn new(sr: f64) -> Self {
        Self {
            sr,
            fdn: Fdn::new(0.8, sr),
            pre: 0.0,
        }
    }
}

impl Unit for PadReverb {
    fn set(&mut self, v: &[f64]) {
        self.pre = (v[0] / 1000.0) * self.sr;
        self.fdn.set(&ReverbSettings {
            pre_delay_ms: v[0],
            rt60: 0.2 * 100f64.powf(v[1] / 100.0),
            diffusion: v[2] / 100.0,
            er_tail: 0.75,
            low_cut_hz: 60.0,
            damp_hz: 7000.0,
        });
    }
    fn tail_frames(&self, _ctx: &Ctx) -> f64 {
        self.pre + 4096.0
    }
    fn run(&mut self, l: &mut [f32], r: &mut [f32], from: usize, to: usize, _ctx: &Ctx) {
        for i in from..to {
            self.fdn.process(l[i] as f64, r[i] as f64);
            l[i] = self.fdn.l as f32;
            r[i] = self.fdn.r as f32;
        }
    }
    fn reset(&mut self) {
        self.fdn.reset();
    }
}
