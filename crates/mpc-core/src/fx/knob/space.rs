//! Knob FX delays and reverbs. Units with a Mix parameter render wet only; the slot blends.

use super::specs::{DELAY_SYNC, DIFF_SYNC, TAPE_TIMES};
use crate::fx::blocks::{
    DelayLine, Diffuser, Lfo, OnePole, clamp, frames_per_beat, safe_clip, tanhish,
};
use crate::fx::pad_units::listed_beats;
use crate::fx::reverb::{Fdn, ReverbSettings, Spring};
use crate::fx::{Ctx, Unit};

const LONG: usize = 1 << 20;

fn slew(seconds: f64, sr: f64) -> f64 {
    1.0 - (-1.0 / (0.001f64.max(seconds) * sr)).exp()
}

/// Delay and Diff Delay: free or synced time, damped feedback, stereo width; Diff Delay adds
/// allpass diffusion in the loop.
pub struct Echo {
    sr: f64,
    dl: DelayLine,
    dr: DelayLine,
    damp_l: OnePole,
    damp_r: OnePole,
    dif_l: Vec<Diffuser>,
    dif_r: Vec<Diffuser>,
    sync_list: &'static [&'static str],
    time: f64,
    sync: bool,
    fb: f64,
    width: f64,
    d: f64,
    diffuse: bool,
    target: f64,
    k: f64,
}

impl Echo {
    pub fn new(diffuse: bool, sr: f64) -> Self {
        let (dif_l, dif_r) = if diffuse {
            (
                [113.0, 337.0, 541.0].map(Diffuser::new).to_vec(),
                [127.0, 353.0, 563.0].map(Diffuser::new).to_vec(),
            )
        } else {
            (Vec::new(), Vec::new())
        };
        Self {
            sr,
            dl: DelayLine::new(LONG),
            dr: DelayLine::new(LONG),
            damp_l: OnePole::default(),
            damp_r: OnePole::default(),
            dif_l,
            dif_r,
            sync_list: if diffuse { &DIFF_SYNC } else { &DELAY_SYNC },
            time: 250.0,
            sync: false,
            fb: 0.35,
            width: 1.0,
            d: -1.0,
            diffuse,
            target: 0.0,
            k: 0.0,
        }
    }
}

impl Unit for Echo {
    fn set(&mut self, v: &[f64]) {
        let sr = self.sr;
        self.sync = v[3] >= 1.0;
        self.time = v[0];
        self.fb = (v[1] / 100.0) * 0.95;
        if self.diffuse {
            let g = (v[4] / 100.0) * 0.7;
            for d in self.dif_l.iter_mut().chain(self.dif_r.iter_mut()) {
                d.g = g;
            }
            let hz = 20000.0 * 2f64.powf(-(v[5] / 100.0) * 5.0);
            self.damp_l.set_hz(hz, sr);
            self.damp_r.set_hz(hz, sr);
            self.width = 1.0;
        } else {
            self.damp_l.set_hz(v[4], sr);
            self.damp_r.set_hz(v[4], sr);
            self.width = v[5] / 100.0;
        }
    }
    fn begin(&mut self, _n: usize, ctx: &Ctx) {
        let frames = if self.sync {
            frames_per_beat(ctx.bpm, self.sr) * listed_beats(self.sync_list, self.time, "1/8")
        } else {
            (self.time / 1000.0) * self.sr
        };
        self.target = clamp(frames, 1.0, self.dl.max());
        if self.d < 0.0 {
            self.d = self.target;
        }
        self.k = slew(0.05, self.sr);
    }
    fn run(&mut self, l: &mut [f32], r: &mut [f32], from: usize, to: usize, _ctx: &Ctx) {
        for i in from..to {
            self.d += self.k * (self.target - self.d);
            let mut yl = self.dl.read(self.d - 1.0);
            let mut yr = self.dr.read(self.d - 1.0);
            let mut fl = self.damp_l.lp(yl);
            let mut fr = self.damp_r.lp(yr);
            if self.diffuse {
                for d in &mut self.dif_l {
                    fl = d.process(fl);
                }
                for d in &mut self.dif_r {
                    fr = d.process(fr);
                }
            }
            self.dl.write(safe_clip(l[i] as f64 + self.fb * fl));
            self.dr.write(safe_clip(r[i] as f64 + self.fb * fr));
            let mid = (yl + yr) * 0.5;
            yl = mid + (yl - mid) * self.width;
            yr = mid + (yr - mid) * self.width;
            l[i] = yl as f32;
            r[i] = yr as f32;
        }
    }
    fn reset(&mut self) {
        self.dl.reset();
        self.dr.reset();
        self.damp_l.reset();
        self.damp_r.reset();
        for d in self.dif_l.iter_mut().chain(self.dif_r.iter_mut()) {
            d.reset();
        }
        self.d = -1.0;
    }
}

/// Tape loop: synced heads, saturating and darkening feedback, wow/flutter, time glides at the
/// Ramp rate.
pub struct TapeDelay {
    sr: f64,
    dl: DelayLine,
    dr: DelayLine,
    tone_l: OnePole,
    tone_r: OnePole,
    wow: Lfo,
    flutter: Lfo,
    beats: f64,
    fb: f64,
    wf: f64,
    ramp: f64,
    spread: f64,
    d: f64,
    target: f64,
    k: f64,
}

impl TapeDelay {
    pub fn new(sr: f64) -> Self {
        let mut tone_l = OnePole::default();
        let mut tone_r = OnePole::default();
        tone_l.set_hz(4500.0, sr);
        tone_r.set_hz(4500.0, sr);
        Self {
            sr,
            dl: DelayLine::new(LONG),
            dr: DelayLine::new(LONG),
            tone_l,
            tone_r,
            wow: Lfo::default(),
            flutter: Lfo::default(),
            beats: 0.5,
            fb: 0.4,
            wf: 0.2,
            ramp: 0.3,
            spread: 0.3,
            d: -1.0,
            target: 0.0,
            k: 0.0,
        }
    }
}

impl Unit for TapeDelay {
    fn set(&mut self, v: &[f64]) {
        self.beats = listed_beats(&TAPE_TIMES, v[0], "1/8");
        self.fb = (v[1] / 100.0) * 0.95;
        self.wf = v[3] / 100.0;
        self.ramp = v[4] / 100.0;
        self.spread = v[5] / 100.0;
    }
    fn begin(&mut self, _n: usize, ctx: &Ctx) {
        self.target = clamp(
            frames_per_beat(ctx.bpm, self.sr) * self.beats,
            1.0,
            self.dl.max() / 1.3,
        );
        if self.d < 0.0 {
            self.d = self.target;
        }
        self.k = slew(0.005 + self.ramp * 2.0, self.sr);
    }
    fn run(&mut self, l: &mut [f32], r: &mut [f32], from: usize, to: usize, _ctx: &Ctx) {
        let sr = self.sr;
        for i in from..to {
            self.d += self.k * (self.target - self.d);
            let w = self.wow.sine(0.45, sr);
            let f = self.flutter.sine(6.3, sr);
            let m = sr * self.wf * (0.002 * w + 0.0003 * f);
            let dl = clamp(self.d + m, 1.0, self.dl.max());
            let dr = clamp(self.d * (1.0 + self.spread * 0.25) + m, 1.0, self.dr.max());
            let yl = self.dl.read(dl - 1.0);
            let yr = self.dr.read(dr - 1.0);
            let fl = self.fb * tanhish(self.tone_l.lp(yl) * 1.2) / 1.2;
            self.dl.write(safe_clip(l[i] as f64 + fl));
            let fr = self.fb * tanhish(self.tone_r.lp(yr) * 1.2) / 1.2;
            self.dr.write(safe_clip(r[i] as f64 + fr));
            l[i] = yl as f32;
            r[i] = yr as f32;
        }
    }
    fn reset(&mut self) {
        self.dl.reset();
        self.dr.reset();
        self.tone_l.reset();
        self.tone_r.reset();
        self.wow.reset();
        self.flutter.reset();
        self.d = -1.0;
    }
}

pub struct SampleDelay {
    sr: f64,
    dl: DelayLine,
    dr: DelayLine,
    left: f64,
    right: f64,
}

impl SampleDelay {
    pub fn new(sr: f64) -> Self {
        let n = (0.26 * sr).ceil() as usize;
        Self {
            sr,
            dl: DelayLine::new(n),
            dr: DelayLine::new(n),
            left: 0.0,
            right: 0.0,
        }
    }
}

impl Unit for SampleDelay {
    fn set(&mut self, v: &[f64]) {
        self.left = (v[0] / 1000.0) * self.sr;
        self.right = (v[1] / 1000.0) * self.sr;
    }
    fn run(&mut self, l: &mut [f32], r: &mut [f32], from: usize, to: usize, _ctx: &Ctx) {
        for i in from..to {
            self.dl.write(l[i] as f64);
            self.dr.write(r[i] as f64);
            l[i] = self.dl.read(self.left) as f32;
            r[i] = self.dr.read(self.right) as f32;
        }
    }
    fn reset(&mut self) {
        self.dl.reset();
        self.dr.reset();
    }
}

pub struct Room {
    fdn: Fdn,
}

impl Room {
    pub fn new(size: f64, sr: f64) -> Self {
        Self {
            fdn: Fdn::new(size, sr),
        }
    }
}

impl Unit for Room {
    fn set(&mut self, v: &[f64]) {
        self.fdn.set(&ReverbSettings {
            pre_delay_ms: v[0],
            rt60: v[1],
            er_tail: v[3] / 100.0,
            diffusion: v[4] / 100.0,
            low_cut_hz: v[5],
            damp_hz: 9000.0,
        });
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

pub struct SpringReverb {
    s: Spring,
}

impl SpringReverb {
    pub fn new(sr: f64) -> Self {
        Self { s: Spring::new(sr) }
    }
}

impl Unit for SpringReverb {
    fn set(&mut self, v: &[f64]) {
        self.s.set(v[1], v[0], v[3] / 100.0, v[4] / 100.0, v[5]);
    }
    fn run(&mut self, l: &mut [f32], r: &mut [f32], from: usize, to: usize, _ctx: &Ctx) {
        for i in from..to {
            self.s.process(l[i] as f64, r[i] as f64);
            l[i] = self.s.l as f32;
            r[i] = self.s.r as f32;
        }
    }
    fn reset(&mut self) {
        self.s.reset();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fx::blocks::division_beats;

    #[test]
    fn sync_lists_parse() {
        assert_eq!(division_beats(DELAY_SYNC[6]), 0.5);
        assert_eq!(division_beats(TAPE_TIMES[2]), 3.0);
    }
}
