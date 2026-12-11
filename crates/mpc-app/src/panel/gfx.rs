//! The display drawn as graphics, page by page as the device shows them. Pure data in
//! ([`Screen`]), pixels out; nothing here reads the engine.

// Screens are built by the models that fill them and by the tests.
#![allow(dead_code, unused_imports)]

mod common;
mod data;
mod demo;
mod demo_pages;
mod grid;
mod icons;
mod lists;
mod meters;
mod seq;
mod theme;
mod wave;

#[cfg(test)]
mod tests;

use egui::{Painter, Rect, Stroke, StrokeKind};

pub use data::*;
pub use demo::demo;
pub use icons::Icon;
pub use lists::{scroll_top, thumb};
pub use theme::{Ink, Metrics, THEME, Theme};
pub use wave::{Peaks, peaks, view_range};

use common::Ctx;

/// The drawable area inside the bezel of the display at `rect`.
pub fn lcd_rect(rect: Rect, unit: f32) -> Rect {
    let bezel = (unit * 0.8).max(3.0);
    rect.shrink(bezel).shrink(unit * 0.35)
}

/// Bezel, glass and screen, in place of the character display.
pub fn draw(painter: &Painter, rect: Rect, screen: &Screen, unit: f32, recording: bool) {
    let bezel = (unit * 0.8).max(3.0);
    painter.rect_filled(rect, unit, THEME.bezel);
    let glass = rect.shrink(bezel);
    painter.rect_filled(glass, unit * 0.4, THEME.bg);
    if recording {
        painter.rect_stroke(
            rect,
            unit,
            Stroke::new(bezel * 0.6, THEME.red),
            StrokeKind::Inside,
        );
    }
    let lcd = lcd_rect(rect, unit);
    paint(&painter.with_clip_rect(glass), lcd, screen);
}

/// One screen into `rect`.
pub fn paint(painter: &Painter, rect: Rect, screen: &Screen) {
    let c = Ctx::new(painter, rect);
    match screen {
        Screen::Sample(s) => wave::draw(&c, s),
        Screen::Record(s) => meters::draw_record(&c, s),
        Screen::Sequence(s) => seq::draw_seq(&c, s),
        Screen::StepEdit(s) => seq::draw_step(&c, s),
        Screen::List(s) => lists::draw_list(&c, s),
        Screen::NameEntry(s) => lists::draw_name(&c, s),
        Screen::Grid(s) => grid::draw(&c, s),
        Screen::Compressor(s) => meters::draw_compressor(&c, s),
        Screen::Popup { under, popup } => {
            paint(painter, rect, under);
            common::popup(&c, popup);
        }
    }
}
