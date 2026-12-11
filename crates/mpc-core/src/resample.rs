//! Streaming rate conversion: 4-point Hermite on a fixed four-frame history, the same
//! interpolator as playback and as term-mpc's input resampler. No anti-alias filter, so
//! content above the lower rate's Nyquist folds back when going down.

use crate::dsp::hermite;

/// Stereo, frame in, any number of frames out. Holds no heap memory.
#[derive(Debug, Clone)]
pub struct StreamResampler {
    from: u32,
    to: u32,
    step: f64,
    hist: [[f32; 4]; 2],
    received: u64,
    emitted: u64,
}

impl StreamResampler {
    pub fn new(from: u32, to: u32) -> Self {
        let (from, to) = (from.max(1), to.max(1));
        Self {
            from,
            to,
            step: from as f64 / to as f64,
            hist: [[0.0; 4]; 2],
            received: 0,
            emitted: 0,
        }
    }

    pub fn rates(&self) -> (u32, u32) {
        (self.from, self.to)
    }

    pub fn reset(&mut self) {
        *self = Self::new(self.from, self.to);
    }

    /// Output frame `n` sits at input position `n * from / to`; it is emitted once the two
    /// input frames after it have arrived, so the stream lags by two input frames.
    pub fn push(&mut self, l: f32, r: f32, mut emit: impl FnMut(f32, f32)) {
        if self.received == 0 {
            self.hist = [[l; 4], [r; 4]];
        } else {
            for (h, v) in self.hist.iter_mut().zip([l, r]) {
                h.copy_within(1.., 0);
                h[3] = v;
            }
        }
        let j = self.received;
        self.received += 1;
        loop {
            let pos = self.emitted as f64 * self.step;
            let i = pos.floor();
            if i as u64 + 2 > j {
                break;
            }
            let f = pos - i;
            emit(
                hermite(&self.hist[0], 1.0 + f) as f32,
                hermite(&self.hist[1], 1.0 + f) as f32,
            );
            self.emitted += 1;
        }
    }

    /// Emits what is left up to the last input frame, holding the last frame past the end.
    pub fn finish(&mut self, mut emit: impl FnMut(f32, f32)) {
        if self.received == 0 {
            return;
        }
        let last = self.received - 1;
        loop {
            let pos = self.emitted as f64 * self.step;
            let i = pos.floor();
            if i > last as f64 {
                break;
            }
            let at = |ch: usize, k: i64| {
                let k = k.clamp(0, last as i64) as u64;
                self.hist[ch][(3 - (last - k).min(3)) as usize]
            };
            let i = i as i64;
            let f = pos - i as f64;
            let w = |ch| [at(ch, i - 1), at(ch, i), at(ch, i + 1), at(ch, i + 2)];
            emit(
                hermite(&w(0), 1.0 + f) as f32,
                hermite(&w(1), 1.0 + f) as f32,
            );
            self.emitted += 1;
        }
    }
}

/// Frames `frames` input frames become at the new rate (what `convert` returns).
pub fn converted_len(frames: usize, from: u32, to: u32) -> usize {
    if frames == 0 || from == to {
        return frames;
    }
    let step = from.max(1) as f64 / to.max(1) as f64;
    let last = (frames - 1) as f64;
    let within = |k: usize| (k as f64 * step).floor() <= last;
    let mut n = (frames as f64 / step).ceil() as usize;
    while n > 0 && !within(n - 1) {
        n -= 1;
    }
    while within(n) {
        n += 1;
    }
    n
}

/// Whole-buffer conversion for a finished take (not for the audio callback).
pub fn convert(l: &[f32], r: &[f32], from: u32, to: u32) -> (Vec<f32>, Vec<f32>) {
    let n = l.len().min(r.len());
    if from == to {
        return (l[..n].to_vec(), r[..n].to_vec());
    }
    let cap = converted_len(n, from, to);
    let (mut ol, mut or) = (Vec::with_capacity(cap), Vec::with_capacity(cap));
    let mut rs = StreamResampler::new(from, to);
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::TAU;

    fn tone(rate: u32, hz: f64, amp: f64, frames: usize) -> Vec<f32> {
        (0..frames)
            .map(|n| (amp * (TAU * hz * n as f64 / rate as f64).sin()) as f32)
            .collect()
    }

    /// Frequency from the first and last rising zero crossings, linearly interpolated.
    pub(crate) fn rising_crossings_hz(x: &[f32], rate: u32) -> f64 {
        let at: Vec<f64> = x
            .windows(2)
            .enumerate()
            .filter(|(_, w)| w[0] < 0.0 && w[1] >= 0.0)
            .map(|(i, w)| i as f64 + (w[0] / (w[0] - w[1])) as f64)
            .collect();
        (at.len() - 1) as f64 * rate as f64 / (at[at.len() - 1] - at[0])
    }

    #[test]
    fn same_rate_is_the_identity_and_the_stream_lags_two_frames() {
        let x = tone(48_000, 997.0, 0.5, 500);
        let (l, r) = convert(&x, &x, 48_000, 48_000);
        assert_eq!(l, x);
        assert_eq!(r, x);
        let mut rs = StreamResampler::new(48_000, 48_000);
        let mut out = Vec::new();
        for &v in &x {
            rs.push(v, v, |a, _| out.push(a));
        }
        assert_eq!(out.len(), x.len() - 2);
        rs.finish(|a, _| out.push(a));
        assert_eq!(out, x);
    }

    #[test]
    fn a_1khz_tone_from_48k_to_44k1_keeps_length_frequency_and_level() {
        let x = tone(48_000, 1000.0, 0.5, 48_000);
        let (l, _) = convert(&x, &x, 48_000, 44_100);
        assert_eq!(l.len(), 44_100);
        assert_eq!(converted_len(48_000, 48_000, 44_100), 44_100);
        let ideal = tone(44_100, 1000.0, 0.5, 44_100);
        let err = l[..44_000]
            .iter()
            .zip(&ideal)
            .map(|(a, b)| (a - b).abs())
            .fold(0.0f32, f32::max);
        assert!(err < 5e-5, "max error {err} (measured 1.8e-5, -89 dBFS)");
        let hz = rising_crossings_hz(&l, 44_100);
        assert!((hz - 1000.0).abs() < 0.01, "{hz} Hz");
        let peak = l.iter().fold(0.0f32, |m, v| m.max(v.abs()));
        assert!((peak - 0.5).abs() < 1e-3, "peak {peak}");
    }

    #[test]
    fn streaming_in_any_chunking_matches_whole_buffer_conversion() {
        let x = tone(44_100, 440.0, 0.8, 9_999);
        for (from, to) in [(44_100, 48_000), (96_000, 44_100), (22_050, 44_100)] {
            let (want, _) = convert(&x, &x, from, to);
            assert_eq!(want.len(), converted_len(x.len(), from, to));
            let mut rs = StreamResampler::new(from, to);
            let mut got = Vec::new();
            for chunk in x.chunks(37) {
                for &v in chunk {
                    rs.push(v, -v, |a, b| {
                        assert_eq!(a, -b);
                        got.push(a);
                    });
                }
            }
            rs.finish(|a, _| got.push(a));
            assert_eq!(got, want, "{from} -> {to}");
        }
    }
}
