//! Chop: slice points for a pad, as fractions of its Start..End window (ascending, first 0,
//! at most 16), with term-mpc's detectors and edits. Every edit returns a new list.

use crate::pad::PadParams;
use crate::params::js_round;
use crate::project::{Chop, ChopType};
use crate::wav::Sample;

pub const MAX_SLICES: usize = 16;
/// Analysis hop of the onset detector (about 1.5 ms at 44.1 kHz).
const HOP: usize = 64;
/// The rise is measured against the quietest hop in this window before it.
const LOOKBACK: usize = 8;
/// Slice 1 and the last slice keep this much of the pad's window when Start or End moves.
const EDGE_GAP: f64 = 0.001;

/// Ascending, unique, inside (0, 1), with 0 first, at most [`MAX_SLICES`].
pub fn clean_points(points: &[f64]) -> Vec<f64> {
    let mut sorted: Vec<f64> = points
        .iter()
        .copied()
        .filter(|p| p.is_finite() && *p > 0.0 && *p < 1.0)
        .collect();
    sorted.sort_by(f64::total_cmp);
    let mut out = vec![0.0];
    for (i, &p) in sorted.iter().enumerate() {
        if i == 0 || p - sorted[i - 1] > 1e-9 {
            out.push(p);
        }
    }
    out.truncate(MAX_SLICES);
    out
}

/// Frame range of a 0..1 Start..End window, as the mixer plays it.
pub fn window_frames(frames: usize, start: f64, end: f64) -> (usize, usize) {
    let n = frames as f64;
    let s = (start.min(end) * n).floor().max(0.0) as usize;
    let e = (start.max(end) * n).ceil().max(0.0) as usize;
    (s, e)
}

/// Slice `i` as fractions of the window: its start, and the next slice's start or 1.
pub fn slice_bounds(points: &[f64], i: usize) -> (f64, f64) {
    let s = points.get(i).copied().unwrap_or(0.0);
    (s, points.get(i + 1).copied().unwrap_or(1.0))
}

/// Regions 4/8/16: equal slices.
pub fn chop_regions(count: usize) -> Vec<f64> {
    let n = count.clamp(1, MAX_SLICES);
    (0..n).map(|i| i as f64 / n as f64).collect()
}

/// Threshold chop: slices start at onsets, where a hop's energy rises well above the quietest
/// of the hops just before it and is loud enough against the window's loudest hop. Threshold
/// 0..100: higher needs louder onsets and a bigger rise, so fewer slices. Past 16 slices the
/// weakest onsets go. Onsets closer than 50 ms are one hit.
pub fn chop_threshold(audio: &Sample, start: f64, end: f64, threshold: f64) -> Vec<f64> {
    let (l, r) = (&audio.l[..], &audio.r[..audio.l.len().min(audio.r.len())]);
    let (ws, we) = window_frames(r.len(), start, end);
    let span = we.saturating_sub(ws);
    let hops = span / HOP;
    if hops < 2 {
        return vec![0.0];
    }
    let min_gap = js_round(0.05 * audio.rate as f64) as i64;
    let t = threshold.clamp(0.0, 100.0) / 100.0;

    let mut db = vec![0.0f64; hops];
    let mut peak = f64::NEG_INFINITY;
    for (k, d) in db.iter_mut().enumerate() {
        let mut sum = 0.0f64;
        for i in ws + k * HOP..ws + (k + 1) * HOP {
            let (a, b) = (l[i] as f64, r[i] as f64);
            sum += a * a + b * b;
        }
        *d = 10.0 * (sum / (2 * HOP) as f64 + 1e-20).log10();
        if *d > peak {
            peak = *d;
        }
    }
    let gate = peak - (54.0 - 48.0 * t);
    let rise = 6.0 + 18.0 * t;

    let mut found: Vec<(i64, f64)> = Vec::new();
    let mut last: Option<i64> = None;
    for k in 1..hops {
        if db[k] < gate {
            continue;
        }
        let floor = db[k.saturating_sub(LOOKBACK)..k]
            .iter()
            .fold(f64::INFINITY, |a, &b| a.min(b));
        let strength = db[k] - floor;
        if strength < rise {
            continue;
        }
        let at = onset_frame(l, r, ws + (k - 1) * HOP, ws + (k + 1) * HOP) as i64;
        if last.is_some_and(|last| at - last < min_gap) {
            continue;
        }
        last = Some(at);
        if at - ws as i64 >= min_gap {
            found.push((at, strength));
        }
    }
    found.sort_by(|a, b| b.1.total_cmp(&a.1));
    let kept: Vec<f64> = found
        .iter()
        .take(MAX_SLICES - 1)
        .map(|&(at, _)| (at - ws as i64) as f64 / span as f64)
        .collect();
    clean_points(&kept)
}

/// First frame in `from..to` reaching a quarter of the range's peak: the start of the hit.
fn onset_frame(l: &[f32], r: &[f32], from: usize, to: usize) -> usize {
    let mut peak = 0.0f64;
    for i in from..to {
        peak = peak.max((l[i] as f64).abs()).max((r[i] as f64).abs());
    }
    let level = peak / 4.0;
    (from..to)
        .find(|&i| (l[i] as f64).abs() >= level || (r[i] as f64).abs() >= level)
        .unwrap_or(from)
}

/// Points for a chop type: detected, regions, or the manual list kept.
pub fn chop_points(chop: &Chop, audio: &Sample, start: f64, end: f64) -> Vec<f64> {
    match chop.kind {
        ChopType::Threshold => chop_threshold(audio, start, end, chop.threshold),
        ChopType::Regions4 => chop_regions(4),
        ChopType::Regions8 => chop_regions(8),
        ChopType::Regions16 => chop_regions(16),
        ChopType::Manual => clean_points(&chop.points),
    }
}

/// The pad's chop with a new type and threshold, re-chopped.
pub fn rechop(
    chop: &Chop,
    audio: &Sample,
    start: f64,
    end: f64,
    kind: ChopType,
    threshold: f64,
) -> Chop {
    let mut next = Chop {
        kind,
        threshold,
        ..chop.clone()
    };
    next.points = chop_points(&next, audio, start, end);
    next
}

/// Re-chop without the decoded audio: regions are computed, the other types keep their points.
pub fn rechop_without_audio(chop: &Chop, kind: ChopType, threshold: f64) -> Chop {
    let points = match kind {
        ChopType::Regions4 => chop_regions(4),
        ChopType::Regions8 => chop_regions(8),
        ChopType::Regions16 => chop_regions(16),
        _ => chop.points.clone(),
    };
    Chop {
        kind,
        threshold,
        points,
        ..chop.clone()
    }
}

/// Editing slices makes the chop Manual (and cannot be undone).
pub fn edited_chop(chop: &Chop, points: &[f64]) -> Chop {
    Chop {
        kind: ChopType::Manual,
        points: clean_points(points),
        ..chop.clone()
    }
}

/// Manual: a tap at `at` (0..1 of the window) adds a slice start.
pub fn add_slice_point(points: &[f64], at: f64) -> Vec<f64> {
    if points.len() >= MAX_SLICES {
        return clean_points(points);
    }
    let mut all = points.to_vec();
    all.push(at);
    clean_points(&all)
}

/// Split: slice `i` becomes two halves; later slices move up one.
pub fn split_slice(points: &[f64], i: usize) -> Vec<f64> {
    if i >= points.len() || points.len() >= MAX_SLICES {
        return clean_points(points);
    }
    let (s, e) = slice_bounds(points, i);
    let mut all = points.to_vec();
    all.push((s + e) / 2.0);
    clean_points(&all)
}

/// Merge: slice `i` joins the previous one; later slices move down one.
pub fn merge_slice(points: &[f64], i: usize) -> Vec<f64> {
    if i == 0 || i >= points.len() {
        return clean_points(points);
    }
    clean_points(&without(points, i))
}

/// Erase: slice `i` is removed into the previous slice; slice 1 has none, so it goes into
/// the next one.
pub fn remove_slice(points: &[f64], i: usize) -> Vec<f64> {
    if i == 0 {
        return if points.len() > 1 {
            clean_points(&without(points, 1))
        } else {
            clean_points(points)
        };
    }
    merge_slice(points, i)
}

fn without(points: &[f64], i: usize) -> Vec<f64> {
    let mut out = points.to_vec();
    out.remove(i);
    out
}

/// Moves slice `i`'s start, which is also the previous slice's end; it stays between its
/// neighbours. Slice 1 starts at the pad's Start, so `i` 0 changes nothing.
pub fn set_slice_start(points: &[f64], i: usize, at: f64) -> Vec<f64> {
    if i == 0 || i >= points.len() {
        return clean_points(points);
    }
    let lo = points[i - 1];
    let hi = points.get(i + 1).copied().unwrap_or(1.0);
    let mut out = points.to_vec();
    out[i] = if at.is_nan() {
        f64::NAN
    } else {
        (hi - 1e-6).min((lo + 1e-6).max(at))
    };
    clean_points(&out)
}

/// Moves slice `i`'s end (the next slice's start). The last slice ends at the pad's End.
pub fn set_slice_end(points: &[f64], i: usize, at: f64) -> Vec<f64> {
    set_slice_start(points, i + 1, at)
}

/// Slice 1's start is the pad's Start: moves Start (and the loop point under Loop Lock) and
/// returns the points that keep the other slices where they are in the sample.
pub fn move_start(pad: &mut PadParams, points: &[f64], start: f64) -> Vec<f64> {
    let span = pad.end - pad.start;
    let abs: Vec<f64> = points.iter().map(|f| pad.start + f * span).collect();
    let limit = abs.get(1).copied().unwrap_or(pad.end) - EDGE_GAP;
    pad.start = js_clamp(start, 0.0, limit);
    if pad.loop_lock {
        pad.loop_point = pad.start;
    }
    let next = pad.end - pad.start;
    let mut out = vec![0.0];
    out.extend(abs.iter().skip(1).map(|a| (a - pad.start) / next));
    out
}

/// The last slice's end is the pad's End: moves End and returns the points that keep the
/// slices where they are in the sample.
pub fn move_end(pad: &mut PadParams, points: &[f64], end: f64) -> Vec<f64> {
    let span = pad.end - pad.start;
    let abs: Vec<f64> = points.iter().map(|f| pad.start + f * span).collect();
    let last = abs.last().copied().unwrap_or(f64::NAN);
    pad.end = js_clamp(end, last + EDGE_GAP, 1.0);
    let next = pad.end - pad.start;
    abs.iter().map(|a| (a - pad.start) / next).collect()
}

/// `Math.min(hi, Math.max(lo, v))`: NaN in, NaN out, and `lo > hi` gives `hi`.
fn js_clamp(v: f64, lo: f64, hi: f64) -> f64 {
    if v.is_nan() || lo.is_nan() || hi.is_nan() {
        return f64::NAN;
    }
    hi.min(lo.max(v))
}

/// The slice a pad plays in Chop: pad `local` (0-based) plays slice `local` of the source
/// pad; past the last slice it plays its own sample whole (`None`).
pub fn slice_for_pad(points: &[f64], local: usize) -> Option<usize> {
    (points.len() > 1 && local < points.len()).then_some(local)
}

/// Manual chop while the pad plays: the slice point for a tap `elapsed` output frames after
/// the hit started sounding (the hit frame plus the pad's Offset, minus any input latency).
/// `rate_ratio` is the sample's rate over the output rate. `None` when the tap falls outside
/// the window.
pub fn chop_mark_point(
    pad: &PadParams,
    sample_frames: usize,
    rate_ratio: f64,
    elapsed: f64,
) -> Option<f64> {
    let span = (pad.end - pad.start).abs() * sample_frames as f64;
    if span < 2.0 {
        return None;
    }
    let rate = 2f64.powf((pad.semi + pad.fine / 100.0) / 12.0);
    let mut point = elapsed * rate_ratio * rate / span;
    if pad.reverse {
        point = 1.0 - point;
    }
    (point > 0.0 && point < 1.0).then_some(point)
}

/// The pad fields a brand-new sample gets: the whole sample, and the given slices (Manual when
/// there is more than one).
pub fn fresh_chop(points: &[f64]) -> Chop {
    let d = Chop::default();
    let many = points.len() > 1;
    Chop {
        on: many,
        kind: if many { ChopType::Manual } else { d.kind },
        points: points.to_vec(),
        ..d
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn regions_and_bounds() {
        assert_eq!(chop_regions(4), [0.0, 0.25, 0.5, 0.75]);
        assert_eq!(chop_regions(16).len(), 16);
        assert_eq!(chop_regions(0), [0.0]);
        assert_eq!(slice_bounds(&chop_regions(4), 3), (0.75, 1.0));
    }

    #[test]
    fn clean_points_dedupes_against_the_sorted_neighbour() {
        let p = clean_points(&[0.5, 0.2, 0.2, 1.0, -1.0, f64::NAN, 0.2 + 5e-10, 0.2 + 1e-9]);
        assert_eq!(p, [0.0, 0.2, 0.5]);
        assert_eq!(clean_points(&[]), [0.0]);
    }

    #[test]
    fn split_merge_remove() {
        let points = [0.0, 0.2, 0.45, 0.8];
        for i in 0..points.len() {
            let split = split_slice(&points, i);
            assert_eq!(split.len(), 5);
            let (a, b) = slice_bounds(&points, i);
            assert_eq!(slice_bounds(&split, i), (a, (a + b) / 2.0));
            assert_eq!(merge_slice(&split, i + 1), points);
        }
        assert_eq!(split_slice(&chop_regions(16), 3), chop_regions(16));
        let q = [0.0, 0.25, 0.5, 0.75];
        assert_eq!(merge_slice(&q, 2), [0.0, 0.25, 0.75]);
        assert_eq!(merge_slice(&q, 0), q);
        assert_eq!(remove_slice(&q, 0), [0.0, 0.5, 0.75]);
        assert_eq!(remove_slice(&[0.0], 0), [0.0]);
    }

    #[test]
    fn manual_taps_and_edges() {
        let mut points = vec![0.0];
        for k in 1..20 {
            points = add_slice_point(&points, k as f64 / 20.0);
        }
        assert_eq!(points.len(), MAX_SLICES);
        assert_eq!(set_slice_start(&[0.0, 0.25, 0.5], 1, 0.3), [0.0, 0.3, 0.5]);
        assert!(set_slice_start(&[0.0, 0.25, 0.5], 1, 0.9)[1] < 0.5);
        assert_eq!(set_slice_start(&[0.0, 0.25], 0, 0.1), [0.0, 0.25]);
        assert_eq!(set_slice_end(&[0.0, 0.25, 0.5], 0, 0.1), [0.0, 0.1, 0.5]);
        assert_eq!(set_slice_end(&[0.0, 0.25, 0.5], 2, 0.9), [0.0, 0.25, 0.5]);
    }

    #[test]
    fn moving_start_keeps_later_slices_in_place() {
        let mut pad = PadParams {
            start: 0.2,
            end: 0.6,
            ..PadParams::default()
        };
        let points = move_start(&mut pad, &[0.0, 0.5], 0.1);
        assert_eq!(pad.start, 0.1);
        assert_eq!(pad.loop_point, 0.1);
        assert!((0.1 + points[1] * 0.5 - 0.4).abs() < 1e-12);
        let points = move_end(&mut pad, &points, 0.3);
        assert!((pad.end - (0.4 + EDGE_GAP)).abs() < 1e-12);
        assert!((0.1 + points[1] * (pad.end - 0.1) - 0.4).abs() < 1e-12);
        let mut tight = PadParams::default();
        move_start(&mut tight, &[0.0, 0.0005], 0.5);
        assert!(tight.start < 0.0);
    }

    #[test]
    fn chop_mark_follows_tune_and_reverse() {
        let pad = PadParams {
            semi: 12.0,
            ..PadParams::default()
        };
        assert_eq!(chop_mark_point(&pad, 1000, 1.0, 250.0), Some(0.5));
        let rev = PadParams {
            reverse: true,
            ..PadParams::default()
        };
        assert_eq!(chop_mark_point(&rev, 1000, 1.0, 250.0), Some(0.75));
        assert_eq!(chop_mark_point(&rev, 1000, 1.0, 1000.0), None);
        let at_48k = chop_mark_point(&PadParams::default(), 44100, 44100.0 / 48000.0, 24000.0);
        assert!(
            (at_48k.unwrap() - 0.5).abs() < 1e-12,
            "half a second in at 48 kHz"
        );
    }

    #[test]
    fn pads_past_the_last_slice_play_whole() {
        assert_eq!(slice_for_pad(&[0.0, 0.5], 1), Some(1));
        assert_eq!(slice_for_pad(&[0.0, 0.5], 2), None);
        assert_eq!(slice_for_pad(&[0.0], 0), None);
        assert!(!fresh_chop(&[0.0]).on);
        assert_eq!(fresh_chop(&[0.0, 0.5]).kind, ChopType::Manual);
    }
}
