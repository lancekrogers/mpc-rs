//! Level meters with peak hold and clip, Sample Record and the Compressor.

use egui::{Align2, Color32, Rect, Shape, Stroke, pos2, vec2};

use super::common::{self, Ctx, PARAM_ROWS};
use super::data::{Button, CompressorScreen, Level, RecState, RecordScreen};
use super::icons::Icon;
use super::theme::Metrics;
use super::wave::{self, columns, draw_peaks};

/// The quietest level a meter shows.
pub const FLOOR_DB: f32 = -72.0;
/// Meter colours change at these levels.
pub const AMBER_DB: f32 = -12.0;
pub const RED_DB: f32 = -3.0;

pub fn to_db(amp: f32) -> f32 {
    if amp > 0.0 {
        (20.0 * amp.log10()).max(FLOOR_DB)
    } else {
        FLOOR_DB
    }
}

/// How far along a meter `db` reaches, 0..1.
pub fn meter_pos(db: f32) -> f32 {
    ((db - FLOOR_DB) / -FLOOR_DB).clamp(0.0, 1.0)
}

/// One meter along `r`, filling up (vertical) or right; a threshold line when given.
pub fn meter(c: &Ctx, r: Rect, l: &Level, threshold_db: Option<f32>, vertical: bool) {
    let clip_len = if vertical { r.width() } else { r.height() }.max(c.m.px * 3.0);
    let (track, clip) = if vertical {
        (
            Rect::from_min_max(pos2(r.left(), r.top() + clip_len + c.m.px * 2.0), r.max),
            Rect::from_min_size(r.min, vec2(r.width(), clip_len)),
        )
    } else {
        (
            Rect::from_min_max(r.min, pos2(r.right() - clip_len - c.m.px * 2.0, r.bottom())),
            Rect::from_min_max(pos2(r.right() - clip_len, r.top()), r.max),
        )
    };
    c.fill(track, c.t.line);
    let len = if vertical {
        track.height()
    } else {
        track.width()
    };
    let seg = |from: f32, to: f32, col: Color32| {
        let (a, b) = (from * len, to * len);
        if b <= a {
            return;
        }
        let sr = if vertical {
            Rect::from_min_max(
                pos2(track.left(), track.bottom() - b),
                pos2(track.right(), track.bottom() - a),
            )
        } else {
            Rect::from_min_max(
                pos2(track.left() + a, track.top()),
                pos2(track.left() + b, track.bottom()),
            )
        };
        c.fill(sr, col);
    };
    let v = meter_pos(to_db(l.level));
    let (amber, red) = (meter_pos(AMBER_DB), meter_pos(RED_DB));
    seg(0.0, v.min(amber), c.t.green);
    seg(amber, v.min(red), c.t.amber);
    seg(red, v, c.t.red);
    let along = |f: f32| {
        if vertical {
            track.bottom() - f * len
        } else {
            track.left() + f * len
        }
    };
    let w = c.m.line(1.5);
    if l.peak > 0.0 {
        let pk = along(meter_pos(to_db(l.peak)));
        if vertical {
            c.hline(track.left(), track.right(), pk, w, c.t.text);
        } else {
            c.vline(pk, track.top(), track.bottom(), w, c.t.text);
        }
    }
    if let Some(t) = threshold_db {
        let tx = along(meter_pos(t));
        let over = c.m.px * 2.0;
        if vertical {
            c.hline(track.left() - over, track.right() + over, tx, w, c.t.blue);
        } else {
            c.vline(tx, track.top() - over, track.bottom() + over, w, c.t.blue);
        }
    }
    c.fill(clip, if l.clip { c.t.red } else { c.t.faint });
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RecordLayout {
    pub top: Rect,
    pub centre: Rect,
    pub meters: [Rect; 2],
    pub params: Rect,
}

pub fn record_layout(m: &Metrics, stereo: bool) -> RecordLayout {
    let f = common::frame(m, 1.2, PARAM_ROWS);
    let mh = (m.row * 0.32).max(m.px * 3.0);
    let gap = m.px * 3.0;
    let n = if stereo { 2.0 } else { 1.0 };
    let block = mh * n + gap * (n - 1.0);
    let mtop = f.body.bottom() - block - m.pad;
    let span = f.body.shrink2(vec2(m.pad, 0.0));
    let meter_at = |i: f32| {
        Rect::from_min_size(
            pos2(span.left(), mtop + i * (mh + gap)),
            vec2(span.width(), mh),
        )
    };
    let meters = [
        meter_at(0.0),
        if stereo { meter_at(1.0) } else { Rect::NOTHING },
    ];
    let centre = Rect::from_min_max(f.body.min, pos2(f.body.right(), mtop - m.pad * 0.5));
    RecordLayout {
        top: f.header,
        centre,
        meters,
        params: f.params,
    }
}

pub fn format_time(seconds: f32) -> String {
    let t = (seconds.max(0.0) * 10.0).floor() as u32;
    format!("{:02}:{:02}.{}", t / 600, (t / 10) % 60, t % 10)
}

pub fn draw_record(c: &Ctx, s: &RecordScreen) {
    let l = record_layout(&c.m, s.right.is_some());
    common::status(c, &s.status);
    let is = l.top.height() * 0.7;
    let left = Rect::from_min_size(
        pos2(l.top.left() + c.m.pad, l.top.center().y - is / 2.0),
        vec2(is, is),
    );
    c.icon(
        left,
        if s.speaker_off {
            Icon::SpeakerOff
        } else {
            Icon::Speaker
        },
        c.t.text,
    );
    let mr = Rect::from_min_max(
        pos2(left.right() + c.m.pad, l.top.top()),
        pos2(l.top.center().x, l.top.bottom()),
    );
    c.label(
        mr,
        Align2::LEFT_CENTER,
        &s.monitor,
        c.m.font * 0.9,
        c.t.text,
    );
    let right = Rect::from_min_size(
        pos2(
            l.top.right() - c.m.pad - is * 1.2,
            l.top.center().y - is / 2.0,
        ),
        vec2(is * 1.2, is),
    );
    c.icon(
        right,
        Icon::Threshold,
        if s.above_threshold {
            c.t.green
        } else {
            c.t.dim
        },
    );
    let line = (c.m.font * 0.8).min(l.centre.height() * 0.2);
    let mut centre = l.centre;
    if !s.input.is_empty() {
        let r = Rect::from_min_size(centre.min, vec2(centre.width(), line * 1.3));
        c.label(r, Align2::CENTER_CENTER, &s.input, line, c.t.dim);
        centre.min.y = r.bottom();
    }
    if let Some(note) = &s.footnote {
        let r = Rect::from_min_max(
            pos2(centre.left(), centre.bottom() - line * 1.3),
            centre.max,
        );
        c.label(r, Align2::CENTER_CENTER, note, line, c.t.amber);
        centre.max.y = r.top();
    }
    let l = RecordLayout { centre, ..l };
    if let Some(note) = &s.notice {
        c.wrapped(l.centre.shrink2(vec2(c.m.pad, 0.0)), note, line, c.t.red);
        meter(c, l.meters[0], &s.left, Some(s.threshold_db), false);
        if let Some(r) = &s.right {
            meter(c, l.meters[1], r, Some(s.threshold_db), false);
        }
        common::params(c, l.params, &s.params);
        return;
    }
    match (s.state, &s.take) {
        (RecState::Recording, Some(take)) => {
            let time_h = c.m.row * 1.4;
            let wr = Rect::from_min_max(
                l.centre.min,
                pos2(l.centre.right(), l.centre.bottom() - time_h),
            )
            .shrink2(vec2(c.m.pad, c.m.px * 2.0));
            let n = wave::frames(Some(take));
            let pk = wave::peaks(take, 0, n.max(1), columns(wr.width(), &c.m), None);
            draw_peaks(c, wr, &pk, c.t.red);
            let tr = Rect::from_min_max(pos2(l.centre.left(), wr.bottom()), l.centre.max);
            time(c, tr, s.seconds);
        }
        (RecState::Recording, None) => time(c, l.centre, s.seconds),
        (state, _) => {
            let msg = if state == RecState::Armed {
                "Waiting for signal"
            } else {
                "Tap pad to record"
            };
            let size = (c.m.font * 1.3).min(l.centre.height() * 0.3);
            let icon_s = (l.centre.height() - size * 1.6).clamp(0.0, c.m.row * 2.2);
            if icon_s >= c.m.row * 0.8 {
                let ir = Rect::from_center_size(
                    pos2(
                        l.centre.center().x,
                        l.centre.top() + icon_s / 2.0 + c.m.px * 2.0,
                    ),
                    vec2(icon_s, icon_s),
                );
                c.icon(ir, Icon::Tap, c.t.text);
            }
            let tr = Rect::from_min_max(
                pos2(l.centre.left(), l.centre.bottom() - size * 1.5),
                l.centre.max,
            );
            let col = if state == RecState::Armed {
                c.t.amber
            } else {
                c.t.text
            };
            c.label(tr, Align2::CENTER_CENTER, msg, size, col);
        }
    }
    meter(c, l.meters[0], &s.left, Some(s.threshold_db), false);
    if let Some(r) = &s.right {
        meter(c, l.meters[1], r, Some(s.threshold_db), false);
    }
    common::params(c, l.params, &s.params);
}

fn time(c: &Ctx, r: Rect, seconds: f32) {
    let size = (r.height() * 0.6).min(c.m.font * 1.8);
    let text = format_time(seconds);
    let w = c.width_of(&text, size);
    let dot = size * 0.5;
    let x = r.center().x - (w + dot + c.m.pad) / 2.0;
    c.icon(
        Rect::from_min_size(pos2(x, r.center().y - dot / 2.0), vec2(dot, dot)),
        Icon::Record,
        c.t.red,
    );
    c.text(
        pos2(x + dot + c.m.pad, r.center().y),
        Align2::LEFT_CENTER,
        &text,
        size,
        c.t.text,
    );
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CompressorLayout {
    pub header: Rect,
    pub curve: Rect,
    pub meters: [Rect; 3],
    pub params: Rect,
}

pub fn compressor_layout(m: &Metrics) -> CompressorLayout {
    let f = common::frame(m, 1.3, PARAM_ROWS);
    let body = f.body.shrink(m.pad);
    let mw = (m.row * 0.4).max(m.px * 4.0);
    let gap = m.px * 4.0;
    let meters_w = mw * 3.0 + gap * 2.0;
    let mx = body.right() - meters_w;
    let meters = std::array::from_fn(|i| {
        Rect::from_min_size(
            pos2(mx + i as f32 * (mw + gap), body.top()),
            vec2(mw, body.height()),
        )
    });
    let side = body.height().min(mx - body.left() - m.pad * 2.0).max(0.0);
    let curve = Rect::from_center_size(
        pos2((body.left() + mx) / 2.0, body.center().y),
        vec2(side, side),
    );
    CompressorLayout {
        header: f.header,
        curve,
        meters,
        params: f.params,
    }
}

/// Output level for an input level, both 0..1 of the curve's square.
pub fn compressor_curve(input: f32, amount: f32) -> f32 {
    let knee = 1.0 - 0.6 * amount.clamp(0.0, 1.0);
    let ratio = 1.0 + 9.0 * amount.clamp(0.0, 1.0);
    if input <= knee {
        input
    } else {
        knee + (input - knee) / ratio
    }
}

pub fn draw_compressor(c: &Ctx, s: &CompressorScreen) {
    let l = compressor_layout(&c.m);
    common::status(c, &s.status);
    common::buttons(
        c,
        l.header,
        &[
            Some(Button::boxed("Color", s.color)),
            None,
            Some(Button::boxed("Bypass", s.bypass)),
        ],
    );
    let r = l.curve;
    if r.width() > c.m.row {
        c.outline(r, 0.0, c.t.faint);
        let w = c.m.px;
        for i in 1..4 {
            let f = i as f32 / 4.0;
            c.hline(r.left(), r.right(), r.top() + r.height() * f, w, c.t.line);
            c.vline(r.left() + r.width() * f, r.top(), r.bottom(), w, c.t.line);
        }
        c.p.line_segment([r.left_bottom(), r.right_top()], Stroke::new(w, c.t.faint));
        let pts: Vec<_> = (0..=32)
            .map(|i| {
                let x = i as f32 / 32.0;
                pos2(
                    r.left() + x * r.width(),
                    r.bottom() - compressor_curve(x, s.amount) * r.height(),
                )
            })
            .collect();
        let col = if s.bypass { c.t.dim } else { c.t.green };
        c.p.add(Shape::line(pts, Stroke::new(c.m.line(2.0), col)));
        let now = meter_pos(to_db(s.input[0].level.max(s.input[1].level)));
        let dot = pos2(
            r.left() + now * r.width(),
            r.bottom() - compressor_curve(now, s.amount) * r.height(),
        );
        c.p.circle_filled(dot, c.m.line(3.0), c.t.text);
    }
    meter(c, l.meters[0], &s.input[0], None, true);
    meter(c, l.meters[1], &s.input[1], None, true);
    let gr = l.meters[2];
    c.fill(gr, c.t.line);
    let depth = (s.reduction_db / 24.0).clamp(0.0, 1.0) * gr.height();
    c.fill(
        Rect::from_min_size(gr.min, vec2(gr.width(), depth)),
        c.t.red,
    );
    common::params(c, l.params, &s.params);
}
