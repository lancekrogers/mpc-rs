//! Effect building blocks. State is allocated at construction; processing never allocates.

use std::f64::consts::PI;

/// Unity below |1|, then a soft knee that never exceeds |2| (+6 dBFS).
pub fn safe_clip(x: f64) -> f64 {
    if (-1.0..=1.0).contains(&x) {
        return x;
    }
    if x.is_nan() {
        return 0.0;
    }
    let s = if x < 0.0 { -1.0 } else { 1.0 };
    let over = x * s - 1.0;
    s * (1.0 + over / (1.0 + over))
}

/// Rational tanh approximation (exact sign, |y| < 1).
pub fn tanhish(x: f64) -> f64 {
    if x > 4.97 {
        return 1.0;
    }
    if x < -4.97 {
        return -1.0;
    }
    let x2 = x * x;
    (x * (135135.0 + x2 * (17325.0 + x2 * (378.0 + x2))))
        / (135135.0 + x2 * (62370.0 + x2 * (3150.0 + x2 * 28.0)))
}

pub fn flush(x: f64) -> f64 {
    if x > 1e-18 || x < -1e-18 { x } else { 0.0 }
}

pub fn db_gain(db: f64) -> f64 {
    if db == f64::NEG_INFINITY {
        0.0
    } else {
        10f64.powf(db / 20.0)
    }
}

pub fn clamp(v: f64, lo: f64, hi: f64) -> f64 {
    if v < lo {
        lo
    } else if v > hi {
        hi
    } else {
        v
    }
}

/// One-pole coefficient for a time constant in seconds.
pub fn coef(seconds: f64, sr: f64) -> f64 {
    if seconds <= 0.0 {
        1.0
    } else {
        1.0 - (-1.0 / (seconds * sr)).exp()
    }
}

/// JavaScript's `Math.max` of two numbers (NaN wins).
pub fn jmax(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a > b {
        a
    } else {
        b
    }
}

/// Deterministic xorshift noise in [-1, 1).
#[derive(Debug, Clone)]
pub struct Rng {
    s: u32,
}

impl Rng {
    pub fn new(seed: u32) -> Self {
        Self {
            s: if seed == 0 { 1 } else { seed },
        }
    }

    pub fn noise(&mut self) -> f64 {
        let mut s = self.s;
        s ^= s << 13;
        s ^= s >> 17;
        s ^= s << 5;
        self.s = s;
        s as f64 / 2147483648.0 - 1.0
    }
}

pub fn frames_per_beat(bpm: f64, sr: f64) -> f64 {
    let b = if bpm == 0.0 || bpm.is_nan() {
        120.0
    } else {
        bpm
    };
    (60.0 * sr) / clamp(b, 1.0, 1000.0)
}

/// Beats in a musical division: "1/4" = 1, "1/8t" = 1/3, "1/8d" or "1/8." = 0.75,
/// "2/4T" = 4/3, "1 bar" / "Bar" = 4, "2 bars" = 8, "1" = 4 (a whole note).
pub fn division_beats(name: &str) -> f64 {
    let s = name.trim();
    let strip = |suffix: &str| {
        let n = s.len().checked_sub(suffix.len())?;
        (s.is_char_boundary(n) && s[n..].eq_ignore_ascii_case(suffix)).then(|| &s[..n])
    };
    if let Some(head) = strip("bars").or_else(|| strip("bar")) {
        let n = head.trim_end();
        if n.is_empty() {
            return 4.0;
        }
        if n.bytes().all(|b| b.is_ascii_digit()) {
            return 4.0 * n.parse::<f64>().unwrap_or(1.0);
        }
    }
    let mark = s.as_bytes().last().map_or(0, u8::to_ascii_lowercase);
    let body = match mark {
        b't' | b'd' | b'.' => s[..s.len() - 1].trim_end(),
        _ => s,
    };
    let (num, den) = match body.split_once('/') {
        Some((a, b)) => (a, Some(b)),
        None => (body, None),
    };
    let digits = |x: &str| !x.is_empty() && x.bytes().all(|b| b.is_ascii_digit());
    if !digits(num) || den.is_some_and(|d| !digits(d)) {
        return 1.0;
    }
    let n: f64 = num.parse().unwrap_or(1.0);
    let d: f64 = den.map_or(1.0, |d| d.parse().unwrap_or(1.0));
    let mut beats = (4.0 * n) / d;
    if mark == b't' {
        beats *= 2.0 / 3.0;
    } else if mark == b'd' || mark == b'.' {
        beats *= 1.5;
    }
    beats
}

/// Sine LFO; `phase` is in cycles.
#[derive(Debug, Clone, Copy, Default)]
pub struct Lfo {
    pub phase: f64,
}

impl Lfo {
    /// Returns sin at the current phase, then advances by `hz` for one sample.
    pub fn sine(&mut self, hz: f64, sr: f64) -> f64 {
        let v = (2.0 * PI * self.phase).sin();
        self.phase += hz / sr;
        if self.phase >= 1.0 {
            self.phase -= self.phase.floor();
        }
        v
    }

    /// Locks the phase to the transport when it plays, so tempo-synced LFOs land on the beat.
    pub fn sync(&mut self, playing: bool, tick: f64, beats: f64) {
        if playing && beats > 0.0 {
            let cycles = tick / 960.0 / beats;
            self.phase = cycles - cycles.floor();
        }
    }

    pub fn reset(&mut self) {
        self.phase = 0.0;
    }
}

/// Mono delay line with a power-of-two ring and a cubic fractional read.
#[derive(Debug, Clone)]
pub struct DelayLine {
    buf: Box<[f32]>,
    mask: usize,
    w: usize,
}

impl DelayLine {
    pub fn new(max_frames: usize) -> Self {
        let mut n = 4;
        while n < max_frames + 4 {
            n <<= 1;
        }
        Self {
            buf: vec![0.0; n].into_boxed_slice(),
            mask: n - 1,
            w: 0,
        }
    }

    pub fn max(&self) -> f64 {
        (self.mask - 3) as f64
    }

    pub fn write(&mut self, x: f64) {
        self.buf[self.w] = x as f32;
        self.w = (self.w + 1) & self.mask;
    }

    /// Sample written `d` frames before the most recent one (d = 0 is the latest).
    pub fn read(&self, d: f64) -> f64 {
        let top = (self.mask - 3) as f64;
        let d = if d.is_nan() || d <= 0.0 {
            0.0
        } else if d > top {
            top
        } else {
            d
        };
        let i = d.floor();
        let f = d - i;
        let i = i as isize;
        let m = self.mask as isize;
        let b = &self.buf;
        let base = self.w as isize - 1 - i;
        let at = |k: isize| b[(k & m) as usize] as f64;
        let x0 = at(base);
        if f == 0.0 {
            return x0;
        }
        let xm1 = if i == 0 { x0 } else { at(base + 1) };
        let x1 = at(base - 1);
        let x2 = at(base - 2);
        let c1 = 0.5 * (x1 - xm1);
        let c2 = xm1 - 2.5 * x0 + 2.0 * x1 - 0.5 * x2;
        let c3 = 0.5 * (x2 - xm1) + 1.5 * (x0 - x1);
        ((c3 * f + c2) * f + c1) * f + x0
    }

    pub fn reset(&mut self) {
        self.buf.fill(0.0);
        self.w = 0;
    }
}

/// Schroeder allpass diffuser around a delay line.
#[derive(Debug, Clone)]
pub struct Diffuser {
    d: DelayLine,
    pub len: f64,
    pub g: f64,
}

impl Diffuser {
    pub fn new(len: f64) -> Self {
        Self {
            d: DelayLine::new(len as usize + 2),
            len,
            g: 0.6,
        }
    }

    pub fn process(&mut self, x: f64) -> f64 {
        let v = self.d.read(self.len - 1.0);
        let u = x + self.g * v;
        self.d.write(flush(u));
        v - self.g * u
    }

    pub fn reset(&mut self) {
        self.d.reset();
    }
}

/// First-order allpass (phaser stage).
#[derive(Debug, Clone, Copy, Default)]
pub struct Allpass1 {
    x1: f64,
    y1: f64,
}

impl Allpass1 {
    pub fn process(&mut self, x: f64, a: f64) -> f64 {
        let y = a * x + self.x1 - a * self.y1;
        self.x1 = x;
        self.y1 = flush(y);
        y
    }

    pub fn reset(&mut self) {
        *self = Self::default();
    }
}

/// Coefficient of a first-order allpass with its 90° point at `hz`.
pub fn allpass_coef(hz: f64, sr: f64) -> f64 {
    let t = ((PI * clamp(hz, 5.0, sr * 0.45)) / sr).tan();
    (t - 1.0) / (t + 1.0)
}

#[derive(Debug, Clone, Copy)]
pub struct OnePole {
    z: f64,
    pub a: f64,
}

impl Default for OnePole {
    fn default() -> Self {
        Self { z: 0.0, a: 1.0 }
    }
}

impl OnePole {
    pub fn set_hz(&mut self, hz: f64, sr: f64) {
        self.a = 1.0 - ((-2.0 * PI * clamp(hz, 1.0, sr * 0.49)) / sr).exp();
    }

    pub fn lp(&mut self, x: f64) -> f64 {
        self.z = flush(self.z + self.a * (x - self.z));
        self.z
    }

    pub fn hp(&mut self, x: f64) -> f64 {
        x - self.lp(x)
    }

    pub fn reset(&mut self) {
        self.z = 0.0;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BiquadKind {
    Lp,
    Hp,
    Bp,
    Peak,
    LowShelf,
    HighShelf,
}

/// RBJ biquad, stereo state, transposed direct form II.
#[derive(Debug, Clone, Copy)]
pub struct Biquad {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    s: [[f64; 2]; 2],
}

impl Default for Biquad {
    fn default() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
            s: [[0.0; 2]; 2],
        }
    }
}

impl Biquad {
    pub fn set(&mut self, kind: BiquadKind, hz: f64, q: f64, db: f64, sr: f64) {
        let w = (2.0 * PI * clamp(hz, 5.0, sr * 0.47)) / sr;
        let cw = w.cos();
        let alpha = w.sin() / (2.0 * 0.05f64.max(q));
        let a = 10f64.powf(db / 40.0);
        let (b0, b1, b2, a0, a1, a2);
        match kind {
            BiquadKind::Lp => {
                b1 = 1.0 - cw;
                b0 = b1 / 2.0;
                b2 = b0;
                a0 = 1.0 + alpha;
                a1 = -2.0 * cw;
                a2 = 1.0 - alpha;
            }
            BiquadKind::Hp => {
                b1 = -(1.0 + cw);
                b0 = (1.0 + cw) / 2.0;
                b2 = b0;
                a0 = 1.0 + alpha;
                a1 = -2.0 * cw;
                a2 = 1.0 - alpha;
            }
            BiquadKind::Bp => {
                b0 = alpha;
                b1 = 0.0;
                b2 = -alpha;
                a0 = 1.0 + alpha;
                a1 = -2.0 * cw;
                a2 = 1.0 - alpha;
            }
            BiquadKind::Peak => {
                b0 = 1.0 + alpha * a;
                b1 = -2.0 * cw;
                b2 = 1.0 - alpha * a;
                a0 = 1.0 + alpha / a;
                a1 = -2.0 * cw;
                a2 = 1.0 - alpha / a;
            }
            BiquadKind::LowShelf | BiquadKind::HighShelf => {
                let sq = 2.0 * a.sqrt() * alpha;
                let sign = if kind == BiquadKind::LowShelf {
                    1.0
                } else {
                    -1.0
                };
                b0 = a * (a + 1.0 - sign * (a - 1.0) * cw + sq);
                b1 = sign * 2.0 * a * (a - 1.0 - sign * (a + 1.0) * cw);
                b2 = a * (a + 1.0 - sign * (a - 1.0) * cw - sq);
                a0 = a + 1.0 + sign * (a - 1.0) * cw + sq;
                a1 = -sign * 2.0 * (a - 1.0 + sign * (a + 1.0) * cw);
                a2 = a + 1.0 + sign * (a - 1.0) * cw - sq;
            }
        }
        self.b0 = b0 / a0;
        self.b1 = b1 / a0;
        self.b2 = b2 / a0;
        self.a1 = a1 / a0;
        self.a2 = a2 / a0;
    }

    fn tick(&mut self, ch: usize, x: f64) -> f64 {
        let [s1, s2] = self.s[ch];
        let y = self.b0 * x + s1;
        self.s[ch] = [
            flush(self.b1 * x - self.a1 * y + s2),
            flush(self.b2 * x - self.a2 * y),
        ];
        y
    }

    pub fn left(&mut self, x: f64) -> f64 {
        self.tick(0, x)
    }

    pub fn right(&mut self, x: f64) -> f64 {
        self.tick(1, x)
    }

    pub fn reset(&mut self) {
        self.s = [[0.0; 2]; 2];
    }
}

/// Topology-preserving state-variable filter (Simper), stereo. Mode 0 low, 1 band (unity peak), 2 high.
#[derive(Debug, Clone, Copy)]
pub struct Svf {
    a1: f64,
    a2: f64,
    a3: f64,
    k: f64,
    s: [[f64; 2]; 2],
    pub mode: u8,
}

impl Default for Svf {
    fn default() -> Self {
        Self {
            a1: 0.0,
            a2: 0.0,
            a3: 0.0,
            k: 1.0,
            s: [[0.0; 2]; 2],
            mode: 0,
        }
    }
}

impl Svf {
    pub fn set(&mut self, hz: f64, q: f64, sr: f64) {
        let fc = hz.min(sr * 0.45);
        let g = ((PI * fc) / sr).tan();
        self.k = 1.0 / q;
        self.a1 = 1.0 / (1.0 + g * (g + self.k));
        self.a2 = g * self.a1;
        self.a3 = g * self.a2;
    }

    pub fn reset(&mut self) {
        self.s = [[0.0; 2]; 2];
    }

    fn tick(&mut self, ch: usize, v0: f64) -> f64 {
        let [s1, s2] = self.s[ch];
        let v3 = v0 - s2;
        let v1 = self.a1 * s1 + self.a2 * v3;
        let v2 = s2 + self.a2 * s1 + self.a3 * v3;
        self.s[ch] = [2.0 * v1 - s1, 2.0 * v2 - s2];
        match self.mode {
            0 => v2,
            1 => self.k * v1,
            _ => v0 - self.k * v1 - v2,
        }
    }

    pub fn left(&mut self, x: f64) -> f64 {
        self.tick(0, x)
    }

    pub fn right(&mut self, x: f64) -> f64 {
        self.tick(1, x)
    }
}

/// Peak envelope follower with separate attack and release.
#[derive(Debug, Clone, Copy)]
pub struct Follower {
    pub env: f64,
    att: f64,
    rel: f64,
}

impl Default for Follower {
    fn default() -> Self {
        Self {
            env: 0.0,
            att: 1.0,
            rel: 1.0,
        }
    }
}

impl Follower {
    pub fn set(&mut self, attack_sec: f64, release_sec: f64, sr: f64) {
        self.att = coef(attack_sec, sr);
        self.rel = coef(release_sec, sr);
    }

    pub fn process(&mut self, x: f64) -> f64 {
        let a = if x < 0.0 { -x } else { x };
        let k = if a > self.env { self.att } else { self.rel };
        self.env = flush(self.env + k * (a - self.env));
        self.env
    }

    pub fn reset(&mut self) {
        self.env = 0.0;
    }
}

/// Stereo ring of recent audio addressed by absolute frame number, for effects that replay
/// what they heard.
#[derive(Debug, Clone)]
pub struct Capture {
    l: Box<[f32]>,
    r: Box<[f32]>,
    mask: i64,
    /// Absolute frame number of the next write.
    pub pos: i64,
    pub out_l: f64,
    pub out_r: f64,
}

impl Capture {
    pub fn new(size: usize) -> Self {
        Self {
            l: vec![0.0; size].into_boxed_slice(),
            r: vec![0.0; size].into_boxed_slice(),
            mask: size as i64 - 1,
            pos: 0,
            out_l: 0.0,
            out_r: 0.0,
        }
    }

    pub fn write(&mut self, l: f64, r: f64) {
        let i = (self.pos & self.mask) as usize;
        self.l[i] = l as f32;
        self.r[i] = r as f32;
        self.pos += 1;
    }

    /// Clamps an absolute position into what the ring still holds.
    pub fn clamp_pos(&self, p: f64) -> f64 {
        let newest = (self.pos - 1) as f64;
        let oldest = 0f64.max((self.pos - (self.mask + 1) + 4) as f64);
        if p > newest {
            newest
        } else if p < oldest {
            oldest
        } else {
            p
        }
    }

    /// Linear read at an absolute (fractional) frame into `out_l`/`out_r`.
    pub fn read(&mut self, p: f64) {
        if self.pos == 0 {
            self.out_l = 0.0;
            self.out_r = 0.0;
            return;
        }
        let p = self.clamp_pos(p);
        let i = p.floor();
        let f = p - i;
        let i = i as i64;
        let m = self.mask;
        let a = (i & m) as usize;
        if f == 0.0 {
            self.out_l = self.l[a] as f64;
            self.out_r = self.r[a] as f64;
            return;
        }
        let b = ((i + 1) & m) as usize;
        let (la, lb, ra, rb) = (
            self.l[a] as f64,
            self.l[b] as f64,
            self.r[a] as f64,
            self.r[b] as f64,
        );
        self.out_l = la + f * (lb - la);
        self.out_r = ra + f * (rb - ra);
    }

    /// Reads are clamped to frames written since, so old contents never need clearing.
    pub fn reset(&mut self) {
        self.pos = 0;
    }
}

const XF: f64 = 96.0;

/// Reads a Capture at a position chosen per sample and crossfades whenever the position jumps.
#[derive(Debug, Clone, Copy)]
pub struct JumpReader {
    prev: f64,
    step: f64,
    old_pos: f64,
    old_step: f64,
    fade: f64,
    pub l: f64,
    pub r: f64,
}

impl Default for JumpReader {
    fn default() -> Self {
        Self {
            prev: f64::NAN,
            step: 1.0,
            old_pos: 0.0,
            old_step: 1.0,
            fade: 0.0,
            l: 0.0,
            r: 0.0,
        }
    }
}

impl JumpReader {
    pub fn read(&mut self, cap: &mut Capture, p: f64) {
        if !self.prev.is_nan() {
            let expected = self.prev + self.step;
            if (p - expected).abs() > 2.0 {
                self.old_pos = expected;
                self.old_step = self.step;
                self.fade = XF;
            } else {
                self.step = p - self.prev;
            }
        }
        self.prev = p;
        cap.read(p);
        if self.fade > 0.0 {
            let g = self.fade / XF;
            let nl = cap.out_l;
            let nr = cap.out_r;
            cap.read(self.old_pos);
            self.l = nl + g * (cap.out_l - nl);
            self.r = nr + g * (cap.out_r - nr);
            self.old_pos += self.old_step;
            self.fade -= 1.0;
            return;
        }
        self.l = cap.out_l;
        self.r = cap.out_r;
    }

    pub fn reset(&mut self) {
        self.prev = f64::NAN;
        self.step = 1.0;
        self.fade = 0.0;
    }
}

/// Per-sample linear ramp between block-rate targets.
#[derive(Debug, Clone, Copy, Default)]
pub struct Ramp {
    pub value: f64,
    from: f64,
    delta: f64,
}

impl Ramp {
    /// Prepares a ramp from the current value to `target` over `n` samples, at most `max_step` per sample.
    pub fn begin(&mut self, target: f64, n: usize, max_step: f64) {
        self.from = self.value;
        let mut d = target - self.value;
        let lim = max_step * n as f64;
        if d > lim {
            d = lim;
        } else if d < -lim {
            d = -lim;
        }
        self.value += d;
        self.delta = if n > 0 { d / n as f64 } else { 0.0 };
    }

    pub fn at(&self, i: usize) -> f64 {
        self.from + self.delta * (i + 1) as f64
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn divisions() {
        let cases = [
            ("1/4", 1.0),
            ("1/8t", 1.0 / 3.0),
            ("1/8d", 0.75),
            ("1/8.", 0.75),
            ("1/2.", 3.0),
            ("2/4T", 4.0 / 3.0),
            ("1 bar", 4.0),
            ("Bar", 4.0),
            ("2 bars", 8.0),
            ("1", 4.0),
            ("1/16", 0.25),
            ("x", 1.0),
        ];
        for (name, want) in cases {
            assert_eq!(division_beats(name), want, "{name}");
        }
    }

    #[test]
    fn rng_matches_the_js_sequence() {
        let mut r = Rng::new(0x9e3779b9);
        let first = r.noise();
        let mut s: u32 = 0x9e3779b9;
        s ^= s << 13;
        s ^= s >> 17;
        s ^= s << 5;
        assert_eq!(first, s as f64 / 2147483648.0 - 1.0);
        assert!((-1.0..1.0).contains(&first));
    }

    #[test]
    fn delay_line_reads_back_what_it_wrote() {
        let mut d = DelayLine::new(16);
        for i in 0..10 {
            d.write(i as f64);
        }
        assert_eq!(d.read(0.0), 9.0);
        assert_eq!(d.read(3.0), 6.0);
        assert!((d.read(2.5) - 6.5).abs() < 1e-12);
    }
}
