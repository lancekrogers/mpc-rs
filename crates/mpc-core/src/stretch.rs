//! Offline time-stretch (WSOLA): Hann-windowed grains overlap-added at a different
//! hop than they are read, each nudged to the position that best continues the last.
//! Pitch is kept. Allocates; never call it from the audio callback.

const GRAIN: usize = 2048;
const HOP: usize = GRAIN / 4;
const SEARCH: i64 = 384;

/// Stretches `l`/`r` (same length) to `factor` times their length.
pub fn time_stretch(l: &[f32], r: &[f32], factor: f64) -> (Vec<f32>, Vec<f32>) {
    let in_len = l.len();
    let out_len = ((in_len as f64 * factor).round() as usize).max(1);
    let mut out_l = vec![0.0f32; out_len];
    let mut out_r = vec![0.0f32; out_len];
    if in_len == 0 {
        return (out_l, out_r);
    }
    if (factor - 1.0).abs() < 1e-4 {
        let n = out_len.min(in_len);
        out_l[..n].copy_from_slice(&l[..n]);
        out_r[..n].copy_from_slice(&r[..n]);
        return (out_l, out_r);
    }
    let win: Vec<f32> = (0..GRAIN)
        .map(|i| (0.5 - 0.5 * (2.0 * std::f64::consts::PI * i as f64 / GRAIN as f64).cos()) as f32)
        .collect();
    let mut norm = vec![0.0f32; out_len + GRAIN];
    let mut acc_l = vec![0.0f32; out_len + GRAIN];
    let mut acc_r = vec![0.0f32; out_len + GRAIN];
    let at = |buf: &[f32], i: i64| {
        if i >= 0 && (i as usize) < in_len {
            buf[i as usize] as f64
        } else {
            0.0
        }
    };
    let mono = |i: i64| at(l, i) + at(r, i);
    let analysis_hop = HOP as f64 / factor;

    let mut prev = 0i64;
    let mut k = 0usize;
    while k * HOP < out_len {
        let nominal = (k as f64 * analysis_hop).round() as i64;
        let mut best = nominal;
        if k > 0 {
            let target = prev + HOP as i64;
            let mut best_score = f64::NEG_INFINITY;
            let mut d = -SEARCH;
            while d <= SEARCH {
                let cand = nominal + d;
                d += 2;
                if cand < 0 {
                    continue;
                }
                let mut score = 0.0;
                for i in (0..GRAIN as i64 / 2).step_by(4) {
                    score += mono(cand + i) * mono(target + i);
                }
                if score > best_score {
                    best_score = score;
                    best = cand;
                }
            }
        }
        prev = best;
        let out_pos = k * HOP;
        for (i, &hann) in win.iter().enumerate() {
            let w = if k == 0 && i < GRAIN / 2 { 1.0 } else { hann };
            let j = out_pos + i;
            acc_l[j] = (acc_l[j] as f64 + at(l, best + i as i64) * w as f64) as f32;
            acc_r[j] = (acc_r[j] as f64 + at(r, best + i as i64) * w as f64) as f32;
            norm[j] = (norm[j] as f64 + w as f64) as f32;
        }
        k += 1;
    }
    for i in 0..out_len {
        let n = if norm[i] > 0.1 { norm[i] as f64 } else { 1.0 };
        out_l[i] = (acc_l[i] as f64 / n) as f32;
        out_r[i] = (acc_r[i] as f64 / n) as f32;
    }
    (out_l, out_r)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn length_follows_the_factor_and_unity_copies() {
        let x: Vec<f32> = (0..5000).map(|i| (i as f32 * 0.05).sin()).collect();
        let (l, r) = time_stretch(&x, &x, 1.5);
        assert_eq!((l.len(), r.len()), (7500, 7500));
        assert!(l.iter().any(|&v| v.abs() > 0.5));
        let (l, _) = time_stretch(&x, &x, 0.5);
        assert_eq!(l.len(), 2500);
        let (l, _) = time_stretch(&x, &x, 1.0);
        assert_eq!(l, x);
    }
}
