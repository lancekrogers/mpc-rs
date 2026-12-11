//! Pieces every screen shares: text, the top strip, tabs, B1-B3 labels, the K1-K3 row, popups.

use egui::{Align2, Color32, FontId, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, pos2, vec2};

use super::data::{Button, Knob, Params, Popup, Status, TabCell, Takeover};
use super::icons::{self, Icon};
use super::theme::{Ink, Metrics, THEME, Theme};

/// The painter, the measures and the colours for one screen.
pub struct Ctx<'a> {
    pub p: &'a Painter,
    pub m: Metrics,
    pub t: &'a Theme,
}

impl<'a> Ctx<'a> {
    pub fn new(p: &'a Painter, rect: Rect) -> Self {
        Self {
            p,
            m: Metrics::new(rect, p.pixels_per_point(), &THEME),
            t: &THEME,
        }
    }

    pub fn ink(&self, ink: Ink) -> Color32 {
        self.t.ink(ink)
    }

    pub fn font(&self, size: f32) -> FontId {
        FontId::monospace(size.max(self.t.sizes.min_font))
    }

    pub fn text(&self, pos: Pos2, align: Align2, s: &str, size: f32, c: Color32) -> Rect {
        self.p.text(pos, align, s, self.font(size), c)
    }

    pub fn width_of(&self, s: &str, size: f32) -> f32 {
        self.p
            .layout_no_wrap(s.to_string(), self.font(size), Color32::WHITE)
            .size()
            .x
    }

    /// `s` shortened with "..." until it fits `width`.
    pub fn fitted(&self, s: &str, size: f32, width: f32) -> String {
        if self.width_of(s, size) <= width {
            return s.to_string();
        }
        let chars: Vec<char> = s.chars().collect();
        let mut n = chars.len();
        while n > 0 {
            n -= 1;
            let t: String = chars[..n].iter().collect::<String>().trim_end().to_string() + " ...";
            if self.width_of(&t, size) <= width {
                return t;
            }
        }
        String::new()
    }

    /// Text in `r`, vertically centred, shortened to fit.
    pub fn label(&self, r: Rect, align: Align2, s: &str, size: f32, c: Color32) {
        let s = self.fitted(s, size, r.width());
        let x = match align.x() {
            egui::Align::Min => r.left(),
            egui::Align::Center => r.center().x,
            egui::Align::Max => r.right(),
        };
        let anchor = Align2([align.x(), egui::Align::Center]);
        self.p.with_clip_rect(r.expand(self.m.px)).text(
            pos2(x, r.center().y),
            anchor,
            s,
            self.font(size),
            c,
        );
    }

    /// `s` broken at spaces into lines that fit `r`, centred; lines past the bottom are cut.
    pub fn wrapped(&self, r: Rect, s: &str, size: f32, c: Color32) {
        let mut lines: Vec<String> = Vec::new();
        for word in s.split_whitespace() {
            match lines.last_mut() {
                Some(l) if self.width_of(&format!("{l} {word}"), size) <= r.width() => {
                    l.push(' ');
                    l.push_str(word);
                }
                _ => lines.push(word.to_string()),
            }
        }
        let h = size * 1.25;
        let fit = ((r.height() / h).floor() as usize).max(1);
        lines.truncate(fit);
        let top = r.center().y - h * lines.len() as f32 / 2.0;
        for (i, l) in lines.iter().enumerate() {
            let lr =
                Rect::from_min_size(pos2(r.left(), top + h * i as f32), egui::vec2(r.width(), h));
            self.label(lr, Align2::CENTER_CENTER, l, size, c);
        }
    }

    pub fn fill(&self, r: Rect, c: Color32) {
        self.p.rect_filled(r, 0.0, c);
    }

    pub fn outline(&self, r: Rect, rounding: f32, c: Color32) {
        self.p.rect_stroke(
            r,
            rounding,
            Stroke::new(self.m.line(1.0), c),
            StrokeKind::Inside,
        );
    }

    /// A one-pixel-or-wider vertical line snapped to the pixel grid.
    pub fn vline(&self, x: f32, top: f32, bottom: f32, w: f32, c: Color32) {
        let x = self.m.snap(x - w / 2.0);
        self.fill(Rect::from_min_max(pos2(x, top), pos2(x + w, bottom)), c);
    }

    pub fn hline(&self, left: f32, right: f32, y: f32, w: f32, c: Color32) {
        let y = self.m.snap(y - w / 2.0);
        self.fill(Rect::from_min_max(pos2(left, y), pos2(right, y + w)), c);
    }

    pub fn icon(&self, r: Rect, icon: Icon, c: Color32) {
        icons::draw(self.p, r, icon, c, self.m.line(1.2));
    }
}

/// Height of the green strip along the top.
pub fn strip_h(m: &Metrics) -> f32 {
    (m.row * 0.16).max(m.px * 2.0)
}

/// The rows a screen is cut into: the strip, a header, the body and the K1-K3 row.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Frame {
    pub header: Rect,
    pub body: Rect,
    pub params: Rect,
}

/// `header_rows` and `param_rows` in text rows; either may be zero.
pub fn frame(m: &Metrics, header_rows: f32, param_rows: f32) -> Frame {
    let r = m.rect;
    let top = r.top() + strip_h(m);
    let header = Rect::from_min_max(
        pos2(r.left(), top),
        pos2(r.right(), top + m.row * header_rows),
    );
    let params = Rect::from_min_max(
        pos2(r.left(), r.bottom() - m.row * param_rows),
        r.right_bottom(),
    );
    let body = Rect::from_min_max(
        pos2(r.left(), header.bottom()),
        pos2(r.right(), params.top()),
    );
    Frame {
        header,
        body,
        params,
    }
}

/// Rows of the header holding tabs with page dashes.
pub const TAB_ROWS: f32 = 1.4;
/// Rows of the K1-K3 row: a label and a bar.
pub const PARAM_ROWS: f32 = 1.5;

pub fn status(c: &Ctx, s: &Status) {
    let r = c.m.rect;
    let h = strip_h(&c.m);
    if let Some(p) = s.progress {
        let w = r.width() * p.clamp(0.0, 1.0);
        c.fill(
            Rect::from_min_size(r.min, vec2(w.max(c.m.px * 3.0), h)),
            c.t.green,
        );
    }
    if let Some(level) = s.battery {
        let bh = c.m.row * 0.5;
        let br = Rect::from_min_size(
            pos2(r.right() - bh * 2.2 - c.m.pad, r.top() + h + c.m.px * 2.0),
            vec2(bh * 2.2, bh),
        );
        icons::battery(c.p, br, level, s.charging, c.t.dim, c.m.line(1.0));
    }
}

/// The three B1-B3 thirds of `r`.
pub fn thirds(r: Rect) -> [Rect; 3] {
    let w = r.width() / 3.0;
    std::array::from_fn(|i| {
        Rect::from_min_size(pos2(r.left() + w * i as f32, r.top()), vec2(w, r.height()))
    })
}

pub fn tabs(c: &Ctx, r: Rect, tabs: &[TabCell; 3]) {
    let label_h = c.m.row;
    for (cell, tab) in thirds(r).into_iter().zip(tabs) {
        if tab.label.is_empty() {
            continue;
        }
        let size = c.m.font * 0.9;
        let lr = Rect::from_center_size(
            pos2(cell.center().x, cell.top() + label_h * 0.5),
            vec2(cell.width() * 0.78, label_h * 0.86),
        );
        let fg = if tab.active {
            c.p.rect_filled(lr, c.m.px * 2.0, c.t.text);
            c.t.bg
        } else {
            c.t.text
        };
        c.label(
            lr.shrink2(vec2(c.m.pad * 0.5, 0.0)),
            Align2::CENTER_CENTER,
            &tab.label,
            size,
            fg,
        );
        dashes(
            c,
            pos2(cell.center().x, cell.top() + label_h * 1.15),
            tab.pages,
            tab.page,
        );
    }
}

/// One short dash per page, the current one bright.
fn dashes(c: &Ctx, centre: Pos2, pages: u8, page: u8) {
    if pages < 2 {
        return;
    }
    let w = c.m.font * 0.75;
    let gap = c.m.font * 0.25;
    let h = c.m.line(2.0);
    let total = pages as f32 * w + (pages - 1) as f32 * gap;
    for i in 0..pages {
        let x = centre.x - total / 2.0 + i as f32 * (w + gap);
        let col = if i == page { c.t.text } else { c.t.faint };
        c.fill(
            Rect::from_min_size(pos2(c.m.snap(x), c.m.snap(centre.y)), vec2(w, h)),
            col,
        );
    }
}

/// B1-B3 labels across `r`; a Back button sits at the left edge.
pub fn buttons(c: &Ctx, r: Rect, buttons: &[Option<Button>; 3]) {
    for (i, (cell, b)) in thirds(r).into_iter().zip(buttons).enumerate() {
        let Some(b) = b else { continue };
        let size = c.m.font * 0.9;
        let ink = c.ink(b.ink);
        let h = c.m.row * 0.86;
        if b.icon == Icon::Back {
            let ir = Rect::from_min_size(
                pos2(cell.left() + c.m.pad, cell.center().y - h * 0.4),
                vec2(h * 0.8, h * 0.8),
            );
            c.icon(ir, Icon::Back, ink);
            let tr =
                Rect::from_min_max(pos2(ir.right() + c.m.pad, cell.top()), cell.right_bottom());
            c.label(tr, Align2::LEFT_CENTER, &b.label, size, ink);
            continue;
        }
        let tw = c.width_of(&b.label, size).min(cell.width() - c.m.pad * 2.0);
        let bw = tw + c.m.pad * 2.0;
        let align_left = i == 0 && b.ink != Ink::Text && !b.boxed;
        let br = if align_left {
            Rect::from_min_size(
                pos2(cell.left() + c.m.pad, cell.center().y - h / 2.0),
                vec2(bw, h),
            )
        } else {
            Rect::from_center_size(cell.center(), vec2(bw, h))
        };
        let fg = if b.on {
            c.p.rect_filled(br, c.m.px * 2.0, c.t.text);
            c.t.bg
        } else {
            if b.boxed {
                c.outline(br, c.m.px * 2.0, c.t.text);
            }
            ink
        };
        c.label(
            br.shrink2(vec2(c.m.pad * 0.5, 0.0)),
            Align2::CENTER_CENTER,
            &b.label,
            size,
            fg,
        );
    }
}

/// A value bar: filled from the left, or a dot around the centre.
pub fn bar(c: &Ctx, r: Rect, level: f32, centred: bool, col: Color32) {
    let h = r.height();
    c.fill(r, c.t.faint);
    let v = level.clamp(0.0, 1.0);
    if centred {
        let x = r.left() + r.width() * v;
        let dot = (h * 2.0).max(c.m.px * 3.0);
        c.fill(
            Rect::from_center_size(pos2(c.m.snap(x), r.center().y), vec2(dot, h * 2.0)),
            col,
        );
    } else {
        c.fill(Rect::from_min_size(r.min, vec2(r.width() * v, h)), col);
    }
}

/// Where each of the three K1-K3 cells sits in the row, leaving room for the SHIFT icon.
pub fn knob_cells(r: Rect, m: &Metrics) -> [Rect; 3] {
    let icon = m.row * 0.8;
    let w = (r.width() - icon) / 3.0;
    std::array::from_fn(|i| {
        Rect::from_min_size(pos2(r.left() + w * i as f32, r.top()), vec2(w, r.height()))
    })
}

pub fn params(c: &Ctx, r: Rect, params: &Params) {
    if let Some(band) = params.band {
        c.fill(r, c.ink(band));
    }
    let on_band = params.band.is_some();
    for (i, cell) in knob_cells(r, &c.m).into_iter().enumerate() {
        let Some(k) = &params.knobs[i] else { continue };
        knob(c, cell, k, params.selected == Some(i), on_band);
    }
    if params.shift {
        let s = c.m.row * 0.55;
        let ir = Rect::from_min_size(
            pos2(r.right() - s - c.m.px * 2.0, r.bottom() - s - c.m.px * 2.0),
            vec2(s, s),
        );
        c.icon(ir, Icon::Shift, if on_band { c.t.bg } else { c.t.text });
    }
}

fn knob(c: &Ctx, cell: Rect, k: &Knob, selected: bool, on_band: bool) {
    let pad = c.m.pad;
    let inner = cell.shrink2(vec2(pad, 0.0));
    let line_y = cell.top() + c.m.row * 0.55;
    let size = c.m.font * 0.9;
    let fg = if on_band { c.t.bg } else { c.ink(k.ink) };
    if selected {
        let w = c.m.line(1.0);
        let col = if on_band { c.t.bg } else { c.t.text };
        let top = cell.top() + c.m.px;
        let left = cell.left() + pad * 0.3;
        let right = cell.right() - pad * 0.3;
        c.hline(left, right, top, w, col);
        c.vline(left + w / 2.0, top, top + c.m.row * 0.45, w, col);
        c.vline(right - w / 2.0, top, top + c.m.row * 0.45, w, col);
    }
    let mut right = inner.right();
    if let Some(locked) = k.lock {
        let s = c.m.row * 0.8;
        let ir = Rect::from_center_size(pos2(right - s / 2.0, line_y), vec2(s, s));
        let col = if on_band { c.t.bg } else { c.t.text };
        c.icon(ir, if locked { Icon::Lock } else { Icon::Unlock }, col);
        right = ir.left() - pad * 0.5;
    }
    let arrow = c.m.row * 0.4;
    if k.takeover != Takeover::Caught {
        right -= arrow + pad * 0.4;
    }
    let value_w = if k.value.is_empty() {
        0.0
    } else {
        c.width_of(&k.value, size * 0.9)
    };
    let label_w = c.width_of(&k.label, size);
    let both = label_w + value_w + pad <= right - inner.left();
    let text_r = Rect::from_min_max(
        pos2(inner.left(), line_y - c.m.row * 0.45),
        pos2(right, line_y + c.m.row * 0.45),
    );
    c.label(text_r, Align2::LEFT_CENTER, &k.label, size, fg);
    if both {
        c.label(
            text_r,
            Align2::RIGHT_CENTER,
            &k.value,
            size * 0.9,
            if on_band { c.t.bg } else { c.t.dim },
        );
    }
    if k.takeover != Takeover::Caught {
        let x = inner.left() + label_w.min(text_r.width()) + pad * 0.4;
        let ar = Rect::from_center_size(pos2(x + arrow / 2.0, line_y), vec2(arrow, arrow));
        let rot = if k.takeover == Takeover::Up {
            std::f32::consts::PI
        } else {
            0.0
        };
        c.p.add(Shape::rotated_triangle(ar, rot, c.t.amber));
    }
    let bar_h = c.m.line(2.5);
    let bar_r = Rect::from_min_size(
        pos2(inner.left(), c.m.snap(cell.top() + c.m.row * 1.15)),
        vec2(inner.width() * 0.82, bar_h),
    );
    let bar_col = if on_band { c.t.bg } else { c.t.text };
    if let Some((n, lit)) = k.steps {
        let gap = c.m.px * 2.0;
        let w = (bar_r.width() - gap * (n.saturating_sub(1)) as f32) / n.max(1) as f32;
        for s in 0..n {
            let sr = Rect::from_min_size(
                pos2(bar_r.left() + s as f32 * (w + gap), bar_r.top()),
                vec2(w, bar_h),
            );
            c.fill(sr, if s == lit { bar_col } else { c.t.faint });
        }
    } else if let Some(level) = k.level {
        bar(c, bar_r, level, k.centred, bar_col);
    }
}

/// A framed box over the dimmed screen: a small title over a big value.
pub fn popup(c: &Ctx, p: &Popup) {
    let r = c.m.rect;
    c.fill(r, c.t.veil);
    let bw = (r.height() * 1.4).min(r.width() * 0.9);
    let bh = r.height() * 0.62;
    let b = Rect::from_center_size(r.center(), vec2(bw, bh));
    c.fill(b, c.t.bg);
    c.outline(b, 0.0, c.t.text);
    let inner = b.shrink(c.m.pad * 1.5);
    let title_r = Rect::from_min_size(inner.min, vec2(inner.width(), c.m.row));
    let mut tl = title_r;
    if p.icon != Icon::None {
        let ir = Rect::from_min_size(title_r.min, vec2(c.m.row * 0.8, c.m.row * 0.8));
        c.icon(ir.translate(vec2(0.0, c.m.row * 0.1)), p.icon, c.t.text);
        tl.min.x = ir.right() + c.m.pad;
    }
    c.label(tl, Align2::LEFT_CENTER, &p.title, c.m.font, c.t.text);
    c.hline(
        inner.left(),
        inner.right(),
        title_r.bottom() + c.m.pad * 0.5,
        c.m.line(1.0),
        c.t.dim,
    );
    let vr = Rect::from_min_max(pos2(inner.left(), title_r.bottom() + c.m.pad), inner.max);
    let size = (vr.height() * 0.6).min(c.m.font * 2.6);
    c.label(vr, Align2::LEFT_CENTER, &p.value, size, c.ink(p.ink));
}
