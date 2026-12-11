//! Sample Mode: the selected pad's waveform and its parameters on seven pages (B1 Trim, Mix,
//! Amp Env; B2 Tune, Play; B3 Filter, Filter Env), Loop Lock and Normalize on SHIFT+B1/B2,
//! and the destructive edits (Trim, Normalize, Save Sample) that write new files.

use std::sync::Arc;

use mpc_core::Sample;
use mpc_core::project;
use mpc_core::sample_edit::{
    PadPatch, assign_sample, normalize_sample, peaks, trim_sample, zoom_range,
};
use mpc_core::sample_file::save_sample as write_sample;

use super::EngineModel;
use super::params::{P, PAGES};
use super::screen::{Button, Knob, Screen};
use super::view::{COLS, fit};
use crate::panel::data::{ScreenData, Value, Wave};
use crate::panel::model::{Line, Span, Tone};

#[derive(Debug)]
pub struct SampleUi {
    pub page: usize,
    /// The parameter the encoder and -/+ edit: knob and SHIFT.
    pub sel: (usize, bool),
    /// Zoom 0..100 around Start, End and Loop.
    pub zoom: [f64; 3],
    /// The point the waveform view follows: 0 Start, 1 End, 2 Loop.
    pub focus: usize,
}

impl Default for SampleUi {
    fn default() -> Self {
        Self {
            page: 0,
            sel: (0, false),
            zoom: [0.0; 3],
            focus: 0,
        }
    }
}

pub struct SampleScreen;
pub static SAMPLE: SampleScreen = SampleScreen;

const WAVE_ROWS: usize = 5;

/// The visible part of the selected pad's sample as fractions, around its focused point.
pub fn view_range(m: &EngineModel, default_at: f64) -> (f64, f64) {
    let frames = m.sel_frames();
    if frames == 0 {
        return (0.0, 1.0);
    }
    let p = m.pad(m.sel);
    let focus = m.ui.sample.focus.min(2);
    let at = match focus {
        0 => p.start,
        1 => p.end,
        _ => {
            if p.loop_lock {
                p.start
            } else {
                p.loop_point
            }
        }
    };
    let zoom = m.ui.sample.zoom[focus];
    if zoom <= 0.0 {
        let _ = default_at;
        return (0.0, 1.0);
    }
    let (a, b) = zoom_range(frames, at * frames as f64, zoom, 64);
    (a as f64 / frames as f64, b as f64 / frames as f64)
}

pub fn wave(m: &EngineModel, columns: usize, slices: &[f64]) -> Option<Wave> {
    let pad = m.pad(m.sel);
    let audio = pad.sample.and_then(|i| m.kit.samples.get(i))?;
    let frames = audio.frames();
    let view = view_range(m, 0.5);
    let from = (view.0 * frames as f64) as usize;
    let to = ((view.1 * frames as f64).ceil() as usize).min(frames);
    let (min, max) = peaks(audio, from, to, columns, None);
    let span = pad.end - pad.start;
    Some(Wave {
        min,
        max,
        view,
        start: pad.start,
        end: pad.end,
        loop_point: pad.looping.then_some(if pad.loop_lock {
            pad.start
        } else {
            pad.loop_point
        }),
        slices: slices.iter().map(|s| pad.start + s * span).collect(),
        selected_slice: None,
        reverse: pad.reverse,
        focus: m.ui.sample.focus,
        frames,
        rate: audio.rate,
    })
}

/// The waveform in character cells, with Start, End and Loop as bars and slices as ticks.
pub fn wave_lines(w: &Wave, rows: usize, out: &mut Vec<Line>, selected: Option<usize>) {
    let cols = w.min.len();
    let at = |x: f64| {
        let (a, b) = w.view;
        if x < a || x > b || b <= a {
            None
        } else {
            Some((((x - a) / (b - a)) * (cols as f64 - 1.0)).round() as usize)
        }
    };
    let start = at(w.start);
    let end = at(w.end);
    let lp = w.loop_point.and_then(at);
    let slice_cols: Vec<usize> = w.slices.iter().filter_map(|s| at(*s)).collect();
    let sel_col = selected.and_then(|i| w.slices.get(i)).and_then(|s| at(*s));
    for r in 0..rows {
        let level = 1.0 - (r as f32 + 0.5) / rows as f32 * 2.0;
        let mut spans = Vec::with_capacity(cols);
        for c in 0..cols {
            let filled =
                w.min[c] <= level + 1.0 / rows as f32 && w.max[c] >= level - 1.0 / rows as f32;
            let marker = Some(c) == start || Some(c) == end;
            let inside = start.is_none_or(|s| c >= s) && end.is_none_or(|e| c <= e);
            let bg = if marker {
                Some(Tone::Yellow)
            } else if Some(c) == lp {
                Some(Tone::Green)
            } else if Some(c) == sel_col {
                Some(Tone::Orange)
            } else if slice_cols.contains(&c) && r % 2 == 0 {
                Some(Tone::Faint)
            } else if filled {
                Some(if inside { Tone::Cyan } else { Tone::Blue })
            } else {
                None
            };
            spans.push(Span {
                text: " ".into(),
                fg: Tone::Text,
                bg,
                bold: false,
            });
        }
        out.push(Line(spans));
    }
}

fn page(m: &EngineModel) -> &'static super::params::Page {
    &PAGES[m.ui.sample.page.min(PAGES.len() - 1)]
}

fn param(m: &EngineModel, k: usize, shift: bool) -> Option<P> {
    let pg = page(m);
    if shift { pg.shift[k] } else { pg.knobs[k] }
}

/// Encoder slots of the page: plain knobs first, then SHIFT's.
fn slots(m: &EngineModel) -> Vec<(usize, bool)> {
    let pg = page(m);
    let mut out: Vec<(usize, bool)> = (0..3)
        .filter(|&k| pg.knobs[k].is_some())
        .map(|k| (k, false))
        .collect();
    out.extend((0..3).filter(|&k| pg.shift[k].is_some()).map(|k| (k, true)));
    out
}

fn adjust_selected(m: &mut EngineModel, dir: i32) {
    let s = slots(m);
    let sel = if s.contains(&m.ui.sample.sel) {
        m.ui.sample.sel
    } else {
        let Some(first) = s.first() else { return };
        *first
    };
    m.ui.sample.sel = sel;
    if let Some(p) = param(m, sel.0, sel.1) {
        p.step(m, dir);
        let k = p.knob(m);
        m.say(format!("{} {}", k.label, k.display));
    }
}

impl Screen for SampleScreen {
    fn title(&self, m: &EngineModel) -> String {
        let name = m.sample_name(m.sel).unwrap_or("(empty)");
        format!("SAMPLE {} {name}", m.pad_label(m.sel))
    }

    fn body(&self, m: &EngineModel, out: &mut Vec<Line>) {
        let p = m.pad(m.sel);
        let mut flags = vec![Span::new(fit(page(m).name, 10), Tone::Cyan).bold()];
        for (name, on) in [
            ("NOTE ON", p.note_on),
            ("LOOP", p.looping),
            ("REV", p.reverse),
            ("LOCK", p.loop_lock),
            ("MUTE", p.mute),
        ] {
            let span = Span::new(
                format!(" {name} "),
                if on { Tone::Black } else { Tone::Faint },
            );
            flags.push(if on { span.on(Tone::Green) } else { span });
        }
        out.push(Line(flags));
        match wave(m, COLS, &[]) {
            Some(w) => {
                wave_lines(&w, WAVE_ROWS, out, None);
                let secs = w.frames as f64 / w.rate.max(1) as f64;
                out.push(Line::plain(format!(
                    "{:.3}s  {} Hz  zoom {:.0}%",
                    secs * (p.end - p.start),
                    w.rate,
                    m.ui.sample.zoom[m.ui.sample.focus.min(2)]
                )));
            }
            None => {
                out.push(Line::default());
                out.push(Line(vec![Span::new(
                    "no sample on this pad: SAMPLE REC records one,",
                    Tone::Dim,
                )]));
                out.push(Line(vec![Span::new(
                    "SAMPLE SELECT picks one from the project",
                    Tone::Dim,
                )]));
            }
        }
        let pg = page(m);
        let mut row = Vec::new();
        for (k, shift) in slots(m) {
            let Some(prm) = (if shift { pg.shift[k] } else { pg.knobs[k] }) else {
                continue;
            };
            let sel = m.ui.sample.sel == (k, shift);
            let text = format!(
                "{}{} {} ",
                if shift { "^" } else { "" },
                prm.label(p),
                prm.display(m, p)
            );
            let span = Span::new(text, if sel { Tone::Black } else { Tone::Dim });
            row.push(if sel { span.on(Tone::Cyan) } else { span });
        }
        while out.len() < 9 {
            out.push(Line::default());
        }
        out.push(Line(row));
    }

    fn knob(&self, m: &EngineModel, k: usize, shift: bool) -> Option<Knob> {
        param(m, k, shift).map(|p| p.knob(m))
    }

    fn turn(&self, m: &mut EngineModel, k: usize, dir: i32, shift: bool) {
        if let Some(p) = param(m, k, shift) {
            m.ui.sample.sel = (k, shift);
            p.step(m, dir);
        }
    }

    fn set_knob(&self, m: &mut EngineModel, k: usize, v: f64, shift: bool) -> bool {
        let shift = shift && param(m, k, true).is_some();
        match param(m, k, shift) {
            Some(p) => {
                m.ui.sample.sel = (k, shift);
                p.set(m, v)
            }
            None => false,
        }
    }

    fn button(&self, m: &EngineModel, b: usize, shift: bool) -> Option<Button> {
        if shift {
            return match b {
                0 => Some(Button::new("LOOP LOCK", m.pad(m.sel).loop_lock)),
                1 => Some(Button::new("NORMALIZE", false)),
                _ => None,
            };
        }
        let current = page(m);
        let names: Vec<&str> = PAGES
            .iter()
            .filter(|p| p.button == b)
            .map(|p| p.name)
            .collect();
        let label = if current.button == b {
            current.name
        } else {
            names[0]
        };
        Some(Button::new(label, current.button == b))
    }

    fn press(&self, m: &mut EngineModel, b: usize, shift: bool) {
        if shift {
            match b {
                0 => {
                    let sel = m.sel;
                    m.edit_pad(sel, |p| {
                        p.loop_lock = !p.loop_lock;
                        if p.loop_lock {
                            p.loop_point = p.start;
                        }
                    });
                    let on = m.pad(sel).loop_lock;
                    m.say(format!(
                        "LOOP LOCK {}",
                        if on {
                            "on: the loop starts at Start"
                        } else {
                            "off"
                        }
                    ));
                }
                _ => normalize(m),
            }
            return;
        }
        let on: Vec<usize> = (0..PAGES.len()).filter(|&i| PAGES[i].button == b).collect();
        let at = on.iter().position(|&i| i == m.ui.sample.page);
        let next = match at {
            Some(i) => on[(i + 1) % on.len()],
            None => on[0],
        };
        m.ui.sample.page = next;
        m.ui.sample.sel = (0, false);
        if !slots(m).contains(&(0, false))
            && let Some(first) = slots(m).first()
        {
            m.ui.sample.sel = *first;
        }
        m.say(format!("{} page", PAGES[next].name));
    }

    fn encoder(&self, _m: &EngineModel) -> Option<&'static str> {
        Some("value")
    }

    fn turn_encoder(&self, m: &mut EngineModel, dir: i32, _shift: bool) {
        for _ in 0..dir.unsigned_abs() {
            adjust_selected(m, dir.signum());
        }
    }

    fn push(&self, m: &mut EngineModel, shift: bool) -> bool {
        let s = slots(m);
        if s.is_empty() {
            return false;
        }
        let at = s.iter().position(|x| *x == m.ui.sample.sel).unwrap_or(0) as i32;
        let next = s[(at + if shift { -1 } else { 1 }).rem_euclid(s.len() as i32) as usize];
        m.ui.sample.sel = next;
        m.ui.menus.knob_sel = next.0;
        if let Some(p) = param(m, next.0, next.1) {
            let k = p.knob(m);
            m.say(format!(
                "{}K{} {} {}",
                if next.1 { "SHIFT+" } else { "" },
                next.0 + 1,
                k.label,
                k.display
            ));
        }
        true
    }

    fn minus_plus(&self, m: &mut EngineModel, dir: i32) -> bool {
        adjust_selected(m, dir);
        true
    }

    fn data(&self, m: &EngineModel) -> ScreenData {
        let pg = page(m);
        let mut values = Vec::new();
        for shift in [false, true] {
            for k in 0..3 {
                if let Some(p) = param(m, k, shift) {
                    let knob = p.knob(m);
                    values.push(Value {
                        label: knob.label,
                        display: knob.display,
                        meter: knob.meter,
                        selected: m.ui.sample.sel == (k, shift),
                        shift,
                    });
                }
            }
        }
        ScreenData {
            page: pg.name.into(),
            wave: wave(m, 512, &[]),
            values,
            ..ScreenData::default()
        }
    }
}

/// Puts a new sample on `pad` with `patch`: written to the project's `samples/` when the
/// session has a folder it may write, else kept for this run only. Returns a note.
pub fn put_sample(
    m: &mut EngineModel,
    pad: usize,
    sample: Sample,
    name: &str,
    patch: &PadPatch,
) -> Result<String, String> {
    let writable = m
        .session
        .dir
        .clone()
        .filter(|d| project::lock_holder(d).is_none());
    m.undo_point();
    let id = match writable {
        Some(dir) => {
            let path = write_sample(&dir.join("samples"), name, &sample)
                .map_err(|e| format!("not written: {e}"))?;
            let file = path.file_name().unwrap_or_default().to_string_lossy();
            let library = format!("./samples/{file}");
            assign_sample(&mut m.session.project, pad, &library, patch)
        }
        None => {
            patch.apply(&mut m.session.project.pads[pad]);
            name.to_string()
        }
    };
    m.kit.samples.push(Arc::new(sample));
    m.kit.sample_names.push(id.clone());
    let idx = m.kit.samples.len() - 1;
    let mut params = m.session.project.pads[pad].params.clone();
    params.sample = Some(idx);
    m.kit.pads[pad] = params;
    m.session.dirty = true;
    m.flush();
    Ok(id)
}

fn sel_audio(m: &EngineModel) -> Option<Sample> {
    m.pad(m.sel)
        .sample
        .and_then(|i| m.kit.samples.get(i))
        .map(|s| (**s).clone())
}

/// SHIFT+PAD 13: keeps only Start..End of the selected pad's sample.
pub fn trim(m: &mut EngineModel) {
    let sel = m.sel;
    let Some(audio) = sel_audio(m) else {
        m.say(format!(
            "TRIM SAMPLE: pad {} has no sample",
            m.pad_label(sel)
        ));
        return;
    };
    let edit = trim_sample(&audio, m.pad(sel));
    let name = format!("{}-trim", m.sample_name(sel).unwrap_or("sample"));
    let frames = edit.sample.frames();
    match put_sample(m, sel, edit.sample, &name, &edit.pad) {
        Ok(id) => m.say(format!(
            "TRIM SAMPLE: pad {} is {id} ({frames} frames)",
            m.pad_label(sel)
        )),
        Err(e) => m.say(format!("TRIM SAMPLE {e}")),
    }
}

fn normalize(m: &mut EngineModel) {
    let sel = m.sel;
    let Some(audio) = sel_audio(m) else {
        m.say(format!("NORMALIZE: pad {} has no sample", m.pad_label(sel)));
        return;
    };
    let edit = normalize_sample(&audio, m.pad(sel));
    let name = format!("{}-norm", m.sample_name(sel).unwrap_or("sample"));
    match put_sample(m, sel, edit.sample, &name, &edit.pad) {
        Ok(id) => m.say(format!("NORMALIZE: pad {} is {id}", m.pad_label(sel))),
        Err(e) => m.say(format!("NORMALIZE {e}")),
    }
}

/// SHIFT+SAMPLE SELECT: the selected pad's sample as a new file in the project.
pub fn save_sample(m: &mut EngineModel) {
    let sel = m.sel;
    let Some(audio) = sel_audio(m) else {
        m.say(format!(
            "SAVE SAMPLE: pad {} has no sample",
            m.pad_label(sel)
        ));
        return;
    };
    let Some(dir) = m.session.dir.clone() else {
        m.say("SAVE SAMPLE needs a project folder (--project DIR)");
        return;
    };
    let name = m.sample_name(sel).unwrap_or("sample").to_string();
    match write_sample(&dir.join("samples"), &name, &audio) {
        Ok(path) => m.say(format!(
            "SAVE SAMPLE: {}",
            path.file_name().unwrap_or_default().to_string_lossy()
        )),
        Err(e) => m.say(format!("SAVE SAMPLE failed: {e}")),
    }
}
