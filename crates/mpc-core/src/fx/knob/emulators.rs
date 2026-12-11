//! Knob FX emulators: combinations of rate/bit reduction, filtering, saturation, wow/flutter
//! and noise.

use crate::fx::blocks::{Biquad, BiquadKind, DelayLine, Lfo, OnePole, Rng, clamp, flush, tanhish};
use crate::fx::{Ctx, Unit};
use crate::params::js_round;

/// (sample rate, bits, output low-pass Hz, low-pass Q, drive) per machine.
const MACHINES: [(f64, f64, f64, f64, f64); 4] = [
    (44100.0, 16.0, 16000.0, 0.707, 1.1),
    (40000.0, 12.0, 14000.0, 0.707, 1.3),
    (26040.0, 12.0, 20000.0, 0.707, 1.0),
    (26040.0, 12.0, 9500.0, 3.5, 1.2),
];

pub struct Vintage {
    sr: f64,
    rate: f64,
    q: f64,
    drive: f64,
    has_lp: bool,
    lp: Biquad,
    phase: f64,
    hl: f64,
    hr: f64,
}

impl Vintage {
    pub fn new(sr: f64) -> Self {
        Self {
            sr,
            rate: 1.0,
            q: 32768.0,
            drive: 1.0,
            has_lp: true,
            lp: Biquad::default(),
            phase: 1.0,
            hl: 0.0,
            hr: 0.0,
        }
    }
}

impl Unit for Vintage {
    fn set(&mut self, v: &[f64]) {
        let (sr, bits, lp_hz, q, drive) = MACHINES[clamp(js_round(v[0]), 0.0, 3.0) as usize];
        self.rate = sr / self.sr;
        self.q = 2f64.powf(bits - 1.0);
        self.drive = drive;
        self.has_lp = lp_hz < 19000.0;
        self.lp.set(BiquadKind::Lp, lp_hz, q, 0.0, self.sr);
    }
    fn run(&mut self, l: &mut [f32], r: &mut [f32], from: usize, to: usize, _ctx: &Ctx) {
        for i in from..to {
            self.phase += self.rate;
            if self.phase >= 1.0 {
                self.phase -= 1.0;
                self.hl = js_round(tanhish(l[i] as f64 * self.drive) * self.q) / self.q;
                self.hr = js_round(tanhish(r[i] as f64 * self.drive) * self.q) / self.q;
            }
            l[i] = (if self.has_lp {
                self.lp.left(self.hl)
            } else {
                self.hl
            }) as f32;
            r[i] = (if self.has_lp {
                self.lp.right(self.hr)
            } else {
                self.hr
            }) as f32;
        }
    }
    fn reset(&mut self) {
        self.lp.reset();
        self.phase = 1.0;
        self.hl = 0.0;
        self.hr = 0.0;
    }
}

pub struct Vinyl {
    sr: f64,
    dl: DelayLine,
    dr: DelayLine,
    wow: Lfo,
    hp: Biquad,
    lp: Biquad,
    rng: Rng,
    hiss_lp: OnePole,
    crackle: f64,
    rate: f64,
    wow_depth: f64,
    level: f64,
}

impl Vinyl {
    pub fn new(sr: f64) -> Self {
        let mut hp = Biquad::default();
        hp.set(BiquadKind::Hp, 30.0, 0.707, 0.0, sr);
        let mut hiss_lp = OnePole::default();
        hiss_lp.set_hz(5000.0, sr);
        Self {
            sr,
            dl: DelayLine::new(1024),
            dr: DelayLine::new(1024),
            wow: Lfo::default(),
            hp,
            lp: Biquad::default(),
            rng: Rng::new(4242),
            hiss_lp,
            crackle: 0.0,
            rate: 0.0,
            wow_depth: 0.0,
            level: 0.0,
        }
    }
}

impl Unit for Vinyl {
    fn set(&mut self, v: &[f64]) {
        self.lp.set(
            BiquadKind::Lp,
            3000.0 * 6f64.powf(v[0] / 100.0),
            0.707,
            0.0,
            self.sr,
        );
        self.rate = (v[1] / 100.0) * 40.0;
        self.level = v[1] / 100.0;
        self.wow_depth = (v[2] / 100.0) * 0.0015 * self.sr;
    }
    fn run(&mut self, l: &mut [f32], r: &mut [f32], from: usize, to: usize, _ctx: &Ctx) {
        let p = self.rate / self.sr;
        for i in from..to {
            let d = 2.0 + self.wow_depth * (1.0 + self.wow.sine(0.55, self.sr));
            self.dl.write(l[i] as f64);
            self.dr.write(r[i] as f64);
            let mut yl = self.dl.read(d);
            let mut yr = self.dr.read(d);
            if self.crackle != 0.0 {
                self.crackle = flush(self.crackle * -0.55);
            } else if (self.rng.noise() + 1.0) * 0.5 < p {
                self.crackle = 0.25 * self.level * self.rng.noise();
            }
            let hiss = self.hiss_lp.lp(self.rng.noise()) * 0.004 * self.level;
            yl += self.crackle + hiss;
            yr += self.crackle * 0.8 + hiss;
            l[i] = self.lp.left(self.hp.left(yl)) as f32;
            r[i] = self.lp.right(self.hp.right(yr)) as f32;
        }
    }
    fn reset(&mut self) {
        self.dl.reset();
        self.dr.reset();
        self.hp.reset();
        self.lp.reset();
        self.hiss_lp.reset();
        self.crackle = 0.0;
    }
}

/// Cassette: wow, slow random pitch drift, hiss, head-bump EQ and soft saturation.
pub struct Tape {
    sr: f64,
    dl: DelayLine,
    dr: DelayLine,
    wow: Lfo,
    flutter: Lfo,
    rng: Rng,
    drift: f64,
    drift_target: f64,
    drift_count: f64,
    hiss_lp: OnePole,
    bump: Biquad,
    lp: Biquad,
    wow_depth: f64,
    hiss: f64,
    drift_depth: f64,
}

impl Tape {
    pub fn new(sr: f64) -> Self {
        let mut hiss_lp = OnePole::default();
        hiss_lp.set_hz(7000.0, sr);
        let mut bump = Biquad::default();
        bump.set(BiquadKind::Peak, 90.0, 1.0, 2.5, sr);
        let mut lp = Biquad::default();
        lp.set(BiquadKind::Lp, 12000.0, 0.707, 0.0, sr);
        Self {
            sr,
            dl: DelayLine::new(2048),
            dr: DelayLine::new(2048),
            wow: Lfo::default(),
            flutter: Lfo::default(),
            rng: Rng::new(99),
            drift: 0.0,
            drift_target: 0.0,
            drift_count: 0.0,
            hiss_lp,
            bump,
            lp,
            wow_depth: 0.0,
            hiss: 0.0,
            drift_depth: 0.0,
        }
    }
}

impl Unit for Tape {
    fn set(&mut self, v: &[f64]) {
        self.wow_depth = (v[0] / 100.0) * 0.002 * self.sr;
        self.hiss = 10f64.powf((-75.0 + (v[1] / 100.0) * 35.0) / 20.0);
        self.drift_depth = (v[2] / 100.0) * 0.003 * self.sr;
    }
    fn run(&mut self, l: &mut [f32], r: &mut [f32], from: usize, to: usize, _ctx: &Ctx) {
        let sr = self.sr;
        for i in from..to {
            self.drift_count -= 1.0;
            if self.drift_count <= 0.0 {
                self.drift_count = js_round(sr * 0.25);
                self.drift_target = 0.5 + 0.5 * self.rng.noise();
            }
            self.drift += 0.00002 * (self.drift_target - self.drift);
            let w = self.wow.sine(0.7, sr);
            let f = self.flutter.sine(8.0, sr);
            let d = 2.0
                + self.wow_depth * (1.0 + w)
                + self.wow_depth * 0.1 * (1.0 + f)
                + self.drift_depth * self.drift;
            self.dl.write(l[i] as f64);
            self.dr.write(r[i] as f64);
            let h = self.hiss_lp.lp(self.rng.noise()) * self.hiss;
            let yl = tanhish(self.dl.read(d) * 1.15) / 1.15 + h;
            let yr = tanhish(self.dr.read(d) * 1.15) / 1.15 + h;
            l[i] = self.lp.left(self.bump.left(yl)) as f32;
            r[i] = self.lp.right(self.bump.right(yr)) as f32;
        }
    }
    fn reset(&mut self) {
        self.dl.reset();
        self.dr.reset();
        self.hiss_lp.reset();
        self.bump.reset();
        self.lp.reset();
        self.drift = 0.0;
        self.drift_count = 0.0;
    }
}
