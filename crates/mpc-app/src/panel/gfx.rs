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
pub use lists::{ListRows, scroll_top, thumb};
pub use theme::{Ink, Metrics, THEME, Theme};
pub use wave::{Peaks, peaks, view_range};

use common::Ctx;

/// The drawable area inside the bezel of the display at `rect`.
pub fn lcd_rect(rect: Rect, unit: f32) -> Rect {
    let bezel = (unit * 0.8).max(3.0);
    rect.shrink(bezel).shrink(unit * 0.35)
}

/// The rows of the list `screen` shows on the display at `rect`, as [`draw`] places them;
/// None when it shows no list (or a popup covers it).
pub fn list_rows(rect: Rect, unit: f32, ppp: f32, screen: &Screen) -> Option<ListRows> {
    let Screen::List(s) = screen else {
        return None;
    };
    let m = Metrics::new(lcd_rect(rect, unit), ppp, &THEME);
    Some(lists::list_rows(&m, s))
}

/// A list's first shown row, kept from frame to frame so that the list moves only when the
/// highlight would leave it. A list of another length starts from the top.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ListTop {
    pub top: usize,
    len: usize,
}

impl ListTop {
    /// Sets the first row `screen` shows from the last one drawn, and keeps it.
    pub fn keep(&mut self, rect: Rect, unit: f32, ppp: f32, screen: &mut Screen) {
        match screen {
            Screen::List(s) => {
                if s.rows.len() != self.len {
                    *self = Self {
                        top: 0,
                        len: s.rows.len(),
                    };
                }
                s.top = self.top;
                let m = Metrics::new(lcd_rect(rect, unit), ppp, &THEME);
                self.top = lists::list_rows(&m, s).top;
                s.top = self.top;
            }
            Screen::Popup { under, .. } => self.keep(rect, unit, ppp, under),
            _ => *self = Self::default(),
        }
    }

    /// The first row last drawn, without moving it.
    pub fn apply(&self, screen: &mut Screen) {
        match screen {
            Screen::List(s) if s.rows.len() == self.len => s.top = self.top,
            Screen::Popup { under, .. } => self.apply(under),
            _ => {}
        }
    }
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
