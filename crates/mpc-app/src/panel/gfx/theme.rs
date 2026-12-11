//! Colours and sizes of the graphical display, and the measures derived from its rectangle.

use egui::{Color32, Rect};

const fn rgb(r: u8, g: u8, b: u8) -> Color32 {
    Color32::from_rgb(r, g, b)
}

/// Named colours a screen asks for; the theme turns them into pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Ink {
    #[default]
    Text,
    Dim,
    Faint,
    Accent,
    Blue,
    Green,
    Red,
    Amber,
    Magenta,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sizes {
    /// Text rows the display's height is divided into.
    pub rows: f32,
    /// Monospace characters that must fit across the display.
    pub cols: f32,
    /// Font size as a share of a row.
    pub font_per_row: f32,
    /// The smallest and largest text, in points.
    pub min_font: f32,
    pub max_font: f32,
    /// Advance of one monospace character per point of font size.
    pub char_w: f32,
    /// Frames shown at the deepest zoom.
    pub min_span: usize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Theme {
    pub bezel: Color32,
    pub bg: Color32,
    pub text: Color32,
    pub dim: Color32,
    pub faint: Color32,
    pub line: Color32,
    pub accent: Color32,
    pub wave: Color32,
    pub wave_muted: Color32,
    pub blue: Color32,
    pub green: Color32,
    pub red: Color32,
    pub amber: Color32,
    pub magenta: Color32,
    /// The bar behind a selected row or cell.
    pub select: Color32,
    /// Laid over the waveform outside Start..End.
    pub shade: Color32,
    pub cell: Color32,
    pub cell_on: Color32,
    /// Laid over the screen under a popup.
    pub veil: Color32,
    /// The position box: stopped, playing, armed or counting in, recording.
    pub transport: [Color32; 4],
    pub sizes: Sizes,
}

pub const THEME: Theme = Theme {
    bezel: rgb(60, 62, 68),
    bg: rgb(0, 0, 0),
    text: rgb(236, 236, 238),
    dim: rgb(150, 152, 158),
    faint: rgb(70, 72, 78),
    line: rgb(44, 46, 50),
    accent: rgb(255, 176, 32),
    wave: rgb(250, 184, 24),
    wave_muted: rgb(150, 150, 150),
    blue: rgb(66, 156, 255),
    green: rgb(40, 214, 130),
    red: rgb(240, 52, 60),
    amber: rgb(255, 150, 30),
    magenta: rgb(196, 70, 255),
    select: rgb(58, 58, 62),
    shade: Color32::from_rgba_premultiplied(0, 0, 0, 150),
    cell: rgb(30, 30, 33),
    cell_on: rgb(92, 92, 98),
    veil: Color32::from_rgba_premultiplied(0, 0, 0, 190),
    transport: [
        rgb(26, 26, 30),
        rgb(14, 40, 26),
        rgb(40, 30, 10),
        rgb(70, 10, 12),
    ],
    sizes: Sizes {
        rows: 11.0,
        cols: 40.0,
        font_per_row: 0.72,
        min_font: 10.0,
        max_font: 30.0,
        char_w: 0.62,
        min_span: 64,
    },
};

impl Theme {
    pub fn ink(&self, ink: Ink) -> Color32 {
        match ink {
            Ink::Text => self.text,
            Ink::Dim => self.dim,
            Ink::Faint => self.faint,
            Ink::Accent => self.accent,
            Ink::Blue => self.blue,
            Ink::Green => self.green,
            Ink::Red => self.red,
            Ink::Amber => self.amber,
            Ink::Magenta => self.magenta,
        }
    }
}

/// Sizes for one display rectangle at one pixel density.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Metrics {
    pub rect: Rect,
    /// Body text, in points.
    pub font: f32,
    /// One text row, in points.
    pub row: f32,
    /// Inner margin, in points.
    pub pad: f32,
    /// One physical pixel, in points.
    pub px: f32,
}

impl Metrics {
    pub fn new(rect: Rect, ppp: f32, theme: &Theme) -> Self {
        let s = theme.sizes;
        let by_height = rect.height() / s.rows * s.font_per_row;
        let by_width = rect.width() / (s.cols * s.char_w);
        let font = by_height.min(by_width).clamp(s.min_font, s.max_font);
        let px = 1.0 / ppp.max(0.25);
        Self {
            rect,
            font,
            row: font / s.font_per_row,
            pad: (font * 0.4).max(px * 2.0),
            px,
        }
    }

    /// A line `n` pixels wide, at least one pixel.
    pub fn line(&self, n: f32) -> f32 {
        (n * self.font / 12.0 / self.px).round().max(1.0) * self.px
    }

    /// `v` moved onto the pixel grid.
    pub fn snap(&self, v: f32) -> f32 {
        (v / self.px).round() * self.px
    }

    /// Width of `n` monospace characters at `size` points.
    pub fn chars(&self, n: usize, size: f32) -> f32 {
        n as f32 * size * THEME.sizes.char_w
    }
}
