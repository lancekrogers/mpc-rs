//! Painting the controls: button caps, knobs, the encoder, the fader and the pads.

use std::f32::consts::PI;

use egui::{
    Align2, Color32, FontFamily, FontId, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, pos2, vec2,
};

use super::draw::{MIN_TEXT, fit, fit_or_min, primary_key};
use super::layout::Placed;
use super::model::{Light, PanelView, Tone};
use super::palette::{self as pal, tone};
use super::table::{Group, by_id, pad_binding};

/// The word printed on a cap where the panel names a control differently from the table.
pub fn cap_label(id: &str, label: &'static str) -> &'static str {
    match id {
        "inputpick" => "SETTINGS",
        "help" => "MENU",
        "explain" => "?",
        _ => label,
    }
}

pub(super) fn button(painter: &Painter, c: &Placed, light: Light, held: bool, shift: bool, u: f32) {
    let Some(b) = by_id(c.id) else { return };
    let cap = pal::cap_for(c.id, light);
    let under = b.group != Group::Screen;
    let split = c.rect.top() + c.rect.height() * if under { 0.6 } else { 1.0 };
    let mut r = Rect::from_min_max(c.rect.min, pos2(c.rect.max.x, split));
    if held {
        r = r.shrink(u * 0.25);
    }
    let fill = if held {
        cap.fill.gamma_multiply(0.75)
    } else {
        cap.fill
    };
    painter.rect_filled(r, u * 0.6, fill);
    let mut inner = r.shrink2(vec2(u * 0.8, u * 0.2));
    if let Some(bar) = cap.bar {
        let strip = Rect::from_min_size(
            r.min + vec2(u * 0.5, r.height() * 0.2),
            vec2(u, r.height() * 0.6),
        );
        painter.rect_filled(strip, u * 0.3, bar);
        inner.min.x = strip.max.x + u * 0.6;
    }
    let key = primary_key(b);
    let label = cap_label(c.id, b.label);
    let size = (inner.height() * 0.7).min(u * 3.4);
    let label_font = fit_or_min(
        painter,
        label,
        FontFamily::Proportional,
        size,
        inner.width(),
    );
    let label_w = painter
        .layout_no_wrap(label.to_string(), label_font.clone(), cap.text)
        .size()
        .x;
    painter.text(
        inner.left_center(),
        Align2::LEFT_CENTER,
        label,
        label_font,
        cap.text,
    );
    let key_font = FontId::proportional((size * 0.7).max(MIN_TEXT));
    let key_w = painter
        .layout_no_wrap(key.clone(), key_font.clone(), cap.text)
        .size()
        .x;
    if light != Light::Dead && !key.is_empty() && label_w + key_w + u <= inner.width() {
        painter.text(
            inner.right_center(),
            Align2::RIGHT_CENTER,
            &key,
            key_font,
            cap.text.gamma_multiply(0.6),
        );
    }
    if !under {
        return;
    }
    let low = Rect::from_min_max(pos2(c.rect.min.x + u * 0.4, split), c.rect.max);
    let (text, on) = match (b.shift_label, c.id) {
        (Some(s), _) => (s, shift && light != Light::Dead),
        (None, "shift") => (if shift { "ON: red names" } else { "red names" }, shift),
        (None, _) => return,
    };
    let font = fit_or_min(
        painter,
        text,
        FontFamily::Proportional,
        (low.height() * 0.8).min(u * 2.8),
        low.width(),
    );
    let colour = match (light, on) {
        (Light::Dead, _) => pal::SHIFT_NAME.gamma_multiply(0.45),
        (_, true) => pal::SHIFT_NAME_ON,
        _ => pal::SHIFT_NAME,
    };
    if on {
        let w = painter
            .layout_no_wrap(text.to_string(), font.clone(), colour)
            .size()
            .x;
        let back = Rect::from_min_size(
            low.min - vec2(u * 0.3, 0.0),
            vec2(w + u * 0.6, low.height()),
        );
        painter.rect_filled(back, u * 0.3, pal::SHIFT_ON_BACK);
    }
    painter.text(low.left_center(), Align2::LEFT_CENTER, text, font, colour);
}

/// A round knob: value arc over a 270-degree sweep, a pointer, and its caption under it.
fn knob_face(painter: &Painter, centre: Pos2, radius: f32, value: f32, live: bool, active: bool) {
    let start = PI * 0.75;
    let sweep = PI * 1.5;
    let arc = |from: f32, to: f32| -> Vec<Pos2> {
        let n = 32;
        (0..=n)
            .map(|i| {
                let a = from + (to - from) * i as f32 / n as f32;
                centre + vec2(a.cos(), a.sin()) * radius
            })
            .collect()
    };
    let w = (radius * 0.16).max(2.0);
    painter.add(Shape::line(
        arc(start, start + sweep),
        Stroke::new(w, pal::KNOB_TRACK),
    ));
    let v = value.clamp(0.0, 1.0);
    let colour = if !live {
        pal::KNOB_TRACK
    } else if active {
        pal::KNOB_ARC_ACTIVE
    } else {
        pal::KNOB_ARC
    };
    if v > 0.0 {
        painter.add(Shape::line(
            arc(start, start + sweep * v),
            Stroke::new(w, colour),
        ));
    }
    let body = radius * 0.78;
    painter.circle(centre, body, pal::KNOB, Stroke::new(1.5, pal::KNOB_RIM));
    let a = start + sweep * v;
    let tip = centre + vec2(a.cos(), a.sin()) * body * 0.85;
    let ptr = if live { pal::POINTER } else { pal::PRINT_DIM };
    painter.line_segment(
        [centre + (tip - centre) * 0.3, tip],
        Stroke::new((radius * 0.12).max(2.0), ptr),
    );
}

/// "K1 Start  0.000" on one line when it fits, else the name over the value.
fn caption(painter: &Painter, r: Rect, u: f32, name: &str, value: &str, colour: Color32) {
    let one = (r.height() * 0.7).min(u * 2.8).max(MIN_TEXT);
    let size = (r.height() * 0.45).min(u * 2.8).max(MIN_TEXT);
    let full = format!("{name}  {value}");
    if r.width() >= u * 24.0
        && let Some(font) = fit(painter, &full, FontFamily::Proportional, one, r.width())
        && font.size >= one * 0.95
    {
        painter.text(
            r.left_center(),
            Align2::LEFT_CENTER,
            name,
            font.clone(),
            colour,
        );
        painter.text(
            r.right_center(),
            Align2::RIGHT_CENTER,
            value,
            font,
            pal::PRINT_DIM,
        );
        return;
    }
    let top = Rect::from_min_max(r.min, pos2(r.max.x, r.center().y));
    let low = Rect::from_min_max(pos2(r.min.x, r.center().y), r.max);
    let font = fit_or_min(painter, name, FontFamily::Proportional, size, r.width());
    painter.text(top.center(), Align2::CENTER_CENTER, name, font, colour);
    let font = fit_or_min(painter, value, FontFamily::Proportional, size, r.width());
    painter.text(
        low.center(),
        Align2::CENTER_CENTER,
        value,
        font,
        pal::PRINT_DIM,
    );
}

pub(super) fn dial(
    painter: &Painter,
    c: &Placed,
    view: &PanelView,
    light: Light,
    held: bool,
    u: f32,
) {
    let d = view.dial(c.id);
    let b = by_id(c.id);
    let r = c.rect;
    let cap_h = r.height() * 0.34;
    let face = Rect::from_min_max(r.min, pos2(r.max.x, r.max.y - cap_h));
    let radius = face.width().min(face.height()) * 0.47;
    let live = light != Light::Dead;
    knob_face(
        painter,
        face.center(),
        radius,
        d.value,
        live,
        d.active || held,
    );
    let name = match c.id {
        "mainvolume" => "VOL".to_string(),
        _ => format!("{} {}", b.map_or("", |b| b.label), d.label),
    };
    let colour = if !live {
        pal::PRINT_DIM
    } else if held || d.active {
        pal::SELECTED
    } else {
        pal::PRINT
    };
    let under = Rect::from_min_max(pos2(r.min.x, face.max.y), r.max);
    caption(painter, under, u, &name, &d.display, colour);
}

pub(super) fn encoder(
    painter: &Painter,
    c: &Placed,
    view: &PanelView,
    light: Light,
    held: bool,
    u: f32,
) {
    let d = view.dial(c.id);
    let r = c.rect;
    let cap_h = r.height() * 0.3;
    let face = Rect::from_min_max(r.min, pos2(r.max.x, r.max.y - cap_h));
    let radius = face.width().min(face.height()) * 0.46;
    let centre = face.center();
    let live = light != Light::Dead;
    painter.circle(
        centre,
        radius,
        pal::KNOB,
        Stroke::new(2.0, if held { pal::SELECTED } else { pal::KNOB_RIM }),
    );
    for i in 0..24 {
        let a = i as f32 / 24.0 * PI * 2.0;
        let dir = vec2(a.cos(), a.sin());
        painter.line_segment(
            [centre + dir * radius * 0.82, centre + dir * radius * 0.95],
            Stroke::new(1.0, pal::KNOB_RIM),
        );
    }
    painter.circle_filled(
        centre,
        radius * 0.34,
        if held { pal::KNOB_RIM } else { pal::KNOB_TRACK },
    );
    let tri = radius * 0.16;
    let mark = if live { pal::POINTER } else { pal::PRINT_DIM };
    for s in [-1.0f32, 1.0] {
        let tip = centre + vec2(s * radius * 0.68, 0.0);
        let pts = vec![
            tip,
            tip + vec2(-s * tri * 1.4, -tri),
            tip + vec2(-s * tri * 1.4, tri),
        ];
        painter.add(Shape::convex_polygon(pts, mark, Stroke::NONE));
    }
    let colour = if live { pal::PRINT } else { pal::PRINT_DIM };
    let under = Rect::from_min_max(pos2(r.min.x, face.max.y), r.max);
    caption(painter, under, u, "ENC", &d.label, colour);
}

pub(super) fn fader(
    painter: &Painter,
    c: &Placed,
    info: Option<Rect>,
    view: &PanelView,
    light: Light,
    held: bool,
    u: f32,
) {
    let d = view.dial(c.id);
    let r = c.rect;
    let live = light != Light::Dead;
    let v = d.value.clamp(0.0, 1.0);
    let horizontal = r.width() > r.height();
    let handle_col = if held {
        pal::SELECTED
    } else if live {
        pal::PRINT
    } else {
        pal::PRINT_DIM
    };
    if horizontal {
        let label = format!("FADER {} {}", d.label, d.display);
        let label_w = r.width() * 0.34;
        let font = fit_or_min(
            painter,
            &label,
            FontFamily::Proportional,
            r.height() * 0.5,
            label_w,
        );
        painter.text(
            r.left_center(),
            Align2::LEFT_CENTER,
            &label,
            font,
            if live { pal::PRINT } else { pal::PRINT_DIM },
        );
        let track = Rect::from_min_max(
            pos2(r.left() + label_w + u, r.center().y - u * 0.5),
            pos2(r.right() - u * 2.0, r.center().y + u * 0.5),
        );
        painter.rect_filled(track, u * 0.5, pal::KNOB_TRACK);
        let x = track.left() + track.width() * v;
        let handle = Rect::from_center_size(pos2(x, r.center().y), vec2(u * 3.0, r.height() * 0.9));
        painter.rect_filled(handle, u * 0.5, handle_col);
    } else {
        let track = Rect::from_center_size(r.center(), vec2(u * 1.2, r.height() - u * 3.0));
        painter.rect_filled(track, u * 0.5, pal::KNOB_TRACK);
        let y = track.bottom() - track.height() * v;
        let handle = Rect::from_center_size(pos2(r.center().x, y), vec2(r.width() * 0.85, u * 3.0));
        painter.rect_filled(handle, u * 0.5, handle_col);
        painter.line_segment(
            [handle.left_center(), handle.right_center()],
            Stroke::new(1.5, pal::BACKGROUND),
        );
        if let Some(info) = info {
            let lines = ["FADER", d.label.as_str(), d.display.as_str()];
            let size = (u * 2.6).max(MIN_TEXT);
            for (i, text) in lines.iter().enumerate() {
                let font = fit_or_min(painter, text, FontFamily::Proportional, size, info.width());
                let colour = if i == 0 { pal::PRINT } else { pal::PRINT_DIM };
                painter.text(
                    info.left_top() + vec2(0.0, i as f32 * size * 1.3),
                    Align2::LEFT_TOP,
                    *text,
                    font,
                    colour,
                );
            }
            let led = info.left_top() + vec2(u, size * 4.4);
            let lit = if live {
                pal::LED_POWER.gamma_multiply(0.3 + 0.7 * d.led.unwrap_or(v).clamp(0.0, 1.0))
            } else {
                pal::LED_OFF
            };
            painter.circle_filled(led, u * 0.8, lit);
        }
    }
}

pub(super) fn pad(painter: &Painter, c: &Placed, i: usize, view: &PanelView, held: bool, u: f32) {
    let look = &view.pads[i];
    let b = pad_binding(i);
    let r = c.rect;
    let colour = tone(look.color);
    let mut fill = if held { pal::PAD_PRESSED } else { pal::PAD };
    if look.flash > 0.0 {
        fill = lerp(fill, colour, look.flash.clamp(0.0, 1.0));
    }
    let round = u * 1.0;
    painter.rect_filled(r, round, fill);
    let outline = if look.selected {
        Stroke::new((u * 0.7).max(3.0), pal::SELECTED)
    } else if look.muted {
        Stroke::new((u * 0.4).max(2.0), tone(Tone::Red))
    } else if look.lit {
        Stroke::new((u * 0.3).max(1.5), colour)
    } else {
        Stroke::new(1.0, pal::PAD_EDGE)
    };
    painter.rect_stroke(r, round, outline, StrokeKind::Inside);

    let pad_in = r.shrink(u * 1.2);
    if let Some(level) = look.level {
        let w = (u * 0.9).max(3.0);
        let h = pad_in.height() * level.clamp(0.0, 1.0);
        let bar = Rect::from_min_max(
            pos2(r.right() - u * 0.5 - w, pad_in.bottom() - h),
            pos2(r.right() - u * 0.5, pad_in.bottom()),
        );
        let ink = if look.flash > 0.5 {
            Color32::BLACK
        } else {
            colour
        };
        painter.rect_filled(bar, 0.0, ink);
    }
    let line = (r.height() * 0.17).clamp(MIN_TEXT, 22.0);
    let top = Rect::from_min_size(pad_in.min, vec2(pad_in.width(), line));
    let text_on_flash = |base: Color32| {
        if look.flash > 0.5 {
            Color32::BLACK
        } else {
            base
        }
    };
    painter.text(
        top.left_center(),
        Align2::LEFT_CENTER,
        format!("{}", i + 1),
        FontId::proportional(line),
        text_on_flash(pal::PAD_NUMBER),
    );
    let key = primary_key(b).to_uppercase();
    let small = FontId::proportional((line * 0.75).max(MIN_TEXT));
    let tags_w = if look.tags.is_empty() {
        0.0
    } else {
        let w = painter
            .layout_no_wrap(look.tags.clone(), small.clone(), colour)
            .size()
            .x;
        painter.text(
            top.right_center(),
            Align2::RIGHT_CENTER,
            &look.tags,
            small.clone(),
            tone(Tone::Red),
        );
        w + u
    };
    painter.text(
        top.right_center() - vec2(tags_w, 0.0),
        Align2::RIGHT_CENTER,
        key,
        small,
        text_on_flash(pal::PRINT_DIM),
    );

    let name_col = if view.shift {
        pal::PAD_NAME_UNDER_SHIFT
    } else {
        pal::PAD_NAME
    };
    let name_font = fit_or_min(
        painter,
        &look.name,
        FontFamily::Proportional,
        line * 1.15,
        pad_in.width(),
    );
    painter.text(
        pad_in.center(),
        Align2::CENTER_CENTER,
        &look.name,
        name_font,
        text_on_flash(name_col),
    );

    let low = Rect::from_min_max(pos2(pad_in.left(), pad_in.bottom() - line), pad_in.max);
    let full = b.shift_label.unwrap_or("");
    let size = line * 0.9;
    let (text, font) = match fit(painter, full, FontFamily::Proportional, size, low.width()) {
        Some(f) => (full, f),
        None => {
            let s = b.short.unwrap_or(full);
            (
                s,
                fit_or_min(painter, s, FontFamily::Proportional, size, low.width()),
            )
        }
    };
    if view.shift {
        let w = painter
            .layout_no_wrap(text.to_string(), font.clone(), pal::SHIFT_NAME_ON)
            .size()
            .x;
        let back = Rect::from_center_size(low.center(), vec2(w + u * 1.2, low.height()));
        painter.rect_filled(back, u * 0.4, pal::SHIFT_ON_BACK);
        painter.text(
            low.center(),
            Align2::CENTER_CENTER,
            text,
            font,
            pal::SHIFT_NAME_ON,
        );
    } else {
        painter.text(
            low.center(),
            Align2::CENTER_CENTER,
            text,
            font,
            text_on_flash(pal::SHIFT_NAME),
        );
    }
}

fn lerp(a: Color32, b: Color32, t: f32) -> Color32 {
    let m = |x: u8, y: u8| (f32::from(x) + (f32::from(y) - f32::from(x)) * t).round() as u8;
    Color32::from_rgb(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b()))
}
