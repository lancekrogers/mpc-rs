//! Sixteen cells laid out as the pads: Pad FX, Flex Beat, Time Correct, mutes and 16 Levels.

use egui::{Align2, Rect, Shape, Stroke, pos2, vec2};

use super::common::{self, Ctx, PARAM_ROWS};
use super::data::{Cell, CellState, GridScreen};
use super::theme::Metrics;

/// Row and column of pad `i` (0 = pad 1) with pad 13 at the top left, as on the panel.
pub fn cell_at(i: usize) -> (usize, usize) {
    (3 - (i / 4) % 4, i % 4)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GridLayout {
    pub header: Rect,
    pub cells: [Rect; 16],
    pub params: Rect,
}

pub fn grid_layout(m: &Metrics, params: bool) -> GridLayout {
    let f = common::frame(m, 1.25, if params { PARAM_ROWS } else { 0.0 });
    let body = f.body.shrink2(vec2(m.pad * 0.5, m.px * 2.0));
    let gap = (m.px * 3.0).max(m.row * 0.12);
    let cw = (body.width() - gap * 3.0) / 4.0;
    let ch = (body.height() - gap * 3.0) / 4.0;
    let cells = std::array::from_fn(|i| {
        let (row, col) = cell_at(i);
        Rect::from_min_size(
            pos2(
                body.left() + col as f32 * (cw + gap),
                body.top() + row as f32 * (ch + gap),
            ),
            vec2(cw, ch),
        )
    });
    GridLayout {
        header: f.header,
        cells,
        params: f.params,
    }
}

pub fn draw(c: &Ctx, s: &GridScreen) {
    let l = grid_layout(&c.m, s.params.is_some() || s.big.is_some());
    common::status(c, &s.status);
    common::buttons(c, l.header, &s.buttons);
    for (r, cell) in l.cells.iter().zip(&s.cells) {
        draw_cell(c, *r, cell);
    }
    if let Some(p) = &s.params {
        common::params(c, l.params, p);
    }
    if let Some(big) = &s.big {
        let cell = common::knob_cells(l.params, &c.m)[0];
        c.fill(cell, c.t.bg);
        c.label(
            cell.shrink2(vec2(c.m.pad, 0.0)),
            Align2::LEFT_CENTER,
            big,
            c.m.font * 1.4,
            c.t.text,
        );
    }
}

fn draw_cell(c: &Ctx, r: Rect, cell: &Cell) {
    let ink = c.ink(cell.ink);
    let (bg, fg) = match cell.state {
        CellState::Off => (c.t.cell, ink),
        CellState::On => (c.t.cell_on, c.t.text),
        CellState::Selected => (c.t.cell, ink),
        CellState::Muted => (c.t.red.gamma_multiply(0.35), c.t.red),
    };
    c.p.rect_filled(r, c.m.px * 2.0, bg);
    if cell.state == CellState::Selected {
        c.outline(r, c.m.px * 2.0, ink);
    }
    let bar_w = c.m.line(2.5);
    let mut inner = r.shrink2(vec2(c.m.pad * 0.4, r.height() * 0.12));
    if cell.level.is_some() {
        inner.min.x += bar_w + c.m.px * 2.0;
    }
    if let Some(g) = &cell.glyph {
        if g.len() >= 2 {
            let n = (g.len() - 1) as f32;
            let pts: Vec<_> = g
                .iter()
                .enumerate()
                .map(|(i, v)| {
                    pos2(
                        inner.left() + inner.width() * i as f32 / n,
                        inner.bottom() - v.clamp(0.0, 1.0) * inner.height(),
                    )
                })
                .collect();
            c.p.add(Shape::line(pts, Stroke::new(c.m.line(1.5), fg)));
        }
    } else {
        let size = (c.m.font * 0.8).min(r.height() * 0.55);
        c.label(inner, Align2::CENTER_CENTER, &cell.label, size, fg);
    }
    if let Some(level) = cell.level {
        let track = r.shrink(c.m.px * 3.0);
        let h = track.height() * level.clamp(0.0, 1.0);
        let br = Rect::from_min_max(
            pos2(track.left(), track.bottom() - h),
            pos2(track.left() + bar_w, track.bottom()),
        );
        c.fill(br, fg);
    }
}
