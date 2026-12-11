//! Browsers, menus and the song list; the name entry page.

use egui::{Align2, Rect, pos2, vec2};

use super::common::{self, Ctx, PARAM_ROWS};
use super::data::{ListScreen, NameScreen, Row};
use super::icons::Icon;
use super::theme::{Ink, Metrics};

/// Height of one list row in text rows.
pub const ROW: f32 = 1.2;

/// The first row to show so that `selected` stays in view, moving as little as possible.
pub fn scroll_top(selected: usize, len: usize, visible: usize, top: usize) -> usize {
    if visible == 0 || len <= visible {
        return 0;
    }
    let sel = selected.min(len - 1);
    let top = if sel < top {
        sel
    } else if sel >= top + visible {
        sel + 1 - visible
    } else {
        top
    };
    top.min(len - visible)
}

/// The scroll thumb's start and length as fractions of the track.
pub fn thumb(len: usize, visible: usize, top: usize) -> (f32, f32) {
    if len == 0 || len <= visible {
        return (0.0, 1.0);
    }
    let size = visible as f32 / len as f32;
    let start = top.min(len - visible) as f32 / len as f32;
    (start, size)
}

/// How many rows of `row_h` fit in `height`.
pub fn visible_rows(height: f32, row_h: f32) -> usize {
    if row_h <= 0.0 {
        return 0;
    }
    (height / row_h + 1e-3).floor().max(0.0) as usize
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ListLayout {
    pub header: Rect,
    pub rows: Rect,
    pub row_h: f32,
    pub visible: usize,
    pub scrollbar: Rect,
    pub footer: Option<Rect>,
    pub params: Option<Rect>,
}

pub fn list_layout(m: &Metrics, footer: bool, params: bool) -> ListLayout {
    let bottom = if params { PARAM_ROWS } else { 0.0 } + if footer { 1.1 } else { 0.0 };
    let f = common::frame(m, 1.2, bottom);
    let row_h = m.row * ROW;
    let bar_w = m.row * 0.5;
    let body = f.body.shrink2(vec2(0.0, m.px * 2.0));
    let rows = Rect::from_min_max(
        body.min,
        pos2(body.right() - bar_w - m.pad * 0.5, body.bottom()),
    );
    let scrollbar = Rect::from_min_max(pos2(rows.right() + m.pad * 0.25, body.top()), body.max);
    let footer_r =
        footer.then(|| Rect::from_min_size(f.params.min, vec2(f.params.width(), m.row * 1.1)));
    let params_r = params.then(|| {
        Rect::from_min_max(
            pos2(f.params.left(), f.params.bottom() - m.row * PARAM_ROWS),
            f.params.max,
        )
    });
    ListLayout {
        header: f.header,
        rows,
        row_h,
        visible: visible_rows(rows.height(), row_h),
        scrollbar,
        footer: footer_r,
        params: params_r,
    }
}

/// Where a list's rows are drawn: the first one shown and each shown row's rectangle.
#[derive(Debug, Clone, PartialEq)]
pub struct ListRows {
    /// The rows' column and the scroll bar beside it: where a touch moves the list.
    pub area: Rect,
    /// The scroll bar, drawn when the rows do not all fit; arrows at its ends show more.
    pub bar: Rect,
    pub row_h: f32,
    pub top: usize,
    /// (index in the list, rectangle) for every row shown.
    pub shown: Vec<(usize, Rect)>,
}

impl ListRows {
    /// The row drawn at `pos`.
    pub fn at(&self, pos: egui::Pos2) -> Option<usize> {
        self.shown
            .iter()
            .find(|(_, r)| r.contains(pos))
            .map(|(i, _)| *i)
    }
}

pub fn list_rows(m: &Metrics, s: &ListScreen) -> ListRows {
    let l = list_layout(m, s.footer.is_some(), s.params.is_some());
    rows_in(&l, s)
}

fn rows_in(l: &ListLayout, s: &ListScreen) -> ListRows {
    let top = match s.selected {
        Some(sel) => scroll_top(sel, s.rows.len(), l.visible, s.top),
        None => s.top.min(s.rows.len().saturating_sub(l.visible)),
    };
    let shown = (top..s.rows.len().min(top + l.visible))
        .map(|i| {
            let y = l.rows.top() + (i - top) as f32 * l.row_h;
            let r = Rect::from_min_size(pos2(l.rows.left(), y), vec2(l.rows.width(), l.row_h));
            (i, r)
        })
        .collect();
    ListRows {
        area: Rect::from_min_max(l.rows.min, pos2(l.scrollbar.right(), l.rows.bottom())),
        bar: l.scrollbar,
        row_h: l.row_h,
        top,
        shown,
    }
}

pub fn draw_list(c: &Ctx, s: &ListScreen) {
    let l = list_layout(&c.m, s.footer.is_some(), s.params.is_some());
    common::status(c, &s.status);
    common::buttons(c, l.header, &s.buttons);
    let lr = rows_in(&l, s);
    let has_middle = s.rows.iter().any(|r| !r.middle.is_empty());
    for &(i, rr) in &lr.shown {
        draw_row(
            c,
            rr,
            &s.rows[i],
            Some(i) == s.selected,
            has_middle,
            s.select_ink,
        );
    }
    if s.rows.len() > l.visible {
        scrollbar(c, l.scrollbar, s.rows.len(), l.visible, lr.top);
    }
    if let (Some(fr), Some(f)) = (l.footer, &s.footer) {
        let fr = fr.shrink2(vec2(c.m.pad, 0.0));
        let dim_w = c.width_of(&f.dim, c.m.font);
        c.label(fr, Align2::LEFT_CENTER, &f.dim, c.m.font, c.t.faint);
        let br = Rect::from_min_max(pos2(fr.left() + dim_w, fr.top()), fr.max);
        c.label(br, Align2::LEFT_CENTER, &f.bright, c.m.font, c.t.text);
    }
    if let (Some(pr), Some(p)) = (l.params, &s.params) {
        common::params(c, pr, p);
    }
}

fn draw_row(
    c: &Ctx,
    r: Rect,
    row: &Row,
    selected: bool,
    has_middle: bool,
    select_ink: Option<Ink>,
) {
    if selected {
        c.fill(r.shrink2(vec2(0.0, c.m.px)), c.t.select);
    }
    let size = c.m.font * 0.9;
    let col = match (selected, select_ink) {
        (true, Some(ink)) => c.ink(ink),
        (true, None) if row.ink == Ink::Text && row.icon != Icon::Folder => c.t.blue,
        _ => c.ink(row.ink),
    };
    let mut x = r.left() + c.m.pad;
    if row.icon != Icon::None {
        let s = r.height() * 0.62;
        let ir = Rect::from_min_size(pos2(x, r.center().y - s / 2.0), vec2(s, s));
        let icol = if selected { c.t.text } else { c.t.dim };
        c.icon(ir, row.icon, icol);
        x = ir.right() + c.m.pad;
    }
    let value_w = c.width_of(&row.value, size);
    let mid_x = if has_middle {
        r.left() + r.width() * 0.45
    } else {
        r.right()
    };
    let label_right = (mid_x - c.m.pad).min(r.right() - value_w - c.m.pad * 2.0);
    let mut lr = Rect::from_min_max(pos2(x, r.top()), pos2(label_right, r.bottom()));
    if let Some(badge) = &row.badge {
        let bw = c.width_of(badge, size * 0.85) + c.m.pad;
        let label_w = c.width_of(&row.label, size).min(lr.width() - bw - c.m.pad);
        let br = Rect::from_center_size(
            pos2(lr.left() + label_w + c.m.pad + bw / 2.0, r.center().y),
            vec2(bw, r.height() * 0.7),
        );
        c.outline(br, c.m.px * 2.0, c.t.dim);
        c.label(br, Align2::CENTER_CENTER, badge, size * 0.85, c.t.dim);
        lr.max.x = br.left() - c.m.pad * 0.5;
    }
    c.label(lr, Align2::LEFT_CENTER, &row.label, size, col);
    if has_middle {
        let value_left = r.right() - value_w - c.m.pad;
        let mr = Rect::from_min_max(pos2(mid_x, r.top()), pos2(value_left - c.m.pad, r.bottom()));
        c.label(mr, Align2::LEFT_CENTER, &row.middle, size, col);
    }
    let vr = Rect::from_min_max(
        pos2(label_right + c.m.pad, r.top()),
        pos2(r.right() - c.m.pad, r.bottom()),
    );
    let vcol = if row.ink == Ink::Text { col } else { c.t.text };
    let vcol = if has_middle { col } else { vcol };
    c.label(vr, Align2::RIGHT_CENTER, &row.value, size, vcol);
}

fn scrollbar(c: &Ctx, r: Rect, len: usize, visible: usize, top: usize) {
    let w = c.m.line(1.0);
    let corner = c.m.row * 0.3;
    for (y, dir) in [(r.top(), 1.0), (r.bottom(), -1.0)] {
        c.hline(
            r.center().x - corner / 2.0,
            r.right(),
            y - dir * w / 2.0,
            w,
            c.t.dim,
        );
        let (a, b) = if dir > 0.0 {
            (y, y + corner)
        } else {
            (y - corner, y)
        };
        c.vline(r.right() - w / 2.0, a, b, w, c.t.dim);
    }
    let s = r.width() * 0.9;
    let cap = (corner * 1.5).max(s + c.m.px * 3.0);
    let track = r.shrink2(vec2(0.0, cap));
    for (more, y, dir) in [
        (top > 0, r.top() + cap * 0.5, -1.0),
        (top + visible < len, r.bottom() - cap * 0.5, 1.0),
    ] {
        if more {
            let x = r.center().x;
            let tip = pos2(x, y + dir * s * 0.4);
            let base = y - dir * s * 0.4;
            c.p.add(egui::Shape::convex_polygon(
                vec![tip, pos2(x + s * 0.5, base), pos2(x - s * 0.5, base)],
                c.t.text,
                egui::Stroke::NONE,
            ));
        }
    }
    let (start, size) = thumb(len, visible, top);
    let tw = c.m.line(2.5);
    let tr = Rect::from_min_size(
        pos2(
            c.m.snap(track.center().x - tw / 2.0),
            track.top() + track.height() * start,
        ),
        vec2(tw, track.height() * size),
    );
    c.fill(tr, c.t.text);
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NameLayout {
    pub header: Rect,
    pub prompt: Rect,
    pub field: Rect,
    pub target: Rect,
}

pub fn name_layout(m: &Metrics) -> NameLayout {
    let f = common::frame(m, 1.3, 1.2);
    let prompt = Rect::from_min_size(
        pos2(f.body.left() + m.pad, f.body.top() + m.row * 0.3),
        vec2(f.body.width() - m.pad * 2.0, m.row),
    );
    let field_h = (f.body.height() - m.row * 1.6)
        .min(m.row * 2.6)
        .max(m.row * 1.2);
    let field = Rect::from_min_size(
        pos2(prompt.left(), prompt.bottom() + m.row * 0.2),
        vec2(prompt.width(), field_h),
    );
    NameLayout {
        header: f.header,
        prompt,
        field,
        target: f.params.shrink2(vec2(m.pad, 0.0)),
    }
}

pub fn draw_name(c: &Ctx, s: &NameScreen) {
    let l = name_layout(&c.m);
    common::status(c, &s.status);
    common::buttons(c, l.header, &s.buttons);
    let is = l.prompt.height() * 0.75;
    let ir = Rect::from_min_size(
        pos2(l.prompt.left(), l.prompt.center().y - is / 2.0),
        vec2(is, is),
    );
    c.icon(ir, Icon::Pencil, c.t.text);
    let pr = Rect::from_min_max(
        pos2(ir.right() + c.m.pad * 0.5, l.prompt.top()),
        l.prompt.max,
    );
    c.label(pr, Align2::LEFT_CENTER, &s.prompt, c.m.font * 0.9, c.t.text);
    c.outline(l.field, 0.0, c.t.text);
    let size = (l.field.height() * 0.62).max(c.m.font);
    let inner = l.field.shrink2(vec2(c.m.pad, 0.0));
    let chars: Vec<char> = s.name.chars().collect();
    let cw = c.width_of("M", size);
    let fits = ((inner.width() / cw).floor() as usize).max(1);
    let first = (s.cursor + 1).saturating_sub(fits);
    let shown: String = chars.iter().skip(first).take(fits).collect();
    let y = inner.center().y;
    c.text(
        pos2(inner.left(), y),
        Align2::LEFT_CENTER,
        &shown,
        size,
        c.t.text,
    );
    let cur = s.cursor.saturating_sub(first);
    let cx = inner.left() + c.width_of(&shown.chars().take(cur).collect::<String>(), size);
    let cr = Rect::from_min_size(pos2(cx, y - size * 0.62), vec2(cw, size * 1.24));
    c.fill(cr, c.t.text);
    if let Some(ch) = chars.get(s.cursor) {
        c.text(
            pos2(cx, y),
            Align2::LEFT_CENTER,
            &ch.to_string(),
            size,
            c.t.bg,
        );
    }
    let right = l.target.right() - c.m.row * 0.8;
    let tw = c.width_of(&s.target, c.m.font * 0.9);
    let tr = Rect::from_min_max(
        pos2(right - tw, l.target.top()),
        pos2(right, l.target.bottom()),
    );
    c.label(
        tr,
        Align2::RIGHT_CENTER,
        &s.target,
        c.m.font * 0.9,
        c.t.text,
    );
    let is = l.target.height() * 0.6;
    let sr = Rect::from_min_size(
        pos2(tr.left() - is - c.m.pad, l.target.center().y - is / 2.0),
        vec2(is, is),
    );
    c.icon(sr, Icon::Save, c.t.text);
    if s.shift {
        let s = c.m.row * 0.5;
        let r = c.m.rect;
        let ir = Rect::from_min_size(
            pos2(r.right() - s - c.m.px * 2.0, r.bottom() - s - c.m.px * 2.0),
            vec2(s, s),
        );
        c.icon(ir, Icon::Shift, c.t.text);
    }
}
