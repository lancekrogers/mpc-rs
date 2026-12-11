//! Destructive sample edits (Trim, Normalize, Extract), waveform data, and the project side of
//! putting a new sample on a pad. Edits are pure: each returns a new sample and the pad change
//! that goes with it; the source is never touched.

use std::collections::HashSet;

use crate::chop::{fresh_chop, slice_bounds, window_frames};
use crate::pad::PadParams;
use crate::project::{Chop, LibraryEntry, Pad, Project};
use crate::wav::Sample;

/// What the edited pad needs besides pointing at the new sample.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PadPatch {
    /// Every Sample Mode parameter and the chop go back to a new pad's defaults first.
    pub defaults: bool,
    pub start: Option<f64>,
    pub end: Option<f64>,
    pub loop_point: Option<f64>,
    pub chop: Option<Chop>,
}

impl PadPatch {
    pub fn apply(&self, pad: &mut Pad) {
        if self.defaults {
            pad.params = PadParams::default();
            pad.chop = Chop::default();
        }
        if let Some(v) = self.start {
            pad.params.start = v;
        }
        if let Some(v) = self.end {
            pad.params.end = v;
        }
        if let Some(v) = self.loop_point {
            pad.params.loop_point = v;
        }
        if let Some(c) = &self.chop {
            pad.chop = c.clone();
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Edit {
    pub sample: Sample,
    pub pad: PadPatch,
}

/// Settings for a brand-new sample on a pad: the whole sample, and the slices given (none
/// when `points` is `[0]`).
pub fn fresh_patch(points: &[f64]) -> PadPatch {
    PadPatch {
        start: Some(0.0),
        end: Some(1.0),
        loop_point: Some(0.0),
        chop: Some(fresh_chop(points)),
        ..PadPatch::default()
    }
}

fn copy_range(audio: &Sample, from: usize, to: usize, gain: f64) -> Sample {
    let n = to.saturating_sub(from);
    let at = |ch: &[f32], i: usize| ch.get(from + i).copied().unwrap_or(0.0);
    let (l, r) = if gain == 1.0 {
        (
            (0..n).map(|i| at(&audio.l, i)).collect(),
            (0..n).map(|i| at(&audio.r, i)).collect(),
        )
    } else {
        (
            (0..n)
                .map(|i| (at(&audio.l, i) as f64 * gain) as f32)
                .collect(),
            (0..n)
                .map(|i| (at(&audio.r, i) as f64 * gain) as f32)
                .collect(),
        )
    };
    Sample {
        rate: audio.rate,
        l,
        r,
    }
}

/// Trim Sample: keeps only Start..End. The pad then spans the whole new sample; its loop
/// point moves with the audio, and its chop points (fractions of the window) still fit.
pub fn trim_sample(audio: &Sample, pad: &PadParams) -> Edit {
    let frames = audio.frames();
    let (s, e) = window_frames(frames, pad.start, pad.end);
    let out = copy_range(audio, s, e, 1.0);
    let loop_point = if out.frames() > 0 {
        (pad.loop_point * frames as f64 - s as f64) / out.frames() as f64
    } else {
        0.0
    };
    Edit {
        sample: out,
        pad: PadPatch {
            start: Some(0.0),
            end: Some(1.0),
            loop_point: Some(1f64.min(0f64.max(loop_point))),
            ..PadPatch::default()
        },
    }
}

/// Highest absolute sample in `from..to` of either channel.
pub fn peak_level(audio: &Sample, from: usize, to: usize) -> f64 {
    let to = to.min(audio.l.len()).min(audio.r.len());
    let mut peak = 0.0f64;
    for i in from..to {
        peak = peak
            .max((audio.l[i] as f64).abs())
            .max((audio.r[i] as f64).abs());
    }
    peak
}

/// Normalize: the gain that brings the peak between Start and End to 0 dBFS, applied to the
/// whole sample (audio outside the window may then clip when written). Silence is unchanged.
pub fn normalize_sample(audio: &Sample, pad: &PadParams) -> Edit {
    let (s, e) = window_frames(audio.frames(), pad.start, pad.end);
    let peak = peak_level(audio, s, e);
    let gain = if peak > 0.0 { 1.0 / peak } else { 1.0 };
    Edit {
        sample: copy_range(audio, 0, audio.frames(), gain),
        pad: PadPatch::default(),
    }
}

/// Extract: slice `slice` as a new sample for a fresh pad, exactly the frames the slice plays.
pub fn extract_slice(audio: &Sample, pad: &PadParams, points: &[f64], slice: usize) -> Edit {
    let (ws, we) = window_frames(audio.frames(), pad.start, pad.end);
    let (a, b) = slice_bounds(points, slice);
    let span = (we - ws) as f64;
    let from = ws + (a * span).floor() as usize;
    let to = ws + (b * span).ceil() as usize;
    Edit {
        sample: copy_range(audio, from, to, 1.0),
        pad: PadPatch {
            defaults: true,
            ..PadPatch::default()
        },
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Channel {
    Left,
    Right,
}

/// Min/max per column over frames `from..to` of both channels (or one), at any zoom. Zoomed
/// past one frame per column, a column shows the sample under it.
pub fn peaks(
    audio: &Sample,
    from: usize,
    to: usize,
    columns: usize,
    channel: Option<Channel>,
) -> (Vec<f32>, Vec<f32>) {
    let mut min = vec![0.0f32; columns];
    let mut max = vec![0.0f32; columns];
    let frames = audio.l.len().min(audio.r.len());
    if columns == 0 || to <= from || frames == 0 {
        return (min, max);
    }
    let (span, n) = ((to - from) as f64, columns as f64);
    for c in 0..columns {
        let a = from as f64 + (c as f64 * span) / n;
        let b = from as f64 + ((c + 1) as f64 * span) / n;
        let i0 = a.floor() as usize;
        let i1 = frames.min((i0 + 1).max(b.ceil() as usize));
        let (mut lo, mut hi) = (f32::INFINITY, f32::NEG_INFINITY);
        for i in i0..i1 {
            let l = if channel == Some(Channel::Right) {
                audio.r[i]
            } else {
                audio.l[i]
            };
            let r = if channel == Some(Channel::Left) {
                audio.l[i]
            } else {
                audio.r[i]
            };
            for v in [l, r] {
                if v < lo {
                    lo = v;
                }
                if v > hi {
                    hi = v;
                }
            }
        }
        min[c] = if lo == f32::INFINITY { 0.0 } else { lo };
        max[c] = if hi == f32::NEG_INFINITY { 0.0 } else { hi };
    }
    (min, max)
}

/// The frame range shown at `zoom` 0..100 around frame `at`: 0 shows the whole sample, 100
/// shows `min_span` frames; the range stays inside the sample.
pub fn zoom_range(frames: usize, at: f64, zoom: f64, min_span: usize) -> (usize, usize) {
    if frames == 0 {
        return (0, 0);
    }
    let z = zoom.clamp(0.0, 100.0) / 100.0;
    let n = frames as f64;
    let smallest = n.min(min_span.max(1) as f64);
    let span = crate::params::js_round(n * (smallest / n).powf(z));
    let from = (n - span).min(0f64.max(crate::params::js_round(at - span / 2.0)));
    (from as usize, (from + span) as usize)
}

/// The first pad from `from` on (wrapping) without a sample.
pub fn next_free_pad(pads: &[Pad], from: usize) -> Option<usize> {
    (0..pads.len())
        .map(|k| (from + k) % pads.len())
        .find(|&i| pads[i].sample.is_none())
}

/// Erase: the pad no longer has a sample or slices; its other settings stay.
pub fn erase_sample(project: &mut Project, pad: usize) {
    if let Some(p) = project.pads.get_mut(pad) {
        p.sample = None;
        p.chop.on = false;
        p.chop.points = vec![0.0];
    }
}

/// A library id for `path`: its file name without the extension, made unique with "-2", "-3"…
pub fn library_id(path: &str, taken: &HashSet<String>) -> String {
    let file = path.rsplit('/').next().unwrap_or("sample");
    let base = match file.rfind('.') {
        Some(dot) if dot + 1 < file.len() && !file[dot + 1..].contains('.') => &file[..dot],
        _ => file,
    };
    let base = if base.is_empty() { "sample" } else { base };
    let mut id = base.to_string();
    let mut n = 2;
    while taken.contains(&id) {
        id = format!("{base}-{n}");
        n += 1;
    }
    id
}

/// Points `pad` at the file `path` (added to the library once) and applies `patch`. Returns the
/// library id. `path` is stored as given.
pub fn assign_sample(project: &mut Project, pad: usize, path: &str, patch: &PadPatch) -> String {
    let id = match project.library.iter().find(|e| e.path() == path) {
        Some(e) => e.id().to_string(),
        None => {
            let taken: HashSet<String> = project.library.iter().map(|e| e.id().into()).collect();
            let id = library_id(path, &taken);
            project.library.push(LibraryEntry::new(&id, path));
            id
        }
    };
    if let Some(p) = project.pads.get_mut(pad) {
        patch.apply(p);
        p.sample = Some(id.clone());
    }
    id
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ramp(frames: usize) -> Sample {
        Sample {
            rate: 44100,
            l: (0..frames).map(|i| i as f32 / 1000.0).collect(),
            r: (0..frames).map(|i| -(i as f32) / 1000.0).collect(),
        }
    }

    #[test]
    fn trim_keeps_the_window_and_moves_the_loop_point() {
        let src = ramp(1000);
        let pad = PadParams {
            start: 0.1,
            end: 0.6,
            loop_point: 0.35,
            ..PadParams::default()
        };
        let e = trim_sample(&src, &pad);
        assert_eq!(e.sample.frames(), 500);
        assert_eq!(e.sample.l[0], src.l[100]);
        assert_eq!(e.sample.l[499], src.l[599]);
        assert_eq!(e.pad.loop_point, Some(0.5));
    }

    #[test]
    fn library_ids_drop_the_extension_and_stay_unique() {
        let mut taken = HashSet::new();
        assert_eq!(library_id("/rec/take.wav", &taken), "take");
        taken.insert("take".to_string());
        assert_eq!(library_id("x/take.wav", &taken), "take-2");
        assert_eq!(library_id("/rec/.wav", &taken), "sample");
        assert_eq!(library_id("a.b.wav", &taken), "a.b");
        assert_eq!(library_id("file.", &taken), "file.");
    }

    #[test]
    fn next_free_erase_assign() {
        let mut p = Project::new("t");
        p.pads[0].sample = Some("a".into());
        p.pads[1].sample = Some("b".into());
        assert_eq!(next_free_pad(&p.pads, 0), Some(2));
        assert_eq!(next_free_pad(&p.pads, 127), Some(127));
        p.pads[1].chop.points = vec![0.0, 0.5];
        p.pads[1].chop.on = true;
        let mut erased = p.clone();
        erase_sample(&mut erased, 1);
        assert_eq!(erased.pads[1].sample, None);
        assert_eq!(erased.pads[1].chop.points, [0.0]);
        let first = assign_sample(&mut p, 5, "/rec/take.wav", &fresh_patch(&[0.0]));
        let again = assign_sample(&mut p, 6, "/rec/take.wav", &PadPatch::default());
        assert_eq!(first, again);
        assert_eq!(p.library.len(), 1);
        let other = assign_sample(&mut p, 7, "/other/take.wav", &PadPatch::default());
        assert_eq!(other, "take-2");
        let mut full = p.pads.clone();
        for pad in &mut full {
            pad.sample = Some("x".into());
        }
        assert_eq!(next_free_pad(&full, 0), None);
    }

    #[test]
    fn extract_resets_the_new_pad() {
        let mut pad = Pad::default();
        pad.params.semi = 5.0;
        let e = extract_slice(&ramp(100), &PadParams::default(), &[0.0, 0.5], 1);
        e.pad.apply(&mut pad);
        assert_eq!(pad.params, PadParams::default());
        assert_eq!(e.sample.frames(), 50);
    }
}
