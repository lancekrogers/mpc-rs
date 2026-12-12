//! The transport badge and the coach line: what the machine is doing and the next step, both
//! readable at a glance. Each recording state has its own colour and words; the coach line
//! wraps onto a second line where one would be too small to read, and is never cut off.

use egui::{
    Align2, Color32, FontFamily, FontId, Painter, Rect, Shape, Stroke, StrokeKind, pos2, vec2,
};

use super::draw::{MIN_TEXT, fit, fit_or_min};
use super::model::{PanelView, TransportState};
use super::palette as pal;

/// The badge's fill, text and outline colours and its words for `state`; `lit` is the phase of
/// a waiting state's blink (unlit shows only the outline's colour).
pub fn badge_style(state: TransportState, lit: bool) -> (Color32, Color32, Color32, String) {
    let (fill, text, outline, words) = match state {
        TransportState::Stopped => (
            pal::CHASSIS,
            pal::PRINT_DIM,
            pal::CHASSIS_EDGE,
            "STOPPED".to_string(),
        ),
        TransportState::Playing => (pal::PLAYING, Color32::BLACK, pal::PLAYING, "PLAYING".into()),
        TransportState::Armed => (pal::REC_DIM, Color32::WHITE, pal::REC, "REC ARMED".into()),
        TransportState::CountIn { beat, of } => (
            pal::COUNT_IN,
            Color32::BLACK,
            pal::COUNT_IN,
            format!("COUNT-IN {beat}/{of}"),
        ),
        TransportState::Recording => (pal::REC, Color32::WHITE, pal::REC, "RECORDING".into()),
        TransportState::SampleArmed => (
            pal::SAMPLE_REC_DIM,
            Color32::WHITE,
            pal::SAMPLE_REC,
            "SAMPLE ARMED".into(),
        ),
        TransportState::Sampling { seconds } => (
            pal::SAMPLE_REC,
            Color32::WHITE,
            pal::SAMPLE_REC,
            format!("SAMPLING {}:{:02}", seconds / 60, seconds % 60),
        ),
    };
    let waiting = matches!(
        state,
        TransportState::Armed | TransportState::SampleArmed | TransportState::CountIn { .. }
    );
    if waiting && !lit {
        (pal::CHASSIS, outline, outline, words)
    } else {
        (fill, text, outline, words)
    }
}

/// The badge's place in the transport area `r`: the left part of a wide one, else its top.
pub fn badge_rect(r: Rect) -> Rect {
    if r.width() > r.height() * 3.0 {
        Rect::from_min_max(r.min, pos2(r.min.x + r.width() * 0.58, r.max.y))
    } else {
        Rect::from_min_max(r.min, pos2(r.max.x, r.min.y + r.height() * 0.55))
    }
}

/// The badge's words' font: as large as the badge allows beside its symbol.
pub fn badge_font(painter: &Painter, badge: Rect, words: &str) -> FontId {
    let dot = badge.height() * 0.18;
    let w = badge.width() - dot * 4.4;
    fit_or_min(
        painter,
        words,
        FontFamily::Proportional,
        badge.height() * 0.62,
        w,
    )
}

/// The transport, impossible to misread: a badge whose colour and words change with the state.
pub fn transport(painter: &Painter, r: Rect, view: &PanelView, u: f32) {
    let t = &view.transport;
    let wide = r.width() > r.height() * 3.0;
    let badge = badge_rect(r);
    let (fill, text_col, outline, words) = badge_style(t.state, view.blink);
    painter.rect(
        badge,
        u * 0.8,
        fill,
        Stroke::new((u * 0.5).max(2.0), outline),
        StrokeKind::Inside,
    );
    let dot = badge.height() * 0.18;
    let text_left = badge.left() + dot * 3.6;
    let c = pos2(badge.left() + dot * 2.2, badge.center().y);
    match t.state {
        TransportState::Recording | TransportState::Sampling { .. } => {
            painter.circle_filled(c, dot, Color32::WHITE);
        }
        TransportState::Armed | TransportState::SampleArmed => {
            painter.circle_stroke(c, dot, Stroke::new(2.0, text_col));
        }
        TransportState::Playing => {
            let tri = vec![
                c + vec2(-dot * 0.8, -dot),
                c + vec2(-dot * 0.8, dot),
                c + vec2(dot, 0.0),
            ];
            painter.add(Shape::convex_polygon(tri, Color32::BLACK, Stroke::NONE));
        }
        _ => {}
    }
    let font = badge_font(painter, badge, &words);
    for dx in [0.0, 0.7] {
        painter.text(
            pos2(text_left + dx, badge.center().y),
            Align2::LEFT_CENTER,
            &words,
            font.clone(),
            text_col,
        );
    }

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

/// The marker's width at the coach line's left.
fn indent(r: Rect) -> f32 {
    r.height().min(26.0)
}

/// The coach line's font and lines in `r`: one line when it reads at 45% of the line's height
/// or more, else two balanced lines; None when even two do not fit at [`MIN_TEXT`].
pub fn coach_lines(painter: &Painter, r: Rect, text: &str) -> Option<(FontId, Vec<String>)> {
    let room = r.width() - indent(r) - r.height() * 0.3;
    let one = fit(
        painter,
        text,
        FontFamily::Proportional,
        r.height() * 0.8,
        room,
    );
    if let Some(f) = &one
        && f.size >= (r.height() * 0.45).max(MIN_TEXT)
    {
        return Some((f.clone(), vec![text.to_string()]));
    }
    let width = |s: &str| {
        painter
            .layout_no_wrap(s.into(), FontId::proportional(10.0), Color32::WHITE)
            .size()
            .x
    };
    let words: Vec<&str> = text.split(' ').collect();
    let split = (1..words.len())
        .map(|k| (words[..k].join(" "), words[k..].join(" ")))
        .min_by(|a, b| {
            let wa = width(&a.0).max(width(&a.1));
            let wb = width(&b.0).max(width(&b.1));
            wa.total_cmp(&wb)
        });
    let Some((a, b)) = split else {
        return one.map(|f| (f, vec![text.to_string()]));
    };
    let max = r.height() * 0.42;
    let longer = if width(&a) >= width(&b) { &a } else { &b };
    let two = fit(painter, longer, FontFamily::Proportional, max, room)?;
    match one {
        Some(f) if f.size >= two.size => Some((f, vec![text.to_string()])),
        _ => Some((two, vec![a, b])),
    }
}

pub fn coach(painter: &Painter, r: Rect, view: &PanelView) {
    let Some(text) = &view.coach else {
        return;
    };
    let (font, lines) = coach_lines(painter, r, text)
        .unwrap_or_else(|| (FontId::proportional(MIN_TEXT), vec![text.clone()]));
    painter.rect_filled(r, r.height() * 0.2, pal::COACH_BG);
    let (h, c) = (
        indent(r) * 0.25,
        pos2(r.left() + indent(r) * 0.5, r.center().y),
    );
    painter.add(Shape::convex_polygon(
        vec![c + vec2(-h, -h), c + vec2(h, 0.0), c + vec2(-h, h)],
        pal::COACH,
        Stroke::NONE,
    ));
    let n = lines.len() as f32;
    let step = r.height() / n;
    let clip = painter.with_clip_rect(r);
    for (i, line) in lines.iter().enumerate() {
        clip.text(
            pos2(r.left() + indent(r), r.top() + step * (i as f32 + 0.5)),
            Align2::LEFT_CENTER,
            line,
            font.clone(),
            pal::COACH,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::panel::layout::Layout;
    use egui::{Context, Pos2, RawInput};

    const STATES: [TransportState; 5] = [
        TransportState::Armed,
        TransportState::CountIn { beat: 4, of: 4 },
        TransportState::Recording,
        TransportState::SampleArmed,
        TransportState::Sampling { seconds: 600 },
    ];

    #[test]
    fn each_recording_state_has_its_own_colour_in_either_phase_of_its_blink() {
        for lit in [true, false] {
            for (i, a) in STATES.iter().enumerate() {
                for b in &STATES[i + 1..] {
                    let (fa, ta, oa, wa) = badge_style(*a, lit);
                    let (fb, tb, ob, wb) = badge_style(*b, lit);
                    assert_ne!(wa, wb);
                    assert!(
                        (fa, ta, oa) != (fb, tb, ob),
                        "{a:?} and {b:?} look alike (lit {lit})"
                    );
                }
            }
        }
    }

    #[test]
    fn the_badges_read_at_fourteen_points_or_more_in_both_layouts() {
        let ctx = Context::default();
        for (w, h) in [(1280.0, 800.0), (400.0, 860.0)] {
            let screen = Rect::from_min_size(Pos2::ZERO, vec2(w, h));
            let raw = || RawInput {
                screen_rect: Some(screen),
                ..RawInput::default()
            };
            ctx.run_ui(raw(), |_| {}).drop_without_applying_deltas();
            ctx.run_ui(raw(), |ui| {
                let badge = badge_rect(Layout::new(screen).transport);
                for s in STATES {
                    let (.., words) = badge_style(s, true);
                    let f = badge_font(ui.painter(), badge, &words);
                    assert!(f.size >= 14.0, "{words} at {w}x{h}: {}", f.size);
                }
            })
            .drop_without_applying_deltas();
        }
    }
}
