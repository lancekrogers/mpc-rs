//! Finding a known click in a recording by cross-correlation, and what the spread of the
//! found delays says.

/// Frames in one click.
pub const CLICK_LEN: usize = 128;
/// Below this RMS (about -90 dBFS) the input is taken as silent.
const SILENT_RMS: f64 = 3.2e-5;
/// A peak must stand this far above the window's median correlation.
const MIN_PEAK_RATIO: f64 = 10.0;
/// And match the click's shape at least this well (normalised correlation, 0..1).
const MIN_SHAPE: f64 = 0.5;
/// Found delays further than this from the median are counted as outliers.
const AGREE_FRAMES: i64 = 48;

/// A burst of pseudo-random signs under a Hann window: one sharp correlation peak, and
/// short enough to sound like a click. Peak `level` (linear).
pub fn click(level: f32) -> Vec<f32> {
    let mut state = 0x9E37_79B9u32;
    (0..CLICK_LEN)
        .map(|i| {
            state ^= state << 13;
            state ^= state >> 17;
            state ^= state << 5;
            let sign = if state & 1 == 0 { 1.0 } else { -1.0 };
            let w = 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / (CLICK_LEN - 1) as f32).cos();
            sign * w * level
        })
        .collect()
}

#[derive(Debug, Clone, PartialEq)]
pub struct Detection {
    /// Delay of each click that was found and agrees with the rest, in frames.
    pub delays: Vec<i64>,
    pub expected: usize,
    /// Clicks with no clear peak in their window.
    pub missed: usize,
    /// Clicks found far from the others' median (echo, noise or a wrong peak).
    pub outliers: usize,
    pub median: i64,
    pub min: i64,
    pub max: i64,
    pub stdev: f64,
    /// Strength of the returned click against the one sent, in dB.
    pub gain_db: f64,
    pub rms_db: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub enum NoSignal {
    /// Nothing at all came in: no cable, the wrong input, or the input muted.
    Silent { rms_db: f64 },
    /// Sound came in but not the clicks: the wrong input, the level too low under the
    /// noise, or the output not reaching the cable.
    NoClicks {
        rms_db: f64,
        found: usize,
        expected: usize,
    },
}

impl std::fmt::Display for NoSignal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            NoSignal::Silent { rms_db } => write!(
                f,
                "no signal came back: the input is silent ({rms_db:.0} dBFS RMS). Check the \
                 cable from the output to the input, that --input names the input it is \
                 plugged into, and that the input is not muted"
            ),
            NoSignal::NoClicks {
                rms_db,
                found,
                expected,
            } => write!(
                f,
                "the clicks did not come back: {found} of {expected} found in an input at \
                 {rms_db:.0} dBFS RMS. The cable may be in another input, the output may not \
                 reach it, or the level is too low for the noise (raise --level-db or the \
                 input gain)"
            ),
        }
    }
}

fn db(x: f64) -> f64 {
    20.0 * x.max(1e-12).log10()
}

fn energy(x: &[f32]) -> f64 {
    x.iter().map(|&v| v as f64 * v as f64).sum()
}

/// The strongest match of `template` starting within `search` frames of `at`:
/// (offset, correlation, normalised correlation, median |correlation| of the window).
fn best_match(
    rec: &[f32],
    template: &[f32],
    at: usize,
    search: usize,
) -> Option<(usize, f64, f64, f64)> {
    let n = template.len();
    let end = (at + search + n).min(rec.len());
    if at + n > end {
        return None;
    }
    let window = &rec[at..end];
    let positions = window.len() - n + 1;
    let mut corr = Vec::with_capacity(positions);
    for k in 0..positions {
        let c: f64 = template
            .iter()
            .zip(&window[k..k + n])
            .map(|(&a, &b)| a as f64 * b as f64)
            .sum();
        corr.push(c);
    }
    let (best, &c) = corr
        .iter()
        .enumerate()
        .max_by(|a, b| a.1.abs().total_cmp(&b.1.abs()))?;
    let shape = c.abs()
        / (energy(template) * energy(&window[best..best + n]))
            .sqrt()
            .max(1e-12);
    let mut mags: Vec<f64> = corr.iter().map(|v| v.abs()).collect();
    mags.sort_by(f64::total_cmp);
    Some((best, c, shape, mags[mags.len() / 2]))
}

/// Finds each click sent at input frame `sent[i]` (where the click would start with no
/// delay) within `search` frames after it. `level` is the peak sent.
pub fn detect(rec: &[f32], level: f32, sent: &[u64], search: usize) -> Result<Detection, NoSignal> {
    let rms = (energy(rec) / rec.len().max(1) as f64).sqrt();
    let rms_db = db(rms);
    if rms < SILENT_RMS {
        return Err(NoSignal::Silent { rms_db });
    }
    let template = click(1.0);
    let mut found = Vec::new();
    let mut gains = Vec::new();
    for &at in sent {
        let Some((k, c, shape, median)) = best_match(rec, &template, at as usize, search) else {
            continue;
        };
        if shape >= MIN_SHAPE && c.abs() >= MIN_PEAK_RATIO * median.max(1e-12) {
            found.push(k as i64);
            gains.push(c.abs() / energy(&template) / level.max(1e-9) as f64);
        }
    }
    let expected = sent.len();
    if found.len() * 2 < expected || found.is_empty() {
        return Err(NoSignal::NoClicks {
            rms_db,
            found: found.len(),
            expected,
        });
    }
    let mut sorted = found.clone();
    sorted.sort_unstable();
    let median = sorted[sorted.len() / 2];
    let delays: Vec<i64> = found
        .iter()
        .copied()
        .filter(|d| (d - median).abs() <= AGREE_FRAMES)
        .collect();
    let mean = delays.iter().sum::<i64>() as f64 / delays.len() as f64;
    let var = delays
        .iter()
        .map(|&d| (d as f64 - mean).powi(2))
        .sum::<f64>()
        / delays.len() as f64;
    gains.sort_by(f64::total_cmp);
    Ok(Detection {
        expected,
        missed: expected - found.len(),
        outliers: found.len() - delays.len(),
        median,
        min: *delays.iter().min().unwrap_or(&median),
        max: *delays.iter().max().unwrap_or(&median),
        stdev: var.sqrt(),
        gain_db: db(gains[gains.len() / 2]),
        rms_db,
        delays,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Noise(u64);

    impl Noise {
        fn next(&mut self) -> f32 {
            self.0 = self
                .0
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            ((self.0 >> 40) as f32 / (1u64 << 24) as f32) * 2.0 - 1.0
        }
    }

    const PERIOD: usize = 12_000;

    fn train(
        len: usize,
        delay: usize,
        gain: f32,
        noise: f32,
        count: usize,
    ) -> (Vec<f32>, Vec<u64>) {
        let mut rec = vec![0.0f32; len];
        let mut n = Noise(7);
        for v in rec.iter_mut() {
            *v = n.next() * noise;
        }
        let c = click(0.1);
        let sent: Vec<u64> = (0..count).map(|i| (1_000 + i * PERIOD) as u64).collect();
        for &s in &sent {
            for (i, &v) in c.iter().enumerate() {
                if let Some(x) = rec.get_mut(s as usize + delay + i) {
                    *x += v * gain;
                }
            }
        }
        (rec, sent)
    }

    #[test]
    fn a_clean_delay_is_found_exactly() {
        let (rec, sent) = train(1_000 + 20 * PERIOD, 437, 1.0, 0.0, 20);
        let d = detect(&rec, 0.1, &sent, 9_600).unwrap();
        assert_eq!(d.delays.len(), 20);
        assert_eq!((d.median, d.min, d.max), (437, 437, 437));
        assert_eq!((d.missed, d.outliers), (0, 0));
        assert!(d.stdev < 1e-9);
        assert!(d.gain_db.abs() < 0.1, "{}", d.gain_db);
    }

    #[test]
    fn a_quiet_inverted_click_under_noise_is_found_within_a_frame() {
        let (rec, sent) = train(1_000 + 20 * PERIOD, 1_234, -0.1, 0.01, 20);
        let d = detect(&rec, 0.1, &sent, 9_600).unwrap();
        assert!(d.delays.len() >= 18, "{d:?}");
        assert!((d.median - 1_234).abs() <= 1, "{d:?}");
        assert!(d.max - d.min <= 2, "{d:?}");
        assert!((d.gain_db + 20.0).abs() < 1.0, "{}", d.gain_db);
    }

    #[test]
    fn silence_and_digital_zero_say_nothing_came_back() {
        let zero = vec![0.0f32; 50_000];
        let sent = [1_000u64, 13_000, 25_000];
        match detect(&zero, 0.1, &sent, 9_600) {
            Err(NoSignal::Silent { rms_db }) => assert!(rms_db.is_finite()),
            other => panic!("{other:?}"),
        }
        let err = detect(&[], 0.1, &sent, 9_600).unwrap_err();
        assert!(err.to_string().contains("no signal came back"));
    }

    #[test]
    fn noise_without_clicks_is_not_taken_for_a_delay() {
        let (rec, sent) = train(1_000 + 20 * PERIOD, 0, 0.0, 0.05, 20);
        match detect(&rec, 0.1, &sent, 9_600) {
            Err(NoSignal::NoClicks {
                found, expected, ..
            }) => {
                assert!(found * 2 < expected, "{found}");
                assert_eq!(expected, 20);
            }
            other => panic!("{other:?}"),
        }
        let (rec, sent) = train(1_000 + 20 * PERIOD, 300, 0.002, 0.2, 20);
        let err = detect(&rec, 0.1, &sent, 9_600).unwrap_err();
        assert!(err.to_string().contains("did not come back"), "{err}");
    }

    #[test]
    fn a_click_past_the_search_window_is_missed() {
        let (rec, sent) = train(1_000 + 20 * PERIOD, 10_000, 1.0, 0.001, 20);
        assert!(detect(&rec, 0.1, &sent, 2_000).is_err());
    }
}
