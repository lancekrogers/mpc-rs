//! Chop: the selected pad is cut into slices between Start and End and the pads play them.
//! Pads also pick the slice K1/K2 edit; K3 the chop type (Threshold, Regions 4/8/16, Manual),
//! SHIFT+K3 the threshold, SHIFT+K1/K2 zoom. SHIFT+B1 extracts the slice to a new pad,
//! SHIFT+B2 splits it, SHIFT+B3 merges it with the one before. In Manual, PAD 1 starts the
//! sample and the other pads drop slice points as it plays. Slice edits are not undoable.

use mpc_audio::Command;
use mpc_core::chop::{
    MAX_SLICES, add_slice_point, chop_mark_point, edited_chop, merge_slice, move_end, move_start,
    rechop, remove_slice as cut, set_slice_end, set_slice_start, slice_bounds, slice_for_pad,
    split_slice,
};
use mpc_core::project::{Chop, ChopType};
use mpc_core::sample_edit::extract_slice;
use mpc_core::{PAD_COUNT, PADS};

use super::EngineModel;
use super::sample::{put_sample, wave, wave_lines};
use super::screen::{Button, Knob, PadUse, Screen};
use super::view::COLS;
use crate::panel::data::{ScreenData, Value};
use crate::panel::model::{Line, PadLook, Span, Tone};

const TYPES: [ChopType; 5] = [
    ChopType::Threshold,
    ChopType::Regions4,
    ChopType::Regions8,
    ChopType::Regions16,
    ChopType::Manual,
];

#[derive(Debug, Default)]
pub struct ChopUi {
    pub source: usize,
    pub slice: usize,
    /// Manual: when PAD 1 started the sample (model seconds).
    pub marking: Option<f64>,
}

fn type_name(t: ChopType) -> &'static str {
    match t {
        ChopType::Threshold => "THRESHOLD",
        ChopType::Regions4 => "REGIONS 4",
        ChopType::Regions8 => "REGIONS 8",
        ChopType::Regions16 => "REGIONS 16",
        ChopType::Manual => "MANUAL",
    }
}

fn chop(m: &EngineModel) -> &Chop {
    &m.session.project.pads[m.ui.chop.source].chop
}

fn points(m: &EngineModel) -> Vec<f64> {
    chop(m).points.clone()
}

fn set_chop(m: &mut EngineModel, c: Chop) {
    let src = m.ui.chop.source;
    m.session.project.pads[src].chop = c;
    m.session.dirty = true;
    let n = m.session.project.pads[src].chop.points.len();
    m.ui.chop.slice = m.ui.chop.slice.min(n.saturating_sub(1));
    m.flush();
}

fn set_points(m: &mut EngineModel, p: &[f64]) {
    let c = edited_chop(chop(m), p);
    set_chop(m, c);
}

fn rechop_as(m: &mut EngineModel, kind: ChopType, threshold: f64) {
    let src = m.ui.chop.source;
    let pad = m.pad(src).clone();
    let Some(audio) = pad.sample.and_then(|i| m.kit.samples.get(i)).cloned() else {
        return;
    };
    let mut c = rechop(chop(m), &audio, pad.start, pad.end, kind, threshold);
    if kind == ChopType::Manual && c.points.is_empty() {
        c.points = vec![0.0];
    }
    c.on = true;
    set_chop(m, c);
}

fn slices(m: &EngineModel) -> usize {
    points(m).len().max(1)
}

/// ERASE held + pad: that pad's slice goes into its neighbour.
pub fn remove_slice(m: &mut EngineModel, local: usize) {
    let p = points(m);
    let Some(i) = slice_for_pad(&p, local) else {
        m.say(format!("pad {} has no slice", local + 1));
        return;
    };
    set_points(m, &cut(&p, i));
    m.say(format!("slice {} erased, {} left", i + 1, slices(m)));
}

fn step_point(m: &EngineModel) -> f64 {
    let frames = m.sel_frames().max(1) as f64;
    let p = m.pad(m.ui.chop.source);
    let span = ((p.end - p.start) * frames).max(1.0);
    (span / 500.0).max(1.0) / span
}

fn move_edge(m: &mut EngineModel, end: bool, dir: i32) {
    let p = points(m);
    let i = m.ui.chop.slice.min(p.len().saturating_sub(1));
    let (a, b) = slice_bounds(&p, i);
    let d = dir as f64 * step_point(m);
    let src = m.ui.chop.source;
    let last = i + 1 >= p.len();
    if !end && i == 0 {
        let mut pad = m.pad(src).clone();
        let span = pad.end - pad.start;
        let to = pad.start + d * span;
        let next = move_start(&mut pad, &p, to);
        m.edit_pad(src, |q| *q = pad);
        set_points(m, &next);
    } else if end && last {
        let mut pad = m.pad(src).clone();
        let span = pad.end - pad.start;
        let to = pad.end + d * span;
        let next = move_end(&mut pad, &p, to);
        m.edit_pad(src, |q| *q = pad);
        set_points(m, &next);
    } else if end {
        set_points(m, &set_slice_end(&p, i, b + d));
    } else {
        set_points(m, &set_slice_start(&p, i, a + d));
    }
}

fn shift_button(m: &mut EngineModel, b: usize) {
    let p = points(m);
    let i = m.ui.chop.slice.min(p.len().saturating_sub(1));
    match b {
        0 => extract(m, i),
        1 => {
            if p.len() >= MAX_SLICES {
                m.say("16 slices already");
                return;
            }
            set_points(m, &split_slice(&p, i));
            m.say(format!("slice {} split: {} slices", i + 1, slices(m)));
        }
        _ => {
            if i == 0 {
                m.say("slice 1 has none before it");
                return;
            }
            set_points(m, &merge_slice(&p, i));
            m.ui.chop.slice = i - 1;
            m.say(format!("slice {} merged: {} slices", i + 1, slices(m)));
        }
    }
}

fn extract(m: &mut EngineModel, i: usize) {
    let src = m.ui.chop.source;
    let pad = m.pad(src).clone();
    let Some(audio) = pad.sample.and_then(|s| m.kit.samples.get(s)).cloned() else {
        return;
    };
    let Some(free) = (0..PAD_COUNT).find(|&p| m.kit.pads[p].sample.is_none()) else {
        m.say("EXTRACT: no free pad");
        return;
    };
    let edit = extract_slice(&audio, &pad, &points(m), i);
    let name = format!("{}-s{}", m.sample_name(src).unwrap_or("slice"), i + 1);
    match put_sample(m, free, edit.sample, &name, &edit.pad) {
        Ok(_) => m.say(format!(
            "slice {} extracted to pad {}",
            i + 1,
            m.pad_label(free)
        )),
        Err(e) => m.say(format!("EXTRACT {e}")),
    }
}

pub struct ChopScreen;
pub static CHOP: ChopScreen = ChopScreen;

impl Screen for ChopScreen {
    fn title(&self, m: &EngineModel) -> String {
        let src = m.ui.chop.source;
        format!(
            "CHOP {} {}  {}/{}",
            m.pad_label(src),
            m.sample_name(src).unwrap_or("(empty)"),
            m.ui.chop.slice + 1,
            slices(m)
        )
    }

    fn body(&self, m: &EngineModel, out: &mut Vec<Line>) {
        let c = chop(m);
        out.push(Line(vec![
            Span::new(type_name(c.kind), Tone::Cyan).bold(),
            Span::new(format!("  threshold {:.0}%", c.threshold), Tone::Text),
        ]));
        let Some(mut w) = wave(m, COLS, &c.points) else {
            out.push(Line(vec![Span::new(
                "no sample on this pad: nothing to chop",
                Tone::Dim,
            )]));
            return;
        };
        w.selected_slice = Some(m.ui.chop.slice);
        wave_lines(&w, 5, out, Some(m.ui.chop.slice));
        out.push(Line(vec![Span::new(
            if c.kind == ChopType::Manual {
                "PAD 1 plays, other pads drop slice points"
            } else {
                "pads play slices; ERASE + pad removes one"
            },
            Tone::Dim,
        )]));
    }

    fn knob(&self, m: &EngineModel, k: usize, shift: bool) -> Option<Knob> {
        let p = points(m);
        let i = m.ui.chop.slice.min(p.len().saturating_sub(1));
        let (a, b) = slice_bounds(&p, i);
        let c = chop(m);
        Some(match (k, shift) {
            (0, false) => Knob::new("START", format!("{:.1}%", a * 100.0), a),
            (1, false) => Knob::new("END", format!("{:.1}%", b * 100.0), b),
            (2, false) => Knob::new(
                "TYPE",
                type_name(c.kind),
                TYPES.iter().position(|t| *t == c.kind).unwrap_or(0) as f64 / 4.0,
            ),
            (z, true) if z < 2 => {
                let v = m.ui.sample.zoom[z];
                Knob::new(
                    if z == 0 { "ZOOM:START" } else { "ZOOM:END" },
                    format!("{v:.0}%"),
                    v / 100.0,
                )
            }
            _ => Knob::new(
                "THRESHOLD",
                format!("{:.0}%", c.threshold),
                c.threshold / 100.0,
            ),
        })
    }

    fn turn(&self, m: &mut EngineModel, k: usize, dir: i32, shift: bool) {
        if m.sel_frames() == 0 {
            m.say("no sample on this pad");
            return;
        }
        match (k, shift) {
            (0, false) => move_edge(m, false, dir),
            (1, false) => move_edge(m, true, dir),
            (2, false) => {
                let at = TYPES.iter().position(|t| *t == chop(m).kind).unwrap_or(0) as i32;
                let kind = TYPES[(at + dir).clamp(0, 4) as usize];
                let th = chop(m).threshold;
                rechop_as(m, kind, th);
                m.say(format!("{}: {} slices", type_name(kind), slices(m)));
            }
            (z, true) if z < 2 => {
                m.ui.sample.zoom[z] = (m.ui.sample.zoom[z] + dir as f64 * 2.0).clamp(0.0, 100.0);
                m.ui.sample.focus = z;
            }
            _ => {
                let th = (chop(m).threshold + dir as f64).clamp(0.0, 100.0);
                rechop_as(m, ChopType::Threshold, th);
                m.say(format!("threshold {th:.0}%: {} slices", slices(m)));
            }
        }
    }

    fn button(&self, _m: &EngineModel, b: usize, shift: bool) -> Option<Button> {
        shift.then(|| Button::new(["EXTRACT", "SPLIT", "MERGE"][b], false))
    }

    fn press(&self, m: &mut EngineModel, b: usize, _shift: bool) {
        shift_button(m, b);
    }

    fn pad(&self, m: &mut EngineModel, local: usize, velocity: u8) -> PadUse {
        let src = m.ui.chop.source;
        if m.kit.pads[src].sample.is_none() {
            return PadUse::Play;
        }
        let p = points(m);
        if chop(m).kind == ChopType::Manual
            && local > 0
            && let Some(started) = m.ui.chop.marking
        {
            let rate = m.kit.pads[src]
                .sample
                .and_then(|i| m.kit.samples.get(i))
                .map_or(1.0, |s| s.rate as f64 / m.rate as f64);
            let elapsed = (m.now - started) * m.rate as f64;
            match chop_mark_point(m.pad(src), m.sel_frames(), rate, elapsed) {
                Some(at) if p.len() < MAX_SLICES => {
                    set_points(m, &add_slice_point(&p, at));
                    m.say(format!("slice point {}", slices(m)));
                }
                _ => m.say("past the end: PAD 1 starts again"),
            }
            return PadUse::Used;
        }
        let slice = slice_for_pad(&p, local);
        if let Some(s) = slice {
            m.ui.chop.slice = s;
        }
        if chop(m).kind == ChopType::Manual && local == 0 {
            m.ui.chop.marking = Some(m.now);
        }
        m.send([Command::HitSlice {
            pad: src as u8,
            velocity,
            slice: slice.map(|s| s as u8),
        }]);
        m.flash[m.bank * PADS + local] = m.now;
        PadUse::Held
    }

    fn pad_up(&self, m: &mut EngineModel, _pad: usize) {
        let src = m.ui.chop.source as u8;
        m.send([Command::Release { pad: src }]);
    }

    fn pad_look(&self, m: &EngineModel, local: usize) -> Option<PadLook> {
        let p = points(m);
        let slice = slice_for_pad(&p, local);
        let age = m.now - m.flash[m.bank * PADS + local];
        Some(PadLook {
            name: slice.map_or(String::new(), |s| format!("SLICE {}", s + 1)),
            color: Tone::Cyan,
            lit: slice.is_some(),
            flash: if (0.0..super::FLASH).contains(&age) {
                0.9
            } else {
                0.0
            },
            selected: slice == Some(m.ui.chop.slice),
            muted: false,
            tags: String::new(),
        })
    }

    fn data(&self, m: &EngineModel) -> ScreenData {
        let c = chop(m);
        let mut w = wave(m, 512, &c.points);
        if let Some(w) = w.as_mut() {
            w.selected_slice = Some(m.ui.chop.slice);
        }
        let values = (0..3)
            .flat_map(|k| [(k, false), (k, true)])
            .filter_map(|(k, s)| {
                self.knob(m, k, s).map(|knob| Value {
                    label: knob.label,
                    display: knob.display,
                    meter: knob.meter,
                    selected: false,
                    shift: s,
                })
            })
            .collect();
        ScreenData {
            page: type_name(c.kind).into(),
            wave: w,
            values,
            ..ScreenData::default()
        }
    }

    fn enter(&self, m: &mut EngineModel) {
        m.ui.chop.source = m.sel;
        m.ui.chop.slice = 0;
        m.ui.chop.marking = None;
        if chop(m).points.is_empty() {
            let th = chop(m).threshold;
            let kind = chop(m).kind;
            rechop_as(m, kind, th);
        } else if !chop(m).on {
            let mut c = chop(m).clone();
            c.on = true;
            set_chop(m, c);
        }
    }
}
