//! Sequence Mode with its pad lanes, and Step Edit.

use egui::{Align2, Color32, Rect, Stroke, StrokeKind, pos2, vec2};

use super::common::{self, Ctx, PARAM_ROWS};
use super::data::{Lane, SequenceScreen, StepEditScreen, Transport};
use super::icons::Icon;
use super::lists::{self, scroll_top};
use super::theme::{Ink, Metrics};

/// Bar and beat lines across a sequence: fraction of its length and whether it starts a bar.
pub fn grid_lines(bars: u32, beats_per_bar: u32) -> Vec<(f32, bool)> {
    let beats = bars.max(1) * beats_per_bar.max(1);
    (0..beats)
        .map(|b| (b as f32 / beats as f32, b % beats_per_bar.max(1) == 0))
        .collect()
}

/// Where `tick` falls across `width`, or None past the sequence's end.
pub fn tick_x(tick: u32, length: u32, width: f32) -> Option<f32> {
    (length > 0 && tick < length).then(|| tick as f32 / length as f32 * width)
}

/// Lanes that fit `rows` rows below a ruler, keeping the last row for "+n more".
pub fn lanes_shown(lanes: usize, rows: usize) -> usize {
    if lanes <= rows {
        lanes
    } else {
        rows.saturating_sub(1)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SeqLayout {
    pub info: Rect,
    pub header: Rect,
    pub name: Rect,
    pub sig: Rect,
    pub position: Rect,
    pub params: Rect,
    pub lanes: Option<Rect>,
}

/// The device's page sits in a 4:3 column; a wider display gives the rest to the pad lanes.
pub fn seq_layout(m: &Metrics) -> SeqLayout {
    let f = common::frame(m, 1.3, PARAM_ROWS);
    let r = m.rect;
    let info_w = (r.height() * 4.0 / 3.0).min(r.width());
    let lanes_w = r.width() - info_w;
    let side = lanes_w >= m.row * 8.0;
    let info_right = if side { r.left() + info_w } else { r.right() };
    let col = |rr: Rect| Rect::from_min_max(rr.min, pos2(info_right, rr.bottom()));
    let header = col(f.header);
    let params = col(f.params);
    let body = col(f.body);
    let name_h = m.row * 1.4;
    let sig_h = m.row * 1.2;
    let pos_h = (m.row * 2.0)
        .min(body.height() - name_h - sig_h)
        .max(m.row * 1.2);
    let name = Rect::from_min_size(body.min, vec2(body.width(), name_h));
    let sig = Rect::from_min_size(name.left_bottom(), vec2(body.width(), sig_h));
    let spare = body.height() - name_h - sig_h - pos_h;
    let lanes_below = !side && spare >= m.row * 3.0;
    let pos_top = if lanes_below {
        sig.bottom() + m.px * 2.0
    } else {
        sig.bottom() + (spare / 2.0).max(0.0)
    };
    let position = Rect::from_min_size(pos2(body.left(), pos_top), vec2(body.width(), pos_h))
        .shrink2(vec2(m.pad, 0.0));
    let lanes = if side {
        Some(Rect::from_min_max(
            pos2(info_right + m.pad, f.header.top()),
            pos2(r.right() - m.pad * 0.5, r.bottom() - m.pad * 0.5),
        ))
    } else if lanes_below {
        Some(Rect::from_min_max(
            pos2(body.left() + m.pad, position.bottom() + m.pad),
            pos2(body.right() - m.pad, body.bottom() - m.px * 2.0),
        ))
    } else {
        None
    };
    SeqLayout {
        info: Rect::from_min_max(r.min, pos2(info_right, r.bottom())),
        header,
        name,
        sig,
        position,
        params,
        lanes,
    }
}

/// "90" big and "00" small and raised, from the left edge at `x`; returns where it ends.
fn bpm(c: &Ctx, r: Rect, bpm: f64, size: f32) -> f32 {
    let whole = bpm.trunc() as i64;
    let frac = ((bpm - bpm.trunc()) * 100.0).round() as i64 % 100;
    let a = c.text(
        pos2(r.left() + c.m.pad, r.center().y),
        Align2::LEFT_CENTER,
        &whole.to_string(),
        size,
        c.t.text,
    );
    c.text(
        pos2(a.right() + c.m.px, a.top() + size * 0.1),
        Align2::LEFT_TOP,
        &format!("{frac:02}"),
        size * 0.55,
        c.t.text,
    )
    .right()
}

fn position_text(pos: (u32, u32, u32)) -> (String, String) {
    (
        format!("{:03} . {:02}", pos.0, pos.1),
        format!("{:03}", pos.2),
    )
}

pub fn draw_seq(c: &Ctx, s: &SequenceScreen) {
    let l = seq_layout(&c.m);
    common::status(c, &s.status);
    let big = c.m.font * 1.45;
    let end = bpm(c, l.header, s.bpm, big);
    let quant = rec_quant(c, l.header, s.rec_quant);
    let size = c.m.font * 0.9;
    let room = quant.left() - end - c.m.pad * 2.0;
    let mut mode = format!("BPM: {}", s.bpm_mode);
    if c.width_of(&mode, size) + c.m.pad * 2.0 > room {
        mode = s.bpm_mode.clone();
    }
    let bw = c.width_of(&mode, size) + c.m.pad * 2.0;
    let br = Rect::from_center_size(
        pos2(quant.left() - c.m.pad - bw / 2.0, l.header.center().y),
        vec2(bw, c.m.row * 0.86),
    );
    c.outline(br, c.m.px * 2.0, c.t.text);
    c.label(br, Align2::CENTER_CENTER, &mode, size, c.t.text);
    c.label(
        l.name.shrink2(vec2(c.m.pad, 0.0)),
        Align2::LEFT_CENTER,
        &s.name,
        big,
        c.t.accent,
    );
    if let Some(q) = &s.queued {
        c.label(
            l.name.shrink2(vec2(c.m.pad, 0.0)),
            Align2::RIGHT_CENTER,
            q,
            c.m.font * 0.9,
            c.t.green,
        );
    }
    let sig = common::thirds(l.sig);
    c.label(
        sig[0].shrink2(vec2(c.m.pad, 0.0)),
        Align2::LEFT_CENTER,
        &s.time_sig,
        c.m.font * 1.25,
        c.t.accent,
    );
    let is = l.sig.height() * 0.7;
    let met_on = s.metronome != "Off";
    let mcol = if met_on { c.t.text } else { c.t.faint };
    let mw = is + c.m.pad * 0.5 + c.width_of(&s.metronome, c.m.font);
    let mx = sig[1].center().x - mw / 2.0;
    c.icon(
        Rect::from_min_size(pos2(mx, l.sig.center().y - is / 2.0), vec2(is, is)),
        Icon::Metronome,
        mcol,
    );
    c.text(
        pos2(mx + is + c.m.pad * 0.5, l.sig.center().y),
        Align2::LEFT_CENTER,
        &s.metronome,
        c.m.font,
        mcol,
    );
    count_in(c, sig[2].shrink2(vec2(c.m.pad, 0.0)), s);
    position_box(c, l.position, s);
    common::params(c, l.params, &s.params);
    if let Some(mut lr) = l.lanes {
        if s.status.battery.is_some() {
            lr.min.y += c.m.row * 0.6;
        }
        lanes(c, lr, s);
    }
}

/// The boxed "Rec Quant" at the right of `header`, "Rec" red when on; returns the box.
fn rec_quant(c: &Ctx, header: Rect, on: bool) -> Rect {
    let size = c.m.font * 0.9;
    let label = "Rec Quant";
    let bw = c.width_of(label, size) + c.m.pad * 2.0;
    let br = Rect::from_min_size(
        pos2(
            header.right() - bw - c.m.pad * 0.5,
            header.center().y - c.m.row * 0.43,
        ),
        vec2(bw, c.m.row * 0.86),
    );
    c.outline(br, c.m.px * 2.0, c.t.text);
    let rec_w = c.width_of("Rec ", size);
    let x = br.left() + c.m.pad;
    c.text(
        pos2(x, br.center().y),
        Align2::LEFT_CENTER,
        "Rec",
        size,
        if on { c.t.red } else { c.t.dim },
    );
    c.text(
        pos2(x + rec_w, br.center().y),
        Align2::LEFT_CENTER,
        "Quant",
        size,
        c.t.text,
    );
    br
}

/// "1234", red when the count-in is on; the beat being counted is drawn large.
fn count_in(c: &Ctx, r: Rect, s: &SequenceScreen) {
    let col = if s.count_in { c.t.red } else { c.t.faint };
    let beat = match s.transport {
        Transport::CountIn { beat, .. } => Some(beat),
        _ => None,
    };
    let small = c.m.font * 0.95;
    let large = c.m.font * 1.5;
    let mut x = r.right();
    for d in (1..=4u8).rev() {
        let size = if beat == Some(d) || (beat.is_none() && d == 4) {
            large
        } else {
            small
        };
        let rr = c.text(
            pos2(x, r.center().y + large * 0.3),
            Align2::RIGHT_BOTTOM,
            &d.to_string(),
            size,
            col,
        );
        x = rr.left();
    }
}

fn position_box(c: &Ctx, r: Rect, s: &SequenceScreen) {
    let (fill, edge) = match s.transport {
        Transport::Recording => (c.t.transport[3], c.t.red),
        Transport::Armed | Transport::CountIn { .. } => (c.t.transport[2], c.t.amber),
        Transport::Playing => (c.t.transport[1], c.t.green),
        Transport::Stopped => (c.t.transport[0], c.t.line),
    };
    c.p.rect(
        r,
        c.m.px * 4.0,
        fill,
        Stroke::new(c.m.line(1.0), edge),
        StrokeKind::Inside,
    );
    let is = r.height() * 0.4;
    let icon = match s.transport {
        Transport::Stopped => Icon::Stop,
        Transport::Playing => Icon::Play,
        _ => Icon::Record,
    };
    let icol = match s.transport {
        Transport::Recording | Transport::Armed => c.t.red,
        Transport::CountIn { .. } => c.t.amber,
        _ => c.t.text,
    };
    let ir = Rect::from_min_size(
        pos2(r.left() + c.m.pad * 1.5, r.center().y - is / 2.0),
        vec2(is, is),
    );
    c.icon(ir, icon, icol);
    let (main, tick) = position_text(s.position);
    let size = (r.height() * 0.5).min(c.m.font * 1.6);
    let text_r = Rect::from_min_max(
        pos2(ir.right() + c.m.pad, r.top()),
        pos2(r.right() - c.m.pad, r.bottom()),
    );
    let tick_w = c.width_of(&tick, size * 0.6);
    c.label(
        Rect::from_min_max(
            text_r.min,
            pos2(text_r.right() - tick_w - c.m.pad, text_r.bottom()),
        ),
        Align2::CENTER_CENTER,
        &main,
        size,
        c.t.text,
    );
    c.text(
        pos2(text_r.right(), r.center().y + size * 0.25),
        Align2::RIGHT_CENTER,
        &tick,
        size * 0.6,
        c.t.text,
    );
}

fn lanes(c: &Ctx, r: Rect, s: &SequenceScreen) {
    let length = s.bars.max(1) * s.ticks_per_bar.max(1);
    let label_w = c.width_of("A00", c.m.font * 0.85) + c.m.pad;
    let ruler_h = c.m.row * 0.9;
    let grid = Rect::from_min_max(pos2(r.left() + label_w, r.top() + ruler_h), r.max);
    if s.lanes.is_empty() {
        c.label(
            grid,
            Align2::CENTER_CENTER,
            "No notes yet",
            c.m.font * 0.9,
            c.t.faint,
        );
        return;
    }
    let lane_h = (grid.height() / s.lanes.len() as f32).clamp(c.m.row * 0.8, c.m.row * 1.3);
    let rows = lists::visible_rows(grid.height(), lane_h);
    let shown = lanes_shown(s.lanes.len(), rows);
    for (frac, is_bar) in grid_lines(s.bars, s.beats_per_bar) {
        let x = grid.left() + frac * grid.width();
        let (col, top) = if is_bar {
            (c.t.faint, r.top() + ruler_h * 0.6)
        } else {
            (c.t.line, grid.top())
        };
        c.vline(x, top, grid.top() + lane_h * shown as f32, c.m.px, col);
    }
    let bar_w = grid.width() / s.bars.max(1) as f32;
    let every = ((c.width_of("000", c.m.font * 0.8) / bar_w).ceil() as u32).max(1);
    for b in (0..s.bars).step_by(every as usize) {
        let x = grid.left() + b as f32 * bar_w + c.m.px * 3.0;
        if x + c.width_of(&(b + 1).to_string(), c.m.font * 0.8) > r.right() {
            break;
        }
        c.text(
            pos2(x, r.top()),
            Align2::LEFT_TOP,
            &(b + 1).to_string(),
            c.m.font * 0.8,
            c.t.dim,
        );
    }
    let step = grid.width() / (length as f32 / (s.ticks_per_bar.max(1) as f32 / 16.0));
    let note_w = (step * 0.6).clamp(c.m.px * 2.0, c.m.row * 0.4);
    for (i, lane) in s.lanes.iter().take(shown).enumerate() {
        let lr = Rect::from_min_size(
            pos2(grid.left(), grid.top() + i as f32 * lane_h),
            vec2(grid.width(), lane_h),
        );
        draw_lane(c, lr, lane, length, note_w);
        let tr = Rect::from_min_max(
            pos2(r.left(), lr.top()),
            pos2(grid.left() - c.m.pad * 0.5, lr.bottom()),
        );
        c.label(
            tr,
            Align2::LEFT_CENTER,
            &lane.label,
            c.m.font * 0.85,
            c.ink(lane.ink),
        );
    }
    if shown < s.lanes.len() {
        let y = grid.top() + shown as f32 * lane_h;
        let mr = Rect::from_min_size(pos2(r.left(), y), vec2(r.width(), lane_h));
        let more = format!("+{} more", s.lanes.len() - shown);
        c.label(mr, Align2::LEFT_CENTER, &more, c.m.font * 0.85, c.t.dim);
    }
    if let Some(tick) = s.playhead_tick
        && let Some(x) = tick_x(tick % length, length, grid.width())
    {
        let col = if s.transport == Transport::Recording {
            c.t.red
        } else {
            c.t.green
        };
        c.vline(
            grid.left() + x,
            r.top() + ruler_h * 0.6,
            grid.top() + lane_h * shown as f32,
            c.m.line(1.5),
            col,
        );
    }
}

fn draw_lane(c: &Ctx, r: Rect, lane: &Lane, length: u32, note_w: f32) {
    c.hline(r.left(), r.right(), r.bottom() - c.m.px, c.m.px, c.t.line);
    let col = c.ink(lane.ink);
    let inner = r.shrink2(vec2(0.0, r.height() * 0.12));
    for n in &lane.notes {
        let Some(x) = tick_x(n.tick, length, r.width()) else {
            continue;
        };
        let v = f32::from(n.velocity.min(127)) / 127.0;
        let h = (inner.height() * (0.25 + 0.75 * v)).max(c.m.px * 2.0);
        let nr = Rect::from_min_size(
            pos2(c.m.snap(r.left() + x), inner.bottom() - h),
            vec2(note_w, h),
        );
        c.fill(nr, col.gamma_multiply(0.45 + 0.55 * v));
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StepLayout {
    pub header: Rect,
    pub title: Rect,
    pub rows: Rect,
    pub row_h: f32,
    pub visible: usize,
    pub params: Rect,
}

pub fn step_layout(m: &Metrics) -> StepLayout {
    let f = common::frame(m, 1.2, PARAM_ROWS);
    let title = Rect::from_min_size(f.body.min, vec2(f.body.width(), m.row * 1.5));
    let rows = Rect::from_min_max(pos2(f.body.left(), title.bottom()), f.body.max);
    let row_h = m.row * 1.1;
    StepLayout {
        header: f.header,
        title,
        rows,
        row_h,
        visible: lists::visible_rows(rows.height(), row_h),
        params: f.params,
    }
}

pub fn draw_step(c: &Ctx, s: &StepEditScreen) {
    let l = step_layout(&c.m);
    common::status(c, &s.status);
    let thirds = common::thirds(l.header);
    bpm(c, thirds[0], s.bpm, c.m.font * 1.3);
    c.label(
        thirds[2].shrink2(vec2(c.m.pad, 0.0)),
        Align2::RIGHT_CENTER,
        "Erase",
        c.m.font * 0.9,
        c.t.red,
    );
    let big = c.m.font * 1.5;
    let tr = l.title.shrink2(vec2(c.m.pad, 0.0));
    let name_r = c.text(
        pos2(tr.left(), tr.center().y),
        Align2::LEFT_CENTER,
        &s.name,
        big,
        c.t.dim,
    );
    let (main, tick) = position_text(s.position);
    let tick_w = c.width_of(&tick, c.m.font);
    let pr = Rect::from_min_max(
        pos2(name_r.right() + c.m.pad, tr.top()),
        pos2(tr.right() - tick_w - c.m.pad, tr.bottom()),
    );
    c.label(pr, Align2::RIGHT_CENTER, &main, big, c.t.text);
    c.text(
        pos2(tr.right(), tr.center().y + big * 0.2),
        Align2::RIGHT_CENTER,
        &tick,
        c.m.font,
        c.t.text,
    );
    let top = match s.selected {
        Some(sel) => scroll_top(sel, s.events.len(), l.visible, s.top),
        None => s.top,
    };
    let size = c.m.font * 0.85;
    for (i, e) in s.events.iter().enumerate().skip(top).take(l.visible) {
        let y = l.rows.top() + (i - top) as f32 * l.row_h;
        let rr = Rect::from_min_size(pos2(l.rows.left(), y), vec2(l.rows.width(), l.row_h));
        if Some(i) == s.selected {
            c.fill(rr.shrink2(vec2(0.0, c.m.px)), c.t.select);
        }
        let cols = common::thirds(rr.shrink2(vec2(c.m.pad * 2.0, 0.0)));
        c.label(
            cols[0],
            Align2::LEFT_CENTER,
            &format!("Pad {}", e.pad),
            size,
            c.t.accent,
        );
        c.label(cols[1], Align2::CENTER_CENTER, &e.time, size, c.t.text);
        c.label(
            cols[2],
            Align2::RIGHT_CENTER,
            &e.velocity.to_string(),
            size,
            c.ink(Ink::Red),
        );
    }
    if s.events.is_empty() {
        c.label(
            l.rows,
            Align2::CENTER_CENTER,
            "No events on this step",
            c.m.font * 0.9,
            c.t.dim,
        );
    }
    common::params(c, l.params, &s.params);
}
