//! Band-limited rate conversion for imported files: a Kaiser-windowed sinc read from an
//! oversampled table with linear interpolation. Low-passes at 94 % of the lower rate's
//! Nyquist, so content above the target's Nyquist is removed rather than folded back.
//! Allocates; not for the audio callback.

const ZERO_CROSSINGS: usize = 48;
const TABLE_STEPS: usize = 512;
const BETA: f64 = 9.0;
const CUTOFF: f64 = 0.94;
/// Consumed input kept before it is dropped from the front of the buffer.
const TRIM_AT: usize = 1 << 16;

#[derive(Debug, Clone)]
pub struct SincResampler {
    step: f64,
    fc: f64,
    half: f64,
    table: Vec<f32>,
    buf: [Vec<f32>; 2],
    base: u64,
    received: u64,
    emitted: u64,
}

fn bessel_i0(x: f64) -> f64 {
    let (mut sum, mut term) = (1.0, 1.0);
    let q = x * x / 4.0;
    for k in 1..200 {
        term *= q / (k * k) as f64;
        sum += term;
        if term < sum * 1e-17 {
            break;
        }
    }
    sum
}

fn kernel_table() -> Vec<f32> {
    let n = ZERO_CROSSINGS * TABLE_STEPS;
    let norm = bessel_i0(BETA);
    (0..=n + 1)
        .map(|i| {
            let u = i as f64 / TABLE_STEPS as f64;
            if u >= ZERO_CROSSINGS as f64 {
                return 0.0;
            }
            let x = u / ZERO_CROSSINGS as f64;
            let w = bessel_i0(BETA * (1.0 - x * x).sqrt()) / norm;
            let s = if u == 0.0 {
                1.0
            } else {
                let a = std::f64::consts::PI * u;
                a.sin() / a
            };
            (s * w) as f32
        })
        .collect()
}

impl SincResampler {
    pub fn new(from: u32, to: u32) -> Self {
        let (from, to) = (from.max(1), to.max(1));
        let fc = CUTOFF * (to as f64 / from as f64).min(1.0);
        Self {
            step: from as f64 / to as f64,
            fc,
            half: ZERO_CROSSINGS as f64 / fc,
            table: kernel_table(),
            buf: [Vec::new(), Vec::new()],
            base: 0,
            received: 0,
            emitted: 0,
        }
    }

    /// Input frames each side of an output frame that it depends on.
    pub fn reach(&self) -> f64 {
        self.half
    }

    pub fn push(&mut self, l: f32, r: f32, mut emit: impl FnMut(f32, f32)) {
        self.buf[0].push(l);
        self.buf[1].push(r);
        self.received += 1;
        loop {
            let pos = self.emitted as f64 * self.step;
            if (pos + self.half).floor() as u64 >= self.received {
                break;
            }
            let (a, b) = self.at(pos);
            emit(a, b);
            self.emitted += 1;
        }
        self.trim();
    }

    /// Emits the rest: one output frame per input position up to the last input frame
    /// (as `resample::converted_len` counts), with silence past the end.
    pub fn finish(&mut self, mut emit: impl FnMut(f32, f32)) {
        if self.received == 0 {
            return;
        }
        let last = (self.received - 1) as f64;
        loop {
            let pos = self.emitted as f64 * self.step;
            if pos.floor() > last {
                break;
            }
            let (a, b) = self.at(pos);
            emit(a, b);
            self.emitted += 1;
        }
    }

    fn at(&self, pos: f64) -> (f32, f32) {
        let lo = (pos - self.half).ceil().max(self.base as f64) as u64;
        let hi = ((pos + self.half).floor() as u64).min(self.received.saturating_sub(1));
        let scale = self.fc * TABLE_STEPS as f64;
        let (mut a, mut b) = (0.0f64, 0.0f64);
        let mut k = lo;
        while k <= hi {
            let u = (pos - k as f64).abs() * scale;
            let i = u as usize;
            if i + 1 < self.table.len() {
                let f = (u - i as f64) as f32;
                let h = self.table[i] + (self.table[i + 1] - self.table[i]) * f;
                let j = (k - self.base) as usize;
                a += (self.buf[0][j] * h) as f64;
                b += (self.buf[1][j] * h) as f64;
            }
            k += 1;
        }
        ((a * self.fc) as f32, (b * self.fc) as f32)
    }

    fn trim(&mut self) {
        let need = (self.emitted as f64 * self.step - self.half)
            .floor()
            .max(0.0) as u64;
        let drop = need.saturating_sub(self.base) as usize;
        if drop >= TRIM_AT {
            for ch in &mut self.buf {
                ch.drain(..drop);
            }
            self.base += drop as u64;
        }
    }
}

/// Whole-buffer conversion with [`SincResampler`].
pub fn convert_sinc(l: &[f32], r: &[f32], from: u32, to: u32) -> (Vec<f32>, Vec<f32>) {
    let n = l.len().min(r.len());
    if from == to {
        return (l[..n].to_vec(), r[..n].to_vec());
    }
    let cap = crate::resample::converted_len(n, from, to);
    let (mut ol, mut or) = (Vec::with_capacity(cap), Vec::with_capacity(cap));
    let mut rs = SincResampler::new(from, to);
    let mut put = |a, b| {
        ol.push(a);
        or.push(b);
    };
    for i in 0..n {
        rs.push(l[i], r[i], &mut put);
    }
    rs.finish(&mut put);
    (ol, or)
}
