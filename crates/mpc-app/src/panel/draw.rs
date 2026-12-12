//! Painting the panel from a layout and a view. Reads nothing else.

use egui::{
    Align2, Color32, FontFamily, FontId, Painter, Rect, Shape, Stroke, StrokeKind, pos2, vec2,
};

use super::controls::{button, dial, encoder, fader, pad};
use super::display;
use super::input::PanelInput;
use super::layout::{Kind, Layout};
use super::model::{PanelView, TransportState};
use super::palette as pal;
use super::table::Binding;

/// The smallest text drawn, in points.
pub const MIN_TEXT: f32 = 8.0;

/// A font of at most `max` points in which `text` fits `width`, or None below [`MIN_TEXT`].
pub fn fit(
    painter: &Painter,
    text: &str,
    family: FontFamily,
    max: f32,
    width: f32,
) -> Option<FontId> {
    let probe = FontId::new(max, family.clone());
    let w = painter
        .layout_no_wrap(text.to_string(), probe, Color32::WHITE)
        .size()
        .x;
    let size = if w > width {
        max * width / w * 0.98
    } else {
        max
    };
    (size >= MIN_TEXT).then(|| FontId::new(size, family))
}

pub(super) fn fit_or_min(
    painter: &Painter,
    text: &str,
    family: FontFamily,
    max: f32,
    width: f32,
) -> FontId {
    fit(painter, text, family.clone(), max, width).unwrap_or(FontId::new(MIN_TEXT, family))
}

/// A key spec as printed on a cap: "F1", "^R", "Tab".
pub fn key_label(spec: &str) -> String {
    let (ctrl, rest) = spec
        .strip_prefix("ctrl+")
        .map_or((false, spec), |r| (true, r));
    let (shift, rest) = rest
        .strip_prefix("shift+")
        .map_or((false, rest), |r| (true, r));
    let name = match rest {
        "backspace" => "Bksp".to_string(),
        "enter" => "Enter".to_string(),
        "tab" => "Tab".to_string(),
        "space" => "Space".to_string(),
        "escape" => "Esc".to_string(),
        r if r.starts_with('f') && r.len() > 1 => r.to_uppercase(),
        r => r.to_string(),
    };
    match (ctrl, shift) {
        (true, _) => format!("^{}", name.to_uppercase()),
        (false, true) => format!("S-{name}"),
        _ => name,
    }
}

pub(super) fn primary_key(b: &Binding) -> String {
    b.keys.first().map_or(String::new(), |k| key_label(k))
}

pub fn draw(painter: &Painter, layout: &Layout, view: &PanelView, input: &PanelInput) {
    let u = layout.unit;
    painter.rect_filled(layout.screen, 0.0, pal::BACKGROUND);
    let body = layout
        .controls
        .iter()
        .map(|c| c.rect)
        .chain(layout.regions().into_iter().map(|(_, r)| r))
        .fold(Rect::NOTHING, Rect::union)
        .expand(u * 1.2)
        .intersect(layout.screen);
    painter.rect(
        body,
        u * 2.0,
        pal::CHASSIS,
        Stroke::new(1.0, pal::CHASSIS_EDGE),
        StrokeKind::Inside,
    );

    wordmark(painter, layout.wordmark);
    bank(painter, layout.bank, view);
    transport(painter, layout.transport, view, u);
    let recording = view.transport.state == TransportState::Recording;
    match &view.gfx {
        Some(screen) => super::gfx::draw(painter, layout.display, screen, u, recording),
        None => display::draw(painter, layout.display, &view.display, u, recording),
    }
    meters(painter, layout.meters, view, u);
    if let Some(g) = layout.grille {
        grille(painter, g, u);
    }
    for (r, text) in &layout.headings {
        heading(painter, *r, text);
    }
    for c in &layout.controls {
        let light = view.shown(c.id);
        let held = input.held(c.id);
        match c.kind {
            Kind::Pad(i) => {
                pad(painter, c, i, view, input.pad_held(i), u);
                if view.pads_dim {
                    painter.rect_filled(c.rect, u, pal::PAD_DIM);
                }
            }
            Kind::Button if c.id == "coach" => coach(painter, c.rect, view),
            Kind::Button => button(painter, c, light, held, view.shift, u),
            Kind::Dial => dial(painter, c, view, light, held, u),
            Kind::Encoder => encoder(painter, c, view, light, held, u),
            Kind::Fader => fader(painter, c, layout.fader_info, view, light, held, u),
        }
    }
    status(painter, layout.status, view);
    if let Some(s) = &view.sheet {
        super::sheet::draw(painter, layout, s, input.sheet_offset());
    }
}

fn wordmark(painter: &Painter, r: Rect) {
    let font = fit_or_min(
        painter,
        "mpc-rs",
        FontFamily::Proportional,
        r.height() * 0.95,
        r.width(),
    );
    painter.text(
        r.left_center(),
        Align2::LEFT_CENTER,
        "mpc-rs",
        font.clone(),
        pal::WORDMARK,
    );
    painter.text(
        r.left_center() + vec2(0.6, 0.0),
        Align2::LEFT_CENTER,
        "mpc-rs",
        font,
        pal::WORDMARK,
    );
}

fn bank(painter: &Painter, r: Rect, view: &PanelView) {
    let letter = char::from(b'A' + view.bank.min(7)).to_string();
    let led_r = (r.height() * 0.07).max(3.0);
    let letter_area = Rect::from_min_max(r.min, pos2(r.max.x, r.max.y - led_r * 3.0));
    let font = FontId::proportional(letter_area.height() * 0.95);
    painter.text(
        letter_area.center(),
        Align2::CENTER_CENTER,
        &letter,
        font,
        pal::POINTER,
    );
    let led = pos2(r.center().x, r.bottom() - led_r * 1.5);
    painter.circle_filled(
        led,
        led_r,
        if view.power {
            pal::LED_POWER
        } else {
            pal::LED_OFF
        },
    );
}

/// The transport, impossible to misread: a badge whose colour and words change with the state.
fn transport(painter: &Painter, r: Rect, view: &PanelView, u: f32) {
    let t = &view.transport;
    let wide = r.width() > r.height() * 3.0;
    let badge = if wide {
        Rect::from_min_max(r.min, pos2(r.min.x + r.width() * 0.58, r.max.y))
    } else {
        Rect::from_min_max(r.min, pos2(r.max.x, r.min.y + r.height() * 0.55))
    };
    let (fill, text_col, outline, words) = match t.state {
        TransportState::Stopped => (
            pal::CHASSIS,
            pal::PRINT_DIM,
            pal::CHASSIS_EDGE,
            "STOPPED".to_string(),
        ),
        TransportState::Playing => (
            pal::PLAYING,
            Color32::BLACK,
            pal::PLAYING,
            "PLAYING".to_string(),
        ),
        TransportState::Armed => (
            pal::REC_DIM,
            Color32::WHITE,
            pal::REC,
            "REC ARMED".to_string(),
        ),
        TransportState::CountIn { beat, of } => (
            pal::COUNT_IN,
            Color32::BLACK,
            pal::COUNT_IN,
            format!("COUNT-IN {beat}/{of}"),
        ),
        TransportState::Recording => (pal::REC, Color32::WHITE, pal::REC, "RECORDING".to_string()),
        TransportState::SampleArmed => (
            pal::REC_DIM,
            Color32::WHITE,
            pal::REC,
            "SAMPLE ARMED".to_string(),
        ),
        TransportState::Sampling { seconds } => (
            pal::REC,
            Color32::WHITE,
            pal::REC,
            format!("SAMPLING {}:{:02}", seconds / 60, seconds % 60),
        ),
    };
    let waiting = matches!(
        t.state,
        TransportState::Armed | TransportState::SampleArmed | TransportState::CountIn { .. }
    );
    let (fill, text_col) = if waiting && !view.blink {
        (pal::CHASSIS, outline)
    } else {
        (fill, text_col)
    };
    painter.rect(
        badge,
        u * 0.8,
        fill,
        Stroke::new((u * 0.5).max(2.0), outline),
        StrokeKind::Inside,
    );
    let dot = badge.height() * 0.18;
    let text_left = badge.left() + dot * 4.0;
    let rec_dot = matches!(
        t.state,
        TransportState::Recording
            | TransportState::Armed
            | TransportState::SampleArmed
            | TransportState::Sampling { .. }
    );
    if rec_dot {
        let c = pos2(badge.left() + dot * 2.2, badge.center().y);
        if matches!(
            t.state,
            TransportState::Recording | TransportState::Sampling { .. }
        ) {
            painter.circle_filled(c, dot, Color32::WHITE);
        } else {
            painter.circle_stroke(c, dot, Stroke::new(2.0, Color32::WHITE));
        }
    } else if t.state == TransportState::Playing {
        let c = pos2(badge.left() + dot * 2.2, badge.center().y);
        let tri = vec![
            c + vec2(-dot * 0.8, -dot),
            c + vec2(-dot * 0.8, dot),
            c + vec2(dot, 0.0),
        ];
        painter.add(Shape::convex_polygon(tri, Color32::BLACK, Stroke::NONE));
    }
    let w = badge.right() - text_left - dot;
    let font = fit_or_min(
        painter,
        &words,
        FontFamily::Proportional,
        badge.height() * 0.55,
        w,
    );
    painter.text(
        pos2(text_left, badge.center().y),
        Align2::LEFT_CENTER,
        &words,
        font.clone(),
        text_col,
    );
    painter.text(
        pos2(text_left + 0.7, badge.center().y),
        Align2::LEFT_CENTER,
        &words,
        font,
        text_col,
    );

    let rest = if wide {
        Rect::from_min_max(pos2(badge.max.x + u, r.min.y), r.max)
    } else {
        Rect::from_min_max(pos2(r.min.x, badge.max.y + u * 0.4), r.max)
    };
    let line_h = rest.height() / 2.0;
    let pos_font = fit_or_min(
        painter,
        &t.position,
        FontFamily::Monospace,
        line_h * 0.9,
        rest.width(),
    );
    painter.text(
        rest.left_top(),
        Align2::LEFT_TOP,
        &t.position,
        pos_font,
        pal::PRINT,
    );
    let info = format!("{}   {}", t.sequence, t.bpm);
    let info_font = fit_or_min(
        painter,
        &info,
        FontFamily::Proportional,
        line_h * 0.75,
        rest.width(),
    );
    painter.text(
        pos2(rest.left(), rest.bottom()),
        Align2::LEFT_BOTTOM,
        &info,
        info_font,
        pal::PRINT_DIM,
    );
}

/// Five LEDs a channel, bottom to top: three green, orange, red.
fn meters(painter: &Painter, r: Rect, view: &PanelView, u: f32) {
    const AT_DB: [f32; 5] = [-36.0, -24.0, -12.0, -6.0, -1.0];
    let m = view.meters;
    let chans: Vec<(&str, f32)> = match m.input {
        Some(p) => vec![("IN", p)],
        None => vec![("L", m.left), ("R", m.right)],
    };
    let label_h = (u * 2.5).max(MIN_TEXT * 1.2);
    let col_w = r.width() / chans.len() as f32;
    let led_area_h = r.height() - label_h;
    let pitch = led_area_h / 5.0;
    for (ci, (name, peak)) in chans.iter().enumerate() {
        let db = if *peak > 0.0 {
            20.0 * peak.log10()
        } else {
            -96.0
        };
        let cx = r.left() + col_w * (ci as f32 + 0.5);
        let w = (col_w * 0.6).min(pitch * 1.4);
        for (i, (on, off)) in pal::METER.iter().enumerate() {
            let y = r.top() + led_area_h - pitch * (i as f32 + 0.5);
            let led = Rect::from_center_size(pos2(cx, y), vec2(w, pitch * 0.55));
            painter.rect_filled(led, u * 0.3, if db >= AT_DB[i] { *on } else { *off });
        }
        let font = FontId::proportional((label_h * 0.7).max(MIN_TEXT));
        painter.text(
            pos2(cx, r.bottom()),
            Align2::CENTER_BOTTOM,
            *name,
            font,
            pal::PRINT_DIM,
        );
    }
}

fn grille(painter: &Painter, r: Rect, u: f32) {
    painter.rect_filled(r, u, pal::CHASSIS_EDGE.gamma_multiply(0.5));
    let pitch = (u * 2.2).max(6.0);
    let cols = (r.width() / pitch).floor() as usize;
    let rows = (r.height() / pitch).floor() as usize;
    let off = vec2(
        (r.width() - (cols as f32 - 1.0) * pitch) / 2.0,
        (r.height() - (rows as f32 - 1.0) * pitch) / 2.0,
    );
    for y in 0..rows {
        for x in 0..cols {
            let c = r.min + off + vec2(x as f32 * pitch, y as f32 * pitch);
            painter.circle_filled(c, pitch * 0.22, pal::BACKGROUND);
        }
    }
}

fn heading(painter: &Painter, r: Rect, text: &str) {
    let font = fit_or_min(
        painter,
        text,
        FontFamily::Proportional,
        r.height() * 0.9,
        r.width() * 0.6,
    );
    let galley = painter.layout_no_wrap(text.to_string(), font.clone(), pal::PRINT);
    let half = galley.size().x / 2.0 + r.height() * 0.4;
    let y = r.center().y;
    let stroke = Stroke::new(1.0, pal::PRINT_DIM);
    painter.line_segment([pos2(r.left(), y), pos2(r.center().x - half, y)], stroke);
    painter.line_segment([pos2(r.center().x + half, y), pos2(r.right(), y)], stroke);
    painter.text(r.center(), Align2::CENTER_CENTER, text, font, pal::PRINT);
}

/// The next step in plain words, bright on the panel's edge so it is read at a glance.
/// The coach line's font in `r`, or None when `text` would not fit at a readable size.
pub(crate) fn coach_font(painter: &Painter, r: Rect, text: &str) -> Option<FontId> {
    let room = r.width() - r.height() * 1.3;
    fit(
        painter,
        text,
        FontFamily::Proportional,
        r.height() * 0.8,
        room,
    )
}

fn coach(painter: &Painter, r: Rect, view: &PanelView) {
    let Some(text) = &view.coach else {
        return;
    };
    let font = coach_font(painter, r, text).unwrap_or(FontId::proportional(MIN_TEXT));
    painter.rect_filled(r, r.height() * 0.2, pal::COACH_BG);
    let (h, c) = (
        r.height() * 0.25,
        pos2(r.left() + r.height() * 0.5, r.center().y),
    );
    painter.add(egui::Shape::convex_polygon(
        vec![c + vec2(-h, -h), c + vec2(h, 0.0), c + vec2(-h, h)],
        pal::COACH,
        egui::Stroke::NONE,
    ));
    painter.with_clip_rect(r).text(
        pos2(r.left() + r.height(), r.center().y),
        Align2::LEFT_CENTER,
        text,
        font,
        pal::COACH,
    );
}

fn status(painter: &Painter, r: Rect, view: &PanelView) {
    let font = FontId::proportional((r.height() * 0.85).max(MIN_TEXT));
    let right = format!(
        "{}  {}",
        view.project,
        if view.shift { "SHIFT ON" } else { "" }
    );
    let mut rw = painter
        .layout_no_wrap(right.clone(), font.clone(), pal::PRINT)
        .size()
        .x;
    if !view.badges.is_empty() {
        let badges = format!("{}  ", view.badges.join("  "));
        let at = pos2(r.right() - rw, r.center().y);
        let rect = painter.text(at, Align2::RIGHT_CENTER, badges, font.clone(), pal::BADGE);
        rw += rect.width();
    }
    let left = Rect::from_min_max(r.min, pos2(r.max.x - rw - 8.0, r.max.y));
    painter.with_clip_rect(left).text(
        r.left_center(),
        Align2::LEFT_CENTER,
        &view.status,
        font.clone(),
        pal::PRINT,
    );
    let colour = if view.shift {
        pal::SHIFT_NAME_ON
    } else {
        pal::PRINT_DIM
    };
    painter.text(r.right_center(), Align2::RIGHT_CENTER, right, font, colour);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::panel::layout::tests::SIZES;
    use crate::panel::table::{by_id, pad_binding};
    use egui::Pos2;
    use egui::{Context, RawInput};

    #[test]
    fn every_printed_name_fits_its_control_at_a_readable_size() {
        let ctx = Context::default();
        for (w, h) in SIZES {
            let screen = Rect::from_min_size(Pos2::ZERO, vec2(w, h));
            let raw = || RawInput {
                screen_rect: Some(screen),
                ..RawInput::default()
            };
            ctx.run_ui(raw(), |_| {}).drop_without_applying_deltas();
            let mut misfits = Vec::new();
            ctx.run_ui(raw(), |ui| {
                let p = ui.painter();
                let l = Layout::new(screen);
                let u = l.unit;
                for c in &l.controls {
                    let Some(b) = by_id(c.id) else { continue };
                    let mut names = vec![];
                    let width = match c.kind {
                        Kind::Button => {
                            names.push(b.label);
                            names.extend(b.shift_label);
                            c.rect.width() - u * 3.0
                        }
                        Kind::Pad(i) => {
                            let pb = pad_binding(i);
                            names.push(pb.short.unwrap_or(""));
                            c.rect.width() - u * 2.4
                        }
                        _ => continue,
                    };
                    for name in names {
                        if fit(p, name, FontFamily::Proportional, MIN_TEXT, width).is_none() {
                            misfits.push(format!("{} {name:?} at {w}x{h}", c.id));
                        }
                    }
                }
            })
            .drop_without_applying_deltas();
            assert!(misfits.is_empty(), "{misfits:?}");
            ctx.run_ui(raw(), |ui| {
                let long = "A NAME FAR TOO LONG FOR THIS";
                assert!(
                    fit(ui.painter(), long, FontFamily::Proportional, MIN_TEXT, 10.0).is_none()
                );
            })
            .drop_without_applying_deltas();
        }
    }

    #[test]
    fn keys_print_short() {
        assert_eq!(key_label("ctrl+r"), "^R");
        assert_eq!(key_label("shift+f1"), "S-F1");
        assert_eq!(key_label("backspace"), "Bksp");
        assert_eq!(key_label("f10"), "F10");
        assert_eq!(key_label(";"), ";");
    }
}
