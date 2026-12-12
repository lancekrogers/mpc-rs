//! MENU and the big lists: large touch targets on a sheet over part of the panel. One pure
//! placement serves drawing, hit-testing and the size tests; the sheet scrolls when its rows
//! do not fit, and a drag that moves less than a tap's slop is a tap.

use egui::{Align2, Color32, FontFamily, FontId, Painter, Rect, Stroke, StrokeKind, pos2, vec2};

use super::draw::{fit, fit_or_min};
use super::layout::{Layout, MIN_TARGET};
use super::model::{RowAction, Sheet, SheetAct, SheetItem, SheetKind};
use super::palette as pal;

/// A heading's height: not a target, so shorter than a row.
const HEADING: f32 = 28.0;
/// The tallest a row grows to when there is room.
const MAX_ROW: f32 = 56.0;
/// Narrowest MENU column.
const MIN_COLUMN: f32 = 280.0;
const GAP: f32 = 6.0;
const NAME_SIZE: f32 = 18.0;
/// The smallest a row's name is drawn: smaller wraps onto a second line.
pub const MIN_NAME: f32 = 14.0;
const DETAIL_SIZE: f32 = 15.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hit {
    Close,
    Back,
    Pads,
    Row(usize),
    Use(usize),
    Minus,
    Plus,
}

impl Hit {
    /// What a tap on it asks the model for.
    pub fn action(self, kind: SheetKind) -> RowAction {
        match (self, kind) {
            (Hit::Close | Hit::Back, _) => RowAction::Back,
            (Hit::Pads, _) => RowAction::Pads(true),
            (Hit::Row(i), SheetKind::Menu) | (Hit::Use(i), _) => RowAction::Go(i),
            (Hit::Row(i), SheetKind::List) => RowAction::Select(i),
            (Hit::Minus, _) => RowAction::Change(-1),
            (Hit::Plus, _) => RowAction::Change(1),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Placed {
    pub area: Rect,
    pub title: Rect,
    /// CLOSE on MENU; PADS and BACK on a big list.
    pub buttons: Vec<(Hit, Rect, &'static str)>,
    /// Where the items are drawn and scroll.
    pub body: Rect,
    /// Every item: its index in the sheet, its row number (None for a heading), its rect.
    pub items: Vec<(usize, Option<usize>, Rect)>,
    /// The buttons on the highlighted row.
    pub tools: Vec<(Hit, Rect)>,
    /// Height of the tallest column, for scrolling.
    pub content: f32,
}

impl Placed {
    /// The scroll offset kept within the content.
    pub fn clamp(&self, offset: f32) -> f32 {
        offset.clamp(0.0, (self.content - self.body.height()).max(0.0))
    }

    pub fn hit(&self, pos: egui::Pos2) -> Option<Hit> {
        if let Some((h, ..)) = self.buttons.iter().find(|(_, r, _)| r.contains(pos)) {
            return Some(*h);
        }
        if !self.body.contains(pos) {
            return None;
        }
        if let Some((h, _)) = self.tools.iter().find(|(_, r)| r.contains(pos)) {
            return Some(*h);
        }
        self.items
            .iter()
            .find(|(_, row, r)| row.is_some() && r.contains(pos))
            .and_then(|(_, row, _)| row.map(Hit::Row))
    }

    /// The rect of row `row`, as placed.
    pub fn row(&self, row: usize) -> Option<Rect> {
        self.items
            .iter()
            .find(|(_, r, _)| *r == Some(row))
            .map(|(.., r)| *r)
    }
}

/// How many rows of a big list fit in a sheet `height` points tall, under its header.
pub fn list_capacity(height: f32) -> usize {
    (((height - MIN_TARGET) / MIN_TARGET) + 1e-3)
        .floor()
        .max(0.0) as usize
}

/// Where the sheet goes in this layout.
pub fn area(layout: &Layout, kind: SheetKind) -> Rect {
    match kind {
        SheetKind::Menu => layout.menu,
        SheetKind::List => layout.big_list,
    }
}

/// Items split into `cols` columns of about equal length, MENU's task groups kept whole.
fn columns(sheet: &Sheet, cols: usize) -> Vec<Vec<usize>> {
    let mut groups: Vec<Vec<usize>> = Vec::new();
    for (i, item) in sheet.items.iter().enumerate() {
        if matches!(item, SheetItem::Heading(_)) || groups.is_empty() {
            groups.push(Vec::new());
        }
        groups.last_mut().unwrap().push(i);
    }
    let units = |g: &[usize]| g.len() as f32;
    let total: f32 = groups.iter().map(|g| units(g)).sum();
    let target = total / cols as f32;
    let mut out: Vec<Vec<usize>> = vec![Vec::new()];
    let mut filled = 0.0;
    for g in groups {
        if filled > 0.0 && filled + units(&g) / 2.0 > target && out.len() < cols {
            out.push(Vec::new());
            filled = 0.0;
        }
        filled += units(&g);
        out.last_mut().unwrap().extend(g);
    }
    out
}

pub fn place(layout: &Layout, sheet: &Sheet, offset: f32) -> Placed {
    let area = area(layout, sheet.kind);
    let header = Rect::from_min_size(area.min, vec2(area.width(), MIN_TARGET));
    let mut buttons = Vec::new();
    let mut right = header.right();
    let names: &[(Hit, &str)] = match sheet.kind {
        SheetKind::Menu => &[(Hit::Close, "CLOSE")],
        SheetKind::List => &[(Hit::Back, "BACK"), (Hit::Pads, "PADS")],
    };
    let bw = (area.width() * 0.22).clamp(MIN_TARGET * 2.0, 130.0);
    for (hit, name) in names {
        let r = Rect::from_min_max(pos2(right - bw, header.top()), pos2(right, header.bottom()));
        buttons.push((*hit, r, *name));
        right -= bw + GAP;
    }
    let title = Rect::from_min_max(header.min, pos2(right, header.bottom()));
    let body = Rect::from_min_max(pos2(area.left(), header.bottom()), area.max);
    let cols = match sheet.kind {
        SheetKind::Menu => ((body.width() / MIN_COLUMN).floor() as usize).clamp(1, 3),
        SheetKind::List => 1,
    };
    let layout_cols = columns(sheet, cols);
    let col_w = (body.width() - GAP * (cols as f32 - 1.0)) / cols as f32;
    let heading_count = |c: &[usize]| {
        c.iter()
            .filter(|&&i| matches!(sheet.items[i], SheetItem::Heading(_)))
            .count() as f32
    };
    let row_h = layout_cols
        .iter()
        .map(|c| {
            let heads = heading_count(c);
            let rows = c.len() as f32 - heads;
            if rows == 0.0 {
                MAX_ROW
            } else {
                (body.height() - heads * HEADING) / rows
            }
        })
        .fold(MAX_ROW, f32::min);
    let row_h = match sheet.kind {
        SheetKind::List => {
            let n = ((body.height() / MIN_TARGET) + 1e-3).floor().max(1.0);
            (body.height() / n).max(MIN_TARGET)
        }
        SheetKind::Menu => row_h.clamp(MIN_TARGET, MAX_ROW),
    };
    let mut rows_seen = vec![None; sheet.items.len()];
    let mut n = 0;
    for (i, item) in sheet.items.iter().enumerate() {
        if matches!(item, SheetItem::Row { .. }) {
            rows_seen[i] = Some(n);
            n += 1;
        }
    }
    let mut items = Vec::new();
    let mut content: f32 = 0.0;
    for (c, col) in layout_cols.iter().enumerate() {
        let x = body.left() + c as f32 * (col_w + GAP);
        let mut y = 0.0;
        for &i in col {
            let h = if rows_seen[i].is_some() {
                row_h
            } else {
                HEADING
            };
            let r = Rect::from_min_size(pos2(x, body.top() + y), vec2(col_w, h));
            items.push((i, rows_seen[i], r));
            y += h;
        }
        content = content.max(y);
    }
    let mut placed = Placed {
        area,
        title,
        buttons,
        body,
        items,
        tools: Vec::new(),
        content,
    };
    let offset = placed.clamp(offset);
    for (.., r) in placed.items.iter_mut() {
        *r = r.translate(vec2(0.0, -offset));
    }
    if let (Some(sel), SheetKind::List) = (sheet.selected, sheet.kind)
        && let Some(r) = placed.row(sel)
    {
        let tool = |w: f32, right: f32| {
            Rect::from_min_max(pos2(right - w, r.top()), pos2(right, r.bottom()))
        };
        placed.tools = match &sheet.act {
            SheetAct::Use(_) => vec![(Hit::Use(sel), tool(bw, r.right()))],
            SheetAct::Change => {
                let w = MIN_TARGET * 1.4;
                vec![
                    (Hit::Plus, tool(w, r.right())),
                    (Hit::Minus, tool(w, r.right() - w - GAP)),
                ]
            }
            _ => Vec::new(),
        };
    }
    placed
}

/// The offset that keeps row `row` in view, moving as little as possible from `offset`.
pub fn follow(layout: &Layout, sheet: &Sheet, offset: f32, row: usize) -> f32 {
    let p = place(layout, sheet, 0.0);
    let Some(r) = p.row(row) else {
        return p.clamp(offset);
    };
    let (top, bottom) = (r.top() - p.body.top(), r.bottom() - p.body.top());
    let offset = if top < offset {
        top
    } else if bottom > offset + p.body.height() {
        bottom - p.body.height()
    } else {
        offset
    };
    p.clamp(offset)
}

fn label(painter: &Painter, r: Rect, text: &str, max: f32, colour: Color32, align: Align2) {
    let font = fit_or_min(painter, text, FontFamily::Proportional, max, r.width());
    let at = match align {
        Align2::RIGHT_CENTER => r.right_center(),
        Align2::CENTER_CENTER => r.center(),
        _ => r.left_center(),
    };
    painter
        .with_clip_rect(r)
        .text(at, align, text, font, colour);
}

fn button(painter: &Painter, r: Rect, text: &str, fill: Color32) {
    let r = r.shrink(1.5);
    painter.rect(
        r,
        6.0,
        fill,
        Stroke::new(1.5, pal::PRINT_DIM),
        StrokeKind::Inside,
    );
    label(
        painter,
        r.shrink2(vec2(6.0, 0.0)),
        text,
        r.height() * 0.42,
        pal::PRINT,
        Align2::CENTER_CENTER,
    );
}

/// The detail's width at its size, at most `max`.
fn detail_width(painter: &Painter, detail: &str, max: f32) -> f32 {
    if detail.is_empty() {
        return 0.0;
    }
    let font = FontId::proportional(DETAIL_SIZE);
    let w = painter
        .layout_no_wrap(detail.into(), font, Color32::WHITE)
        .size()
        .x;
    w.min(max)
}

/// A row's name in `width` points: one line at up to [`NAME_SIZE`], else wrapped on two at
/// [`MIN_NAME`] or more; None when it needs more than two lines.
pub fn name_galley(
    painter: &Painter,
    text: &str,
    width: f32,
    colour: Color32,
) -> Option<std::sync::Arc<egui::Galley>> {
    if let Some(font) = fit(painter, text, FontFamily::Proportional, NAME_SIZE, width)
        && font.size >= MIN_NAME
    {
        return Some(painter.layout_no_wrap(text.into(), font, colour));
    }
    let g = painter.layout(text.into(), FontId::proportional(MIN_NAME), colour, width);
    (g.rows.len() <= 2).then_some(g)
}

/// The name at the left and the detail (a value, the device's buttons) at the right.
fn row_text(
    painter: &Painter,
    r: Rect,
    (text, colour): (&str, Color32),
    (detail, ink): (&str, Color32),
) {
    let dw = detail_width(painter, detail, r.width() * 0.45);
    let name_w = r.width() - dw - if dw > 0.0 { GAP * 2.0 } else { 0.0 };
    match name_galley(painter, text, name_w, colour) {
        Some(g) => {
            let at = pos2(r.left(), r.center().y - g.size().y / 2.0);
            painter.galley(at, g, colour);
        }
        None => label(
            painter,
            Rect::from_min_size(r.min, vec2(name_w, r.height())),
            text,
            NAME_SIZE,
            colour,
            Align2::LEFT_CENTER,
        ),
    }
    if dw > 0.0 {
        let d = Rect::from_min_max(pos2(r.right() - dw, r.top()), r.max);
        label(painter, d, detail, DETAIL_SIZE, ink, Align2::RIGHT_CENTER);
    }
}

/// The width a row's name has beside its detail, as [`draw`] lays it out.
#[cfg(test)]
pub fn name_width(painter: &Painter, row: Rect, detail: &str) -> f32 {
    let w = row.shrink(2.0).shrink2(vec2(10.0, 0.0)).width();
    let dw = detail_width(painter, detail, w * 0.45);
    w - dw - if dw > 0.0 { GAP * 2.0 } else { 0.0 }
}

pub fn draw(painter: &Painter, layout: &Layout, sheet: &Sheet, offset: f32) {
    let p = place(layout, sheet, offset);
    painter.rect(
        p.area.expand(3.0),
        8.0,
        pal::SHEET,
        Stroke::new(2.0, pal::CHASSIS_EDGE),
        StrokeKind::Outside,
    );
    label(
        painter,
        p.title.shrink2(vec2(10.0, 0.0)),
        &sheet.title,
        20.0,
        pal::PRINT,
        Align2::LEFT_CENTER,
    );
    for (_, r, name) in &p.buttons {
        button(painter, *r, name, pal::CHASSIS_EDGE);
    }
    let clip = painter.with_clip_rect(p.body);
    for (i, row, r) in &p.items {
        if !r.intersects(p.body) {
            continue;
        }
        match (&sheet.items[*i], row) {
            (SheetItem::Heading(text), _) => {
                let r = r.shrink2(vec2(8.0, 2.0));
                label(&clip, r, text, 15.0, pal::COUNT_IN, Align2::LEFT_CENTER);
                clip.line_segment(
                    [r.left_bottom(), r.right_bottom()],
                    Stroke::new(1.0, pal::CHASSIS_EDGE),
                );
            }
            (
                SheetItem::Row {
                    label: text,
                    detail,
                    dim,
                    mark,
                },
                Some(n),
            ) => {
                let on = sheet.selected == Some(*n);
                let cell = r.shrink(2.0);
                let (fill, edge) = if on {
                    (pal::SHEET_ON, Stroke::new(3.0, pal::SELECTED))
                } else {
                    (pal::PAD, Stroke::new(1.0, pal::PAD_EDGE))
                };
                clip.rect(cell, 6.0, fill, edge, StrokeKind::Inside);
                let tools_w: f32 = if on {
                    p.tools.iter().map(|(_, t)| t.width() + GAP).sum()
                } else {
                    0.0
                };
                let inner = cell.shrink2(vec2(10.0, 0.0));
                let text_r =
                    Rect::from_min_max(inner.min, pos2(inner.right() - tools_w, inner.max.y));
                let colour = match (*dim, *mark) {
                    (true, _) => pal::PRINT_DIM,
                    (_, true) => pal::LED_POWER,
                    _ => pal::PAD_NAME,
                };
                let ink = if sheet.kind == SheetKind::Menu {
                    pal::SHIFT_NAME_ON
                } else {
                    pal::PRINT
                };
                row_text(&clip, text_r, (text, colour), (detail, ink));
            }
            _ => {}
        }
    }
    for (hit, r) in &p.tools {
        let text = match (hit, &sheet.act) {
            (Hit::Minus, _) => "\u{2212}",
            (Hit::Plus, _) => "+",
            (_, SheetAct::Use(w)) => w.as_str(),
            _ => "",
        };
        button(&clip, *r, text, pal::SHEET_TOOL);
    }
    if p.content > p.body.height() + 0.5 {
        let track = Rect::from_min_max(pos2(p.body.right() - 4.0, p.body.top()), p.body.max);
        let frac = p.body.height() / p.content;
        let start = p.clamp(offset) / p.content;
        let thumb = Rect::from_min_size(
            pos2(track.left(), track.top() + start * track.height()),
            vec2(track.width(), frac * track.height()),
        );
        painter.rect_filled(thumb, 2.0, pal::PRINT_DIM);
    }
}
