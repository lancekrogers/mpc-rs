//! Every colour the panel draws with.

use egui::Color32;

use super::model::{Light, Tone};

const fn rgb(r: u8, g: u8, b: u8) -> Color32 {
    Color32::from_rgb(r, g, b)
}

pub const BACKGROUND: Color32 = rgb(14, 14, 16);
pub const CHASSIS: Color32 = rgb(30, 30, 34);
pub const CHASSIS_EDGE: Color32 = rgb(52, 52, 58);
pub const PRINT: Color32 = rgb(210, 210, 214);
pub const PRINT_DIM: Color32 = rgb(120, 120, 128);
pub const WORDMARK: Color32 = rgb(236, 72, 60);

pub const LCD: Color32 = rgb(6, 8, 10);
pub const LCD_BEZEL: Color32 = rgb(60, 62, 68);

pub const PAD: Color32 = rgb(74, 74, 80);
pub const PAD_EDGE: Color32 = rgb(96, 96, 104);
/// Laid over every pad while a pop-up asks a question.
pub const PAD_DIM: Color32 = Color32::from_rgba_premultiplied(0, 0, 0, 170);
pub const PAD_PRESSED: Color32 = rgb(104, 104, 112);
pub const PAD_NAME: Color32 = rgb(238, 238, 240);
pub const PAD_NAME_UNDER_SHIFT: Color32 = rgb(150, 150, 156);
pub const PAD_NUMBER: Color32 = rgb(170, 170, 176);
pub const SELECTED: Color32 = rgb(255, 214, 60);
/// Notes on the status line: read-only, the touch path.
pub const BADGE: Color32 = rgb(255, 170, 30);
pub const COACH: Color32 = rgb(150, 230, 255);
pub const COACH_BG: Color32 = rgb(14, 34, 44);
/// The learning layer: the outline around a lesson step's controls, the dimming laid over the
/// rest, the band under the panel and the "What is this?" card.
pub const LEARN: Color32 = rgb(255, 70, 205);
pub const LEARN_DIM: Color32 = Color32::from_rgba_premultiplied(0, 0, 0, 120);
pub const LEARN_BAND: Color32 = rgb(36, 16, 40);
pub const LEARN_TEXT: Color32 = rgb(250, 238, 250);
pub const LEARN_NOTE: Color32 = rgb(255, 196, 120);
pub const LEARN_DONE: Color32 = rgb(120, 240, 150);
pub const LEARN_BUTTON: Color32 = rgb(84, 34, 92);
/// MENU and the big lists: the sheet, the highlighted row, the row's buttons.
pub const SHEET: Color32 = rgb(22, 24, 28);
pub const SHEET_ON: Color32 = rgb(40, 74, 120);
pub const SHEET_TOOL: Color32 = rgb(30, 110, 60);

/// SHIFT functions: readable even when SHIFT is off, glowing when it is on.
pub const SHIFT_NAME: Color32 = rgb(190, 74, 70);
pub const SHIFT_NAME_ON: Color32 = rgb(255, 70, 60);
pub const SHIFT_ON_BACK: Color32 = rgb(70, 12, 12);

pub const KNOB: Color32 = rgb(52, 52, 58);
pub const KNOB_RIM: Color32 = rgb(90, 90, 98);
pub const KNOB_ARC: Color32 = rgb(60, 150, 255);
pub const KNOB_ARC_ACTIVE: Color32 = rgb(255, 214, 60);
pub const KNOB_TRACK: Color32 = rgb(44, 44, 50);
pub const POINTER: Color32 = rgb(245, 245, 245);

pub const LED_POWER: Color32 = rgb(60, 230, 90);
pub const LED_OFF: Color32 = rgb(40, 52, 42);

pub const REC: Color32 = rgb(235, 40, 40);
pub const REC_DIM: Color32 = rgb(110, 24, 24);
pub const COUNT_IN: Color32 = rgb(255, 170, 30);
/// Sample Record: violet, so a take is never mistaken for SEQ REC.
pub const SAMPLE_REC: Color32 = rgb(170, 80, 245);
pub const SAMPLE_REC_DIM: Color32 = rgb(70, 30, 110);
pub const PLAYING: Color32 = rgb(60, 220, 90);

/// Five LEDs bottom to top, lit and unlit.
pub const METER: [(Color32, Color32); 5] = [
    (rgb(60, 230, 90), rgb(22, 48, 28)),
    (rgb(60, 230, 90), rgb(22, 48, 28)),
    (rgb(60, 230, 90), rgb(22, 48, 28)),
    (rgb(255, 170, 30), rgb(60, 40, 12)),
    (rgb(245, 40, 40), rgb(60, 16, 16)),
];

pub fn tone(t: Tone) -> Color32 {
    match t {
        Tone::Text => rgb(222, 226, 230),
        Tone::Dim => rgb(130, 136, 142),
        Tone::Faint => rgb(58, 62, 68),
        Tone::Black => rgb(0, 0, 0),
        Tone::White => rgb(255, 255, 255),
        Tone::Red => rgb(255, 70, 60),
        Tone::Green => rgb(70, 225, 100),
        Tone::Yellow => rgb(255, 214, 60),
        Tone::Orange => rgb(255, 150, 40),
        Tone::Blue => rgb(70, 160, 255),
        Tone::Cyan => rgb(60, 220, 230),
    }
}

/// Cap fill and text for a button, by its family and light.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cap {
    pub fill: Color32,
    pub text: Color32,
    /// The coloured bar on the record pair, STOP and PLAY.
    pub bar: Option<Color32>,
}

const fn cap(fill: Color32, text: Color32) -> Cap {
    Cap {
        fill,
        text,
        bar: None,
    }
}

pub fn cap_for(id: &str, light: Light) -> Cap {
    let (lit, on, dead) = match id {
        "sample" | "seq" => (
            cap(rgb(222, 222, 226), rgb(10, 10, 12)),
            cap(rgb(62, 62, 68), rgb(240, 240, 244)),
            cap(rgb(34, 34, 38), rgb(92, 92, 98)),
        ),
        "padfx" | "knobfx" => (
            cap(rgb(255, 150, 40), rgb(16, 10, 4)),
            cap(rgb(176, 92, 20), rgb(255, 236, 214)),
            cap(rgb(60, 34, 14), rgb(120, 90, 70)),
        ),
        "chop" | "mute" | "loop" | "16levels" => (
            cap(rgb(70, 160, 255), rgb(4, 10, 20)),
            cap(rgb(26, 74, 150), rgb(222, 238, 255)),
            cap(rgb(16, 28, 52), rgb(78, 96, 130)),
        ),
        "shift" => (
            cap(rgb(220, 36, 36), rgb(255, 255, 255)),
            cap(rgb(48, 48, 54), rgb(238, 238, 242)),
            cap(rgb(34, 34, 38), rgb(92, 92, 98)),
        ),
        _ => (
            cap(rgb(236, 236, 240), rgb(10, 10, 12)),
            cap(rgb(150, 150, 158), rgb(10, 10, 12)),
            cap(rgb(42, 42, 46), rgb(100, 100, 106)),
        ),
    };
    let bar = match id {
        "samplerecord" | "seqrecord" => Some([rgb(255, 40, 40), rgb(200, 30, 30), rgb(70, 20, 20)]),
        "stop" => Some([rgb(255, 255, 255), rgb(230, 230, 230), rgb(80, 80, 84)]),
        "play" => Some([rgb(70, 255, 110), rgb(40, 190, 70), rgb(20, 60, 30)]),
        _ => None,
    };
    let (mut c, i) = match light {
        Light::Lit | Light::Blink => (lit, 0),
        Light::On => (on, 1),
        Light::Dead => (dead, 2),
    };
    c.bar = bar.map(|b| b[i]);
    c
}
