//! Reverbs: an 8-line feedback delay network with size presets (room and hall reverbs, the
//! Pad FX reverb) and a dispersive spring model. Line lengths are in frames, as in term-mpc.

use super::blocks::{
    Allpass1, DelayLine, Diffuser, OnePole, allpass_coef, clamp, flush, safe_clip,
};
use crate::params::js_round;

const LINES: [f64; 8] = [
    1123.0, 1291.0, 1447.0, 1621.0, 1789.0, 1951.0, 2137.0, 2311.0,
];
const DIFF: [f64; 4] = [142.0, 107.0, 379.0, 277.0];
const ER_TAPS: [(f64, f64); 6] = [
    (190.0, 0.84),
    (347.0, 0.66),
    (601.0, 0.55),
    (887.0, 0.42),
    (1171.0, 0.33),
    (1499.0, 0.25),
];
const MAX_SIZE: f64 = 1.4;

fn max_pre(sr: f64) -> f64 {
    (0.25 * sr).ceil() + 8.0
}

#[derive(Debug, Clone, Copy)]
pub struct ReverbSettings {
    /// Seconds to decay 60 dB; infinity freezes the tail.
    pub rt60: f64,
    pub pre_delay_ms: f64,
    /// 0..1: input diffusion strength.
    pub diffusion: f64,
    /// 0 = early reflections only, 1 = tail only.
    pub er_tail: f64,
    pub low_cut_hz: f64,
    pub damp_hz: f64,
}

#[derive(Debug, Clone)]
pub struct Fdn {
    sr: f64,
    lines: Vec<DelayLine>,
    len: [f64; 8],
    gain: [f64; 8],
    damp: [OnePole; 8],
    pre_l: DelayLine,
    pre_r: DelayLine,
    cut_l: OnePole,
    cut_r: OnePole,
    dif_l: Vec<Diffuser>,
    dif_r: Vec<Diffuser>,
    er: DelayLine,
    pre: f64,
    er_mix: f64,
    damp_on: bool,
    pub l: f64,
    pub r: f64,
}

impl Fdn {
    pub fn new(size: f64, sr: f64) -> Self {
        let s = clamp(size, 0.1, MAX_SIZE);
        let len = LINES.map(|n| js_round(n * s));
        let mp = max_pre(sr) as usize;
        Self {
            sr,
            lines: len
                .iter()
                .map(|&n| DelayLine::new(n as usize + 4))
                .collect(),
            len,
            gain: [0.0; 8],
            damp: [OnePole::default(); 8],
            pre_l: DelayLine::new(mp),
            pre_r: DelayLine::new(mp),
            cut_l: OnePole::default(),
            cut_r: OnePole::default(),
            dif_l: DIFF
                .iter()
                .map(|&n| Diffuser::new(js_round(n * s.max(0.5))))
                .collect(),
            dif_r: DIFF
                .iter()
                .map(|&n| Diffuser::new(js_round(n * s.max(0.5) * 1.07)))
                .collect(),
            er: DelayLine::new(1600),
            pre: 0.0,
            er_mix: 0.5,
            damp_on: true,
            l: 0.0,
            r: 0.0,
        }
    }

    pub fn set(&mut self, p: &ReverbSettings) {
        let sr = self.sr;
        let freeze = !p.rt60.is_finite();
        let rt = 0.05f64.max(p.rt60);
        for i in 0..8 {
            self.gain[i] = if freeze {
                1.0
            } else {
                10f64.powf((-3.0 * self.len[i]) / (rt * sr))
            };
        }
        self.pre = clamp((p.pre_delay_ms / 1000.0) * sr, 0.0, max_pre(sr) - 4.0);
        let g = 0.15 + 0.6 * clamp(p.diffusion, 0.0, 1.0);
        for d in self.dif_l.iter_mut().chain(self.dif_r.iter_mut()) {
            d.g = g;
        }
        self.er_mix = clamp(p.er_tail, 0.0, 1.0);
        self.cut_l.set_hz(p.low_cut_hz, sr);
        self.cut_r.set_hz(p.low_cut_hz, sr);
        self.damp_on = !freeze && p.damp_hz < 19000.0;
        for d in &mut self.damp {
            d.set_hz(p.damp_hz, sr);
        }
    }

    /// One stereo frame; the wet result is left in `l`/`r`.
    pub fn process(&mut self, in_l: f64, in_r: f64) {
        self.pre_l.write(in_l);
        self.pre_r.write(in_r);
        let mut a = self.cut_l.hp(self.pre_l.read(self.pre));
        let mut b = self.cut_r.hp(self.pre_r.read(self.pre));
        self.er.write((a + b) * 0.5);
        let mut er_l = 0.0;
        let mut er_r = 0.0;
        for (k, &(tap, g)) in ER_TAPS.iter().enumerate() {
            let v = self.er.read(tap) * g;
            if k & 1 == 1 {
                er_r += v;
            } else {
                er_l += v;
            }
        }
        for d in &mut self.dif_l {
            a = d.process(a);
        }
        for d in &mut self.dif_r {
            b = d.process(b);
        }

        let mut o = [0.0; 8];
        for (i, out) in o.iter_mut().enumerate() {
            let v = self.lines[i].read(self.len[i] - 1.0) * self.gain[i];
            *out = if self.damp_on { self.damp[i].lp(v) } else { v };
        }
        let (s0, d0, s1, d1) = (o[0] + o[1], o[0] - o[1], o[2] + o[3], o[2] - o[3]);
        let (s2, d2, s3, d3) = (o[4] + o[5], o[4] - o[5], o[6] + o[7], o[6] - o[7]);
        let (t0, t1, t2, t3) = (s0 + s1, d0 + d1, s0 - s1, d0 - d1);
        let (t4, t5, t6, t7) = (s2 + s3, d2 + d3, s2 - s3, d2 - d3);
        let k = 0.35355339059327373;
        let fb = [
            t0 + t4,
            t1 + t5,
            t2 + t6,
            t3 + t7,
            t0 - t4,
            t1 - t5,
            t2 - t6,
            t3 - t7,
        ];
        for (i, (line, f)) in self.lines.iter_mut().zip(fb).enumerate() {
            let inj = if i & 1 == 1 { b } else { a };
            line.write(flush(safe_clip(f * k + inj * 0.5)));
        }
        let tail_l = (o[0] + o[2] + o[4] + o[6]) * 0.25;
        let tail_r = (o[1] + o[3] + o[5] + o[7]) * 0.25;
        let m = self.er_mix;
        self.l = er_l * 0.4 * (1.0 - m) + tail_l * m;
        self.r = er_r * 0.4 * (1.0 - m) + tail_r * m;
    }

    pub fn reset(&mut self) {
        for d in &mut self.lines {
            d.reset();
        }
        for d in &mut self.damp {
            d.reset();
        }
        for d in self.dif_l.iter_mut().chain(self.dif_r.iter_mut()) {
            d.reset();
        }
        self.pre_l.reset();
        self.pre_r.reset();
        self.er.reset();
        self.cut_l.reset();
        self.cut_r.reset();
    }
}

const SPRING_STAGES: usize = 12;

/// Spring tank: a chain of allpasses (the dispersion chirp) inside a feedback delay, per channel.
#[derive(Debug, Clone)]
pub struct Spring {
    sr: f64,
    ap_l: [Allpass1; SPRING_STAGES],
    ap_r: [Allpass1; SPRING_STAGES],
    d_l: DelayLine,
    d_r: DelayLine,
    pre_l: DelayLine,
    pre_r: DelayLine,
    cut_l: OnePole,
    cut_r: OnePole,
    tone_l: OnePole,
    tone_r: OnePole,
    dif_l: Diffuser,
    dif_r: Diffuser,
    len_l: f64,
    len_r: f64,
    g_l: f64,
    g_r: f64,
    ap: f64,
    pre: f64,
    width: f64,
    fb_l: f64,
    fb_r: f64,
    pub l: f64,
    pub r: f64,
}

impl Spring {
    pub fn new(sr: f64) -> Self {
        let mp = max_pre(sr) as usize;
        Self {
            sr,
            ap_l: [Allpass1::default(); SPRING_STAGES],
            ap_r: [Allpass1::default(); SPRING_STAGES],
            d_l: DelayLine::new(4096),
            d_r: DelayLine::new(4096),
            pre_l: DelayLine::new(mp),
            pre_r: DelayLine::new(mp),
            cut_l: OnePole::default(),
            cut_r: OnePole::default(),
            tone_l: OnePole::default(),
            tone_r: OnePole::default(),
            dif_l: Diffuser::new(311.0),
            dif_r: Diffuser::new(277.0),
            len_l: js_round(0.0331 * sr),
            len_r: js_round(0.0373 * sr),
            g_l: 0.5,
            g_r: 0.5,
            ap: allpass_coef(1200.0, sr),
            pre: 0.0,
            width: 1.0,
            fb_l: 0.0,
            fb_r: 0.0,
            l: 0.0,
            r: 0.0,
        }
    }

    pub fn set(
        &mut self,
        time_sec: f64,
        pre_delay_ms: f64,
        width: f64,
        diffusion: f64,
        low_cut_hz: f64,
    ) {
        let sr = self.sr;
        let t = 0.1f64.max(time_sec);
        self.g_l = 10f64.powf((-3.0 * self.len_l) / (t * sr));
        self.g_r = 10f64.powf((-3.0 * self.len_r) / (t * sr));
        self.pre = clamp((pre_delay_ms / 1000.0) * sr, 0.0, max_pre(sr) - 4.0);
        self.width = clamp(width, 0.0, 1.0);
        let g = 0.1 + 0.6 * clamp(diffusion, 0.0, 1.0);
        self.dif_l.g = g;
        self.dif_r.g = g;
        self.cut_l.set_hz(low_cut_hz, sr);
        self.cut_r.set_hz(low_cut_hz, sr);
        self.tone_l.set_hz(4500.0, sr);
        self.tone_r.set_hz(4500.0, sr);
    }

    pub fn process(&mut self, in_l: f64, in_r: f64) {
        self.pre_l.write(in_l);
        self.pre_r.write(in_r);
        let mono = (self.pre_l.read(self.pre) + self.pre_r.read(self.pre)) * 0.5;
        let mut a = self.cut_l.hp(mono) + self.fb_l;
        let mut b = self.cut_r.hp(mono) + self.fb_r;
        for i in 0..SPRING_STAGES {
            a = self.ap_l[i].process(a, self.ap);
            b = self.ap_r[i].process(b, self.ap);
        }
        a = self.dif_l.process(self.tone_l.lp(a));
        b = self.dif_r.process(self.tone_r.lp(b));
        self.d_l.write(flush(safe_clip(a)));
        self.d_r.write(flush(safe_clip(b)));
        let yl = self.d_l.read(self.len_l - 1.0);
        let yr = self.d_r.read(self.len_r - 1.0);
        self.fb_l = yl * self.g_l;
        self.fb_r = yr * self.g_r;
        let mid = (yl + yr) * 0.5;
        self.l = (mid + (yl - mid) * self.width) * 0.6;
        self.r = (mid + (yr - mid) * self.width) * 0.6;
    }

    pub fn reset(&mut self) {
        for a in self.ap_l.iter_mut().chain(self.ap_r.iter_mut()) {
            a.reset();
        }
        self.d_l.reset();
        self.d_r.reset();
        self.pre_l.reset();
        self.pre_r.reset();
        self.cut_l.reset();
        self.cut_r.reset();
        self.tone_l.reset();
        self.tone_r.reset();
        self.dif_l.reset();
        self.dif_r.reset();
        self.fb_l = 0.0;
        self.fb_r = 0.0;
    }
}
