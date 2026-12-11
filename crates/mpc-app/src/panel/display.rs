//! The display: B1-B3 tabs over a monospace character grid, as the terminal app draws it.

use egui::{Align2, Color32, FontId, Painter, Rect, Stroke, StrokeKind, pos2, vec2};

use super::model::{Display, Tone};
use super::palette::{self, tone};

/// Width of one monospace character per point of font size.
pub fn char_ratio(painter: &Painter) -> f32 {
    let probe = 20.0;
    let w = painter
        .layout_no_wrap("0".repeat(10), FontId::monospace(probe), Color32::WHITE)
        .size()
        .x;
    w / 10.0 / probe
}

/// Font size that fits `cols` x `rows` cells (plus the tab row) inside `inner`.
pub fn grid_font(painter: &Painter, inner: Rect, cols: usize, rows: usize) -> f32 {
    let by_width = inner.width() / (cols.max(1) as f32 * char_ratio(painter));
    let by_height = inner.height() / ((rows + 1) as f32 * 1.15);
    by_width.min(by_height)
}

pub fn draw(painter: &Painter, rect: Rect, d: &Display, unit: f32, recording: bool) {
    let edge = if recording {
        palette::REC
    } else {
        palette::LCD_BEZEL
    };
    let bezel = (unit * 0.8).max(3.0);
    painter.rect_filled(rect, unit, palette::LCD_BEZEL);
    let lcd = rect.shrink(bezel);
    painter.rect_filled(lcd, unit * 0.4, palette::LCD);
    if recording {
        painter.rect_stroke(
            rect,
            unit,
            Stroke::new(bezel * 0.6, edge),
            StrokeKind::Inside,
        );
    }
    let inner = lcd.shrink(unit * 0.6);
    let size = grid_font(painter, inner, d.cols, d.rows);
    let cw = size * char_ratio(painter);
    let row_h = inner.height() / (d.rows + 1) as f32;
    let font = FontId::monospace(size);
    let grid_w = cw * d.cols as f32;
    let left = inner.center().x - grid_w / 2.0;

    let tab_w = grid_w / 3.0;
    for (i, tab) in d.tabs.iter().enumerate() {
        let r = Rect::from_min_size(
            pos2(left + i as f32 * tab_w, inner.top()),
            vec2(tab_w, row_h),
        )
        .shrink2(vec2(cw * 0.5, row_h * 0.08));
        let (bg, fg) = if tab.active {
            (tone(Tone::Text), tone(Tone::Black))
        } else {
            (tone(Tone::Faint), tone(Tone::Text))
        };
        painter.rect_filled(r, size * 0.2, bg);
        painter.with_clip_rect(r).text(
            r.center(),
            Align2::CENTER_CENTER,
            &tab.label,
            font.clone(),
            fg,
        );
    }

    let clip = painter.with_clip_rect(Rect::from_min_size(
        pos2(left, inner.top()),
        vec2(grid_w, inner.height()),
    ));
    for (row, line) in d.lines.iter().take(d.rows).enumerate() {
        let y = inner.top() + (row + 1) as f32 * row_h;
        let mut col = 0usize;
        let mut run: Option<(Tone, usize, usize)> = None;
        let fill = |run: Option<(Tone, usize, usize)>| {
            if let Some((bg, from, to)) = run
                && from < d.cols
            {
                let x = left + from as f32 * cw;
                let w = (to.min(d.cols) - from) as f32 * cw;
                clip.rect_filled(
                    Rect::from_min_size(pos2(x, y), vec2(w, row_h)),
                    0.0,
                    tone(bg),
                );
            }
        };
        for span in &line.0 {
            let n = span.text.chars().count();
            run = match (run, span.bg) {
                (Some((bg, from, _)), Some(b)) if bg == b => Some((bg, from, col + n)),
                (r, b) => {
                    fill(r);
                    b.map(|b| (b, col, col + n))
                }
            };
            col += n;
        }
        fill(run);
        col = 0;
        for span in &line.0 {
            let n = span.text.chars().count();
            if col >= d.cols {
                break;
            }
            let x = left + col as f32 * cw;
            if !span.text.trim().is_empty() {
                let text: String = span.text.chars().take(d.cols - col).collect();
                let pos = pos2(x, y + row_h / 2.0);
                clip.text(pos, Align2::LEFT_CENTER, &text, font.clone(), tone(span.fg));
                if span.bold {
                    clip.text(
                        pos + vec2(size * 0.06, 0.0),
                        Align2::LEFT_CENTER,
                        &text,
                        font.clone(),
                        tone(span.fg),
                    );
                }
            }
            col += n;
        }
    }
}
