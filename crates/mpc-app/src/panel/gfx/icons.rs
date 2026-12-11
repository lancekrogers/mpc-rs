//! Icons drawn as shapes: the bundled fonts have no symbol glyphs.

use std::f32::consts::{PI, TAU};

use egui::{Color32, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, pos2, vec2};

/// What a list row or a corner shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Icon {
    #[default]
    None,
    Folder,
    File,
    Project,
    Card,
    Input,
    Output,
    Speaker,
    SpeakerOff,
    Mic,
    Threshold,
    Length,
    Fx,
    Pan,
    Tune,
    Attack,
    Decay,
    Filter,
    Midi,
    Note,
    Reverse,
    Loop,
    Lock,
    Unlock,
    Shift,
    Back,
    Pencil,
    Save,
    Metronome,
    Play,
    Stop,
    Record,
    Tap,
}

fn at(r: Rect, x: f32, y: f32) -> Pos2 {
    pos2(r.left() + r.width() * x, r.top() + r.height() * y)
}

fn poly(r: Rect, pts: &[(f32, f32)]) -> Vec<Pos2> {
    pts.iter().map(|&(x, y)| at(r, x, y)).collect()
}

fn arc(c: Pos2, rad: f32, from: f32, to: f32, n: usize) -> Vec<Pos2> {
    (0..=n)
        .map(|i| {
            let a = from + (to - from) * i as f32 / n as f32;
            c + vec2(a.cos(), a.sin()) * rad
        })
        .collect()
}

/// A square centred in `r`.
pub fn square(r: Rect) -> Rect {
    Rect::from_center_size(r.center(), egui::Vec2::splat(r.width().min(r.height())))
}

pub fn draw(p: &Painter, r: Rect, icon: Icon, c: Color32, w: f32) {
    let r = square(r);
    let s = Stroke::new(w, c);
    let line = |pts: &[(f32, f32)]| {
        p.add(Shape::line(poly(r, pts), s));
    };
    let closed = |pts: &[(f32, f32)]| {
        p.add(Shape::closed_line(poly(r, pts), s));
    };
    let fill = |pts: &[(f32, f32)]| {
        p.add(Shape::convex_polygon(poly(r, pts), c, Stroke::NONE));
    };
    match icon {
        Icon::None => {}
        Icon::Folder => closed(&[
            (0.05, 0.22),
            (0.4, 0.22),
            (0.5, 0.34),
            (0.95, 0.34),
            (0.95, 0.82),
            (0.05, 0.82),
        ]),
        Icon::File => {
            closed(&[(0.05, 0.25), (0.95, 0.25), (0.95, 0.78), (0.05, 0.78)]);
            line(&[(0.22, 0.38), (0.22, 0.66)]);
            line(&[(0.36, 0.52), (0.8, 0.52)]);
        }
        Icon::Project => {
            closed(&[(0.15, 0.15), (0.85, 0.15), (0.85, 0.85), (0.15, 0.85)]);
            line(&[(0.32, 0.38), (0.68, 0.38)]);
            line(&[(0.32, 0.58), (0.58, 0.58)]);
        }
        Icon::Card => {
            closed(&[
                (0.2, 0.12),
                (0.62, 0.12),
                (0.8, 0.3),
                (0.8, 0.88),
                (0.2, 0.88),
            ]);
            line(&[(0.35, 0.18), (0.35, 0.34)]);
            line(&[(0.5, 0.18), (0.5, 0.34)]);
        }
        Icon::Input | Icon::Output => {
            line(&[(0.45, 0.15), (0.9, 0.15), (0.9, 0.85), (0.45, 0.85)]);
            let (from, to) = if icon == Icon::Input {
                (0.08, 0.66)
            } else {
                (0.66, 0.08)
            };
            line(&[(from, 0.5), (to, 0.5)]);
            let d = if to > from { -0.16 } else { 0.16 };
            line(&[(to + d, 0.34), (to, 0.5), (to + d, 0.66)]);
        }
        Icon::Speaker | Icon::SpeakerOff => {
            fill(&[
                (0.08, 0.38),
                (0.26, 0.38),
                (0.48, 0.18),
                (0.48, 0.82),
                (0.26, 0.62),
                (0.08, 0.62),
            ]);
            if icon == Icon::Speaker {
                p.add(Shape::line(
                    arc(at(r, 0.5, 0.5), r.width() * 0.2, -0.9, 0.9, 8),
                    s,
                ));
                p.add(Shape::line(
                    arc(at(r, 0.5, 0.5), r.width() * 0.36, -0.9, 0.9, 10),
                    s,
                ));
            } else {
                let red = Stroke::new(w, Color32::from_rgb(240, 52, 60));
                p.line_segment([at(r, 0.62, 0.32), at(r, 0.94, 0.68)], red);
                p.line_segment([at(r, 0.94, 0.32), at(r, 0.62, 0.68)], red);
            }
        }
        Icon::Mic => {
            p.rect_stroke(
                Rect::from_min_max(at(r, 0.36, 0.08), at(r, 0.64, 0.56)),
                r.width() * 0.14,
                s,
                StrokeKind::Middle,
            );
            p.add(Shape::line(
                arc(at(r, 0.5, 0.46), r.width() * 0.26, 0.0, PI, 10),
                s,
            ));
            line(&[(0.5, 0.72), (0.5, 0.92)]);
        }
        Icon::Threshold => {
            let pts: Vec<(f32, f32)> = (0..=12)
                .map(|i| {
                    let x = i as f32 / 12.0;
                    (0.05 + x * 0.9, 0.42 - (x * TAU).sin() * 0.22)
                })
                .collect();
            line(&pts);
            line(&[(0.05, 0.78), (0.95, 0.78)]);
        }
        Icon::Length => {
            line(&[(0.1, 0.2), (0.1, 0.8)]);
            line(&[(0.9, 0.2), (0.9, 0.8)]);
            line(&[(0.18, 0.5), (0.82, 0.5)]);
            line(&[(0.32, 0.36), (0.18, 0.5), (0.32, 0.64)]);
            line(&[(0.68, 0.36), (0.82, 0.5), (0.68, 0.64)]);
        }
        Icon::Fx => {
            line(&[(0.36, 0.2), (0.12, 0.2), (0.12, 0.8)]);
            line(&[(0.12, 0.5), (0.3, 0.5)]);
            line(&[(0.5, 0.2), (0.9, 0.8)]);
            line(&[(0.9, 0.2), (0.5, 0.8)]);
        }
        Icon::Pan => {
            line(&[(0.3, 0.25), (0.1, 0.5), (0.3, 0.75)]);
            line(&[(0.7, 0.25), (0.9, 0.5), (0.7, 0.75)]);
            line(&[(0.5, 0.2), (0.5, 0.8)]);
        }
        Icon::Tune => {
            line(&[(0.62, 0.15), (0.62, 0.72)]);
            p.circle_filled(at(r, 0.46, 0.74), r.width() * 0.16, c);
        }
        Icon::Attack => line(&[(0.08, 0.85), (0.4, 0.15), (0.92, 0.15), (0.92, 0.85)]),
        Icon::Decay => line(&[(0.08, 0.85), (0.08, 0.15), (0.4, 0.15), (0.92, 0.85)]),
        Icon::Filter => {
            line(&[(0.05, 0.3), (0.55, 0.3), (0.95, 0.85)]);
            closed(&[(0.05, 0.05), (0.95, 0.05), (0.95, 0.95), (0.05, 0.95)]);
        }
        Icon::Midi => {
            p.circle_stroke(r.center(), r.width() * 0.42, s);
            for a in [0.75, 1.15, 1.57, 2.0, 2.4] {
                let d = vec2(f32::cos(a + PI), f32::sin(a + PI)) * r.width() * 0.24;
                p.circle_filled(r.center() + d, w * 0.9, c);
            }
        }
        Icon::Note => {
            line(&[(0.58, 0.18), (0.58, 0.72)]);
            line(&[(0.58, 0.18), (0.8, 0.3)]);
            p.circle_filled(at(r, 0.44, 0.74), r.width() * 0.15, c);
        }
        Icon::Reverse => {
            line(&[(0.82, 0.2), (0.82, 0.8)]);
            line(&[(0.18, 0.5), (0.7, 0.5)]);
            fill(&[(0.12, 0.5), (0.34, 0.3), (0.34, 0.7)]);
        }
        Icon::Loop => {
            line(&[
                (0.2, 0.7),
                (0.2, 0.25),
                (0.82, 0.25),
                (0.82, 0.75),
                (0.42, 0.75),
            ]);
            fill(&[(0.3, 0.75), (0.48, 0.6), (0.48, 0.9)]);
        }
        Icon::Lock | Icon::Unlock => {
            p.rect_filled(
                Rect::from_min_max(at(r, 0.22, 0.45), at(r, 0.78, 0.9)),
                r.width() * 0.06,
                c,
            );
            let ctr = at(r, 0.5, 0.45);
            let (from, to) = if icon == Icon::Lock {
                (PI, TAU)
            } else {
                (PI * 1.25, TAU * 1.08)
            };
            p.add(Shape::line(arc(ctr, r.width() * 0.2, from, to, 10), s));
        }
        Icon::Shift => closed(&[
            (0.5, 0.08),
            (0.9, 0.5),
            (0.68, 0.5),
            (0.68, 0.9),
            (0.32, 0.9),
            (0.32, 0.5),
            (0.1, 0.5),
        ]),
        Icon::Back => line(&[(0.62, 0.15), (0.3, 0.5), (0.62, 0.85)]),
        Icon::Pencil => {
            closed(&[(0.72, 0.1), (0.9, 0.28), (0.32, 0.86), (0.14, 0.68)]);
            line(&[(0.14, 0.68), (0.08, 0.92), (0.32, 0.86)]);
        }
        Icon::Save => {
            line(&[(0.5, 0.1), (0.5, 0.62)]);
            line(&[(0.3, 0.44), (0.5, 0.64), (0.7, 0.44)]);
            line(&[(0.1, 0.62), (0.1, 0.88), (0.9, 0.88), (0.9, 0.62)]);
        }
        Icon::Metronome => {
            closed(&[(0.38, 0.1), (0.62, 0.1), (0.85, 0.9), (0.15, 0.9)]);
            line(&[(0.5, 0.72), (0.8, 0.22)]);
        }
        Icon::Play => fill(&[(0.2, 0.12), (0.88, 0.5), (0.2, 0.88)]),
        Icon::Stop => {
            p.rect_filled(
                Rect::from_min_max(at(r, 0.15, 0.15), at(r, 0.85, 0.85)),
                0.0,
                c,
            );
        }
        Icon::Record => {
            p.circle_filled(r.center(), r.width() * 0.38, c);
        }
        Icon::Tap => {
            p.rect_stroke(
                Rect::from_min_max(at(r, 0.05, 0.12), at(r, 0.62, 0.69)),
                r.width() * 0.06,
                s,
                StrokeKind::Middle,
            );
            let tip = at(r, 0.5, 0.56);
            p.line_segment([tip, at(r, 0.86, 0.95)], Stroke::new(r.width() * 0.16, c));
            p.circle_filled(tip, r.width() * 0.08, c);
            for k in [0.16, 0.26] {
                p.add(Shape::line(
                    arc(tip, r.width() * k, PI * 1.05, PI * 1.45, 6),
                    s,
                ));
            }
        }
    }
}

/// A pad icon in a box: outlined when off, filled with `on` and drawn in `bg` when on.
pub fn boxed(
    p: &Painter,
    r: Rect,
    icon: Icon,
    on: Option<Color32>,
    off: Color32,
    bg: Color32,
    w: f32,
) {
    match on {
        Some(fill) => {
            p.rect_filled(r, w, fill);
            draw(p, r.shrink(r.width() * 0.16), icon, bg, w);
        }
        None => {
            p.rect_stroke(r, w, Stroke::new(w, off), StrokeKind::Inside);
            draw(p, r.shrink(r.width() * 0.16), icon, off, w);
        }
    }
}

/// Battery colour by charge: green from 30 %, amber from 15 %, red below.
pub fn battery_color(level: f32) -> Color32 {
    if level >= 0.30 {
        Color32::from_rgb(70, 200, 80)
    } else if level >= 0.15 {
        Color32::from_rgb(255, 170, 30)
    } else {
        Color32::from_rgb(240, 52, 60)
    }
}

/// A battery of `level` 0..1, with a bolt when charging.
pub fn battery(p: &Painter, r: Rect, level: f32, charging: bool, outline: Color32, w: f32) {
    let nub = r.width() * 0.08;
    let body = Rect::from_min_max(r.min, pos2(r.right() - nub, r.bottom()));
    p.rect_stroke(body, w, Stroke::new(w, outline), StrokeKind::Inside);
    p.rect_filled(
        Rect::from_min_max(
            pos2(body.right(), r.center().y - r.height() * 0.2),
            pos2(r.right(), r.center().y + r.height() * 0.2),
        ),
        0.0,
        outline,
    );
    let inner = body.shrink(w * 2.0);
    let level = level.clamp(0.0, 1.0);
    let filled = Rect::from_min_size(inner.min, vec2(inner.width() * level, inner.height()));
    p.rect_filled(filled, 0.0, battery_color(level));
    if charging {
        let pts = poly(
            body,
            &[
                (0.56, 0.08),
                (0.34, 0.55),
                (0.52, 0.55),
                (0.44, 0.92),
                (0.68, 0.42),
                (0.5, 0.42),
            ],
        );
        p.add(Shape::line(pts, Stroke::new(w * 1.5, outline)));
    }
}
