//! The learning layer drawn around the device: a lesson step's controls outlined with a pulse
//! and the rest a little dim (still usable), the lesson band beside or under the panel, and the
//! "What is this?" card over the display.

use egui::Galley;
use egui::text::{LayoutJob, TextFormat};
use egui::{Align2, Color32, FontFamily, FontId, Painter, Rect, Stroke, StrokeKind, pos2, vec2};
use std::sync::Arc;

use super::layout::{BAND_BUTTONS, Kind, Layout};
use super::model::{Band, Card, PanelView};
use super::palette as pal;

/// The outline's width in points at the low and the high of its pulse.
const OUTLINE: (f32, f32) = (3.0, 6.0);

/// Where a highlighted name is on the panel: a control, or a region.
pub fn target(layout: &Layout, id: &str) -> Option<Rect> {
    match id {
        "display" => Some(layout.display),
        "transport" => Some(layout.transport),
        "status" => Some(layout.status),
        _ => layout.get(id).map(|c| c.rect),
    }
}

/// As `target`, where the screen's list is the big list over the pads when one shows.
pub fn target_in(layout: &Layout, view: &PanelView, id: &str) -> Option<Rect> {
    match (&view.sheet, id) {
        (Some(s), "display") => Some(super::sheet::area(layout, s.kind)),
        _ => target(layout, id),
    }
}

/// The ring an outlined control gets: just outside it, so the control itself shows.
pub fn ring(layout: &Layout, r: Rect) -> Rect {
    r.expand((layout.unit * 0.5).max(3.0))
}

/// Dims what the step does not need.
pub fn dim(painter: &Painter, layout: &Layout, view: &PanelView) {
    let l = &view.learn;
    if l.highlight.is_empty() {
        return;
    }
    let u = layout.unit;
    for c in &layout.controls {
        if BAND_BUTTONS.contains(&c.id) || l.highlight.contains(&c.id) {
            continue;
        }
        let round = if matches!(c.kind, Kind::Pad(_)) {
            u
        } else {
            u * 0.6
        };
        painter.rect_filled(c.rect, round, pal::LEARN_DIM);
    }
}

/// Outlines what the step needs, over a big list when one shows (but not round what it
/// covers).
pub fn outline(painter: &Painter, layout: &Layout, view: &PanelView) {
    let l = &view.learn;
    let u = layout.unit;
    let sheet = view
        .sheet
        .as_ref()
        .map(|s| super::sheet::area(layout, s.kind));
    let width = OUTLINE.0 + (OUTLINE.1 - OUTLINE.0) * l.pulse.clamp(0.0, 1.0);
    for id in &l.highlight {
        let Some(r) = target_in(layout, view, id) else {
            continue;
        };
        if *id != "display" && sheet.is_some_and(|s| s.intersects(r)) {
            continue;
        }
        let ring = ring(layout, r);
        painter.rect_stroke(
            ring.expand(width),
            u,
            Stroke::new(width * 1.6, pal::LEARN.gamma_multiply(0.25)),
            StrokeKind::Inside,
        );
        painter.rect_stroke(ring, u, Stroke::new(width, pal::LEARN), StrokeKind::Outside);
    }
}

fn wrapped(painter: &Painter, text: &str, size: f32, colour: Color32, width: f32) -> Arc<Galley> {
    let mut job = LayoutJob::single_section(
        text.to_string(),
        TextFormat::simple(FontId::new(size, FontFamily::Proportional), colour),
    );
    job.wrap.max_width = width;
    painter.layout_job(job)
}

/// The biggest size from `max` down to `min` at which `text` wraps into `width` within
/// `lines` lines; `min` when none does.
fn fitting(painter: &Painter, text: &str, max: f32, min: f32, width: f32, lines: usize) -> f32 {
    let mut size = max;
    while size > min {
        let g = wrapped(painter, text, size, Color32::WHITE, width);
        if g.rows.len() <= lines {
            return size;
        }
        size -= 1.0;
    }
    min
}

/// `text` wrapped at the biggest size from `max` down to `min` that fits `width` x `height`.
fn boxed(
    painter: &Painter,
    text: &str,
    (max, min): (f32, f32),
    colour: Color32,
    width: f32,
    height: f32,
) -> Arc<Galley> {
    let mut size = max;
    loop {
        let g = wrapped(painter, text, size, colour, width);
        if g.size().y <= height || size <= min {
            return g;
        }
        size -= 1.0;
    }
}

/// The band: the lesson and step, what to do and why (or what just happened), and what the
/// last press did when it was not the step's; Back, Skip and Quit on its buttons.
pub fn band(painter: &Painter, layout: &Layout, band: &Band) {
    let (Some(area), Some(text)) = (layout.band, layout.band_text()) else {
        return;
    };
    painter.rect_filled(area, 0.0, pal::LEARN_BAND);
    let edge = if area.top() > layout.screen.top() {
        [area.left_top(), area.right_top()]
    } else {
        [area.left_top(), area.left_bottom()]
    };
    painter.line_segment(edge, Stroke::new(2.0, pal::LEARN));
    let clip = painter.with_clip_rect(text);
    let w = text.width();
    let h = text.height();
    let title = boxed(painter, &band.title, (15.0, 11.0), pal::LEARN, w, h * 0.3);
    let title_h = title.size().y;
    clip.galley(text.left_top(), title, pal::LEARN);
    let colour = if band.done {
        pal::LEARN_DONE
    } else {
        pal::LEARN_TEXT
    };
    let room = h - title_h - 8.0;
    let note = (!band.note.is_empty()).then(|| {
        boxed(
            painter,
            &band.note,
            (16.0, 11.0),
            pal::LEARN_NOTE,
            w,
            room * 0.4,
        )
    });
    let note_h = note.as_ref().map_or(0.0, |g| g.size().y + 8.0);
    let body = boxed(
        painter,
        &band.text,
        ((room * 0.4).clamp(14.0, 28.0).min(w / 7.0).max(12.0), 12.0),
        colour,
        w,
        room - note_h,
    );
    let body_top = text.top() + title_h + 8.0;
    let body_h = body.size().y;
    clip.galley(pos2(text.left(), body_top), body, colour);
    if let Some(g) = note {
        clip.galley(
            pos2(text.left(), body_top + body_h + 8.0),
            g,
            pal::LEARN_NOTE,
        );
    }
    for (id, word) in BAND_BUTTONS.iter().zip(&band.buttons) {
        let Some(c) = layout.get(id) else { continue };
        if word.is_empty() {
            continue;
        }
        painter.rect(
            c.rect,
            6.0,
            pal::LEARN_BUTTON,
            Stroke::new(1.5, pal::LEARN),
            StrokeKind::Inside,
        );
        let size = super::draw::fit_or_min(
            painter,
            word,
            FontFamily::Proportional,
            (c.rect.height() * 0.36).min(17.0),
            c.rect.width() - 10.0,
        );
        painter.text(
            c.rect.center(),
            Align2::CENTER_CENTER,
            word,
            size,
            pal::LEARN_TEXT,
        );
    }
}

/// The explanation over the display: the control's name, then what it does.
pub fn card(painter: &Painter, layout: &Layout, card: &Card) {
    let r = layout.display.shrink(layout.unit * 0.6);
    painter.rect(
        r,
        layout.unit,
        pal::LEARN_BAND,
        Stroke::new(2.0, pal::LEARN),
        StrokeKind::Inside,
    );
    let inner = r.shrink2(vec2(r.width() * 0.04, r.height() * 0.08));
    let title_size = (inner.height() * 0.2).clamp(12.0, 24.0);
    let title = painter.text(
        inner.left_top(),
        Align2::LEFT_TOP,
        &card.title,
        FontId::proportional(title_size),
        pal::LEARN,
    );
    let body = Rect::from_min_max(pos2(inner.left(), title.bottom() + 4.0), inner.max);
    let text = card.lines.join("\n");
    let max = (body.height() / (card.lines.len().max(1) as f32 * 1.6)).clamp(11.0, 20.0);
    let rows = card.lines.len() + 3;
    let size = fitting(painter, &text, max, 10.0, body.width(), rows);
    let g = wrapped(painter, &text, size, pal::LEARN_TEXT, body.width());
    painter
        .with_clip_rect(body)
        .galley(body.left_top(), g, pal::LEARN_TEXT);
}
