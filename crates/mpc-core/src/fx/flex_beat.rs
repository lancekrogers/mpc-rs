//! Flex Beat: time effects on the whole mix. Each effect is a pair of curves over its length in
//! beats: where to read the captured mix (in beats from the trigger, never ahead of now) and how
//! loud. The playback rate is the slope of the read curve, so scratches and tape stops bend pitch.

use std::f64::consts::PI;

use super::Ctx;
use super::blocks::{Capture, JumpReader, frames_per_beat};
use super::params::{EffectSpec, choice, pct};

fn frac(x: f64) -> f64 {
    x - x.floor()
}

const SHUFFLE: [f64; 4] = [0.0, 0.0, 2.0, 1.0];
const BUILD: [f64; 4] = [1.0, 0.5, 0.25, 0.125];
const GATE16: [u8; 16] = [1, 0, 1, 1, 0, 1, 1, 0, 1, 0, 1, 1, 0, 1, 0, 1];

/// `Math.floor(x) & 3` and friends, for the small non-negative beat counts used here.
fn wrap(x: f64, mask: i64) -> usize {
    ((x as i64) & mask) as usize
}

/// Half a beat forward and back again: the hand on the record.
fn baby(b: f64) -> f64 {
    b.floor() - 0.5 + 0.25 * (1.0 - (2.0 * PI * frac(b)).cos())
}

/// Fast push forward, slow pull back.
fn chirp(b: f64) -> f64 {
    let u = frac(b);
    b.floor() - 0.5
        + if u < 0.35 {
            0.5 * (((u / 0.35) * PI) / 2.0).sin()
        } else {
            0.5 * ((((u - 0.35) / 0.65) * PI) / 2.0).cos()
        }
}

fn fade_end(len: f64, tail: f64, b: f64) -> f64 {
    1f64.min(0f64.max((len - b) / tail))
}

/// Pads 2-16 (pad 1 is Empty).
pub const FLEX_EFFECTS: [&str; 15] = [
    "Chop 8ths",
    "Chop Shuffle",
    "Stutter 16th",
    "Stutter Build",
    "Baby Scratch",
    "Chirp Scratch",
    "Transform Scratch",
    "Tape Stop",
    "Spin Back",
    "Reverse Beats",
    "Reverse Bar",
    "Half Time",
    "Double Time",
    "Gate 16ths",
    "Gate Triplets",
];

const BEATS: [f64; 15] = [
    4.0, 4.0, 1.0, 4.0, 2.0, 2.0, 2.0, 2.0, 1.0, 4.0, 4.0, 4.0, 4.0, 4.0, 4.0,
];

fn read(fx: usize, b: f64) -> f64 {
    match fx {
        0 => b.floor() + (frac(b) % 0.5),
        1 => SHUFFLE[wrap(b.floor(), 3)] + frac(b),
        2 => b % 0.25,
        3 => b.floor() + (frac(b) % BUILD[wrap(b.floor(), 3)]),
        4 | 6 => baby(b),
        5 => chirp(b),
        7 => b - (b * b) / 4.0,
        8 => -3.0 * b,
        9 => b.floor() - frac(b),
        10 => -b,
        11 => 0.5 * ((b * 2.0).floor() / 2.0).floor() + (b - 0.5 * (b * 2.0).floor()),
        12 => -4.0 + ((2.0 * b) % 4.0),
        _ => b,
    }
}

fn gain(fx: usize, b: f64) -> f64 {
    let on = |c: bool| if c { 1.0 } else { 0.0 };
    match fx {
        5 => on(frac(b) < 0.35),
        6 => on((b * 8.0).floor() % 2.0 == 0.0),
        7 => fade_end(2.0, 0.15, b),
        8 => fade_end(1.0, 0.3, b),
        13 => on(GATE16[wrap((b * 4.0).floor(), 15)] != 0 && frac(b * 4.0) < 0.75),
        14 => on(frac(b * 3.0) < 0.55),
        _ => 1.0,
    }
}

/// "Empty" then the 15 effects.
pub fn flex_pads() -> [&'static str; 16] {
    std::array::from_fn(|i| if i == 0 { "Empty" } else { FLEX_EFFECTS[i - 1] })
}

/// K1 Mode, K3 Mix; B3 toggles Quantize.
pub fn flex_beat_spec() -> EffectSpec {
    EffectSpec {
        name: "Flex Beat",
        params: vec![
            Some(choice("Mode", &["One Shot", "Loop"], 0)),
            None,
            Some(pct("Mix", 1.0)),
        ],
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FlexMode {
    #[default]
    OneShot,
    Loop,
}

impl FlexMode {
    /// The project file's value: "oneshot" or "loop".
    pub fn as_str(self) -> &'static str {
        match self {
            FlexMode::OneShot => "oneshot",
            FlexMode::Loop => "loop",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "oneshot" => Some(FlexMode::OneShot),
            "loop" => Some(FlexMode::Loop),
            _ => None,
        }
    }
}

/// Quantize grid in ticks (a 16th at 960 PPQ).
const GRID: f64 = 240.0;

pub struct FlexBeat {
    sr: f64,
    pub mode: FlexMode,
    pub quantize: bool,
    mix: f64,
    /// 0 = Empty, 1..15 = FLEX_EFFECTS[pad - 1].
    pad: usize,
    cap: Capture,
    reader: JumpReader,
    pending: Option<usize>,
    /// Capture position of the effect's beat 0, or NaN before it starts.
    origin: f64,
    start_frame: f64,
    wet: f64,
    g: f64,
    base: i64,
    fpb: f64,
    gc: f64,
    idle: bool,
}

impl FlexBeat {
    /// Allocates about 8 MB of capture at 44.1 kHz; not for the audio callback.
    pub fn new(sr: f64) -> Self {
        Self {
            sr,
            mode: FlexMode::OneShot,
            quantize: true,
            mix: 1.0,
            pad: 0,
            cap: Capture::new(1 << 20),
            reader: JumpReader::default(),
            pending: None,
            origin: f64::NAN,
            start_frame: f64::NAN,
            wet: 0.0,
            g: 1.0,
            base: 0,
            fpb: 0.0,
            gc: 0.0,
            idle: true,
        }
    }

    /// The selected pad: 0 Empty, 1..15 an effect.
    pub fn pad(&self) -> usize {
        self.pad
    }

    pub fn mix(&self) -> f64 {
        self.mix
    }

    /// Selects a pad (0 Empty) from the next block on.
    pub fn trigger(&mut self, pad: usize) -> bool {
        if pad > FLEX_EFFECTS.len() {
            return false;
        }
        self.pending = Some(pad);
        true
    }

    pub fn set_mix(&mut self, v: f64) {
        self.mix = if v > 0.0 {
            if v < 1.0 { v } else { 1.0 }
        } else {
            0.0
        };
    }

    pub fn reset(&mut self) {
        self.cap.reset();
        self.reader.reset();
        self.pending = None;
        self.origin = f64::NAN;
        self.start_frame = f64::NAN;
        self.pad = 0;
        self.wet = 0.0;
    }

    fn select(&mut self, pad: usize, ctx: &Ctx) {
        self.pad = pad;
        self.pending = None;
        if pad == 0 {
            return;
        }
        let mut start = ctx.frame;
        if self.quantize && ctx.playing {
            let tpf = (ctx.bpm * 960.0) / (60.0 * self.sr);
            let since = ctx.tick % GRID;
            // Nearest division: a little late snaps back (beat 0 is in the past), otherwise wait.
            start = if since <= GRID / 2.0 {
                ctx.frame - since / tpf
            } else {
                ctx.frame + (GRID - since) / tpf
            };
        }
        self.start_frame = start;
        self.origin = self.cap.pos as f64 + (start - ctx.frame);
        self.g = gain(pad - 1, 0.0);
        self.reader.reset();
    }

    pub(super) fn begin(&mut self, ctx: &Ctx) {
        if let Some(p) = self.pending {
            self.select(p, ctx);
        }
        self.base = self.cap.pos;
        self.idle = (self.pad == 0 && self.wet == 0.0) || (self.mix == 0.0 && self.wet == 0.0);
        self.fpb = frames_per_beat(ctx.bpm, self.sr);
        self.gc = 1.0 - (-1.0 / (0.0015 * self.sr)).exp();
    }

    pub(super) fn run(&mut self, l: &mut [f32], r: &mut [f32], from: usize, to: usize, ctx: &Ctx) {
        let ramp = 1.0 / (0.005 * self.sr);
        for i in from..to {
            self.cap.write(l[i] as f64, r[i] as f64);
            if self.idle {
                continue;
            }
            let now = (self.base + i as i64) as f64;
            let mut target = 0.0;
            let mut yl = 0.0;
            let mut yr = 0.0;
            let fx = self.pad.checked_sub(1);
            if let Some(fx) = fx
                && now >= self.origin
                && ctx.frame + i as f64 >= self.start_frame
            {
                let mut b = (now - self.origin) / self.fpb;
                if b >= BEATS[fx] {
                    if self.mode == FlexMode::Loop {
                        self.origin += BEATS[fx] * self.fpb;
                        b -= BEATS[fx];
                    } else {
                        self.pad = 0;
                    }
                }
                if self.pad > 0 {
                    let pos = now.min(self.origin + read(fx, b) * self.fpb);
                    self.reader.read(&mut self.cap, pos);
                    self.g += self.gc * (gain(fx, b) - self.g);
                    yl = self.reader.l * self.g;
                    yr = self.reader.r * self.g;
                    target = self.mix;
                }
            }
            let (xl, xr) = (l[i] as f64, r[i] as f64);
            if target == 0.0 {
                yl = xl;
                yr = xr;
            }
            self.wet = if self.wet < target {
                target.min(self.wet + ramp)
            } else {
                target.max(self.wet - ramp)
            };
            l[i] = (xl + self.wet * (yl - xl)) as f32;
            r[i] = (xr + self.wet * (yr - xr)) as f32;
        }
    }

    pub(super) fn end(&mut self) {
        if !self.idle && self.pad == 0 && self.wet == 0.0 {
            self.reader.reset();
        }
    }
}
