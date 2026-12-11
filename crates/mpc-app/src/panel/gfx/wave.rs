//! The waveform editor: peaks per pixel column, the zoomed view, markers, slices and curves.

use std::cell::RefCell;
use std::sync::{Arc, Weak};

use egui::{Align2, Color32, Mesh, Rect, Shape, Stroke, pos2, vec2};
use mpc_core::sample_edit::{self, Channel};
use mpc_core::wav::Sample;

use super::common::{self, Ctx, PARAM_ROWS, TAB_ROWS};
use super::data::{FilterKind, Focus, Overlay, SampleScreen};
use super::icons::{self, Icon};
use super::theme::{Metrics, THEME};

/// Lowest and highest value of each pixel column.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Peaks {
    pub min: Vec<f32>,
    pub max: Vec<f32>,
}

/// Reduces frames `from..to` of one channel (or both, summed into one envelope) to `width`
/// columns. Frames past the end of the sample read as silence; an empty range is all zeros.
pub fn peaks(
    sample: &Sample,
    from: usize,
    to: usize,
    width: usize,
    channel: Option<Channel>,
) -> Peaks {
    let (min, max) = sample_edit::peaks(sample, from, to, width, channel);
    Peaks { min, max }
}

struct CachedPeaks {
    sample: Weak<Sample>,
    view: (usize, usize),
    width: usize,
    channel: Channel,
    peaks: Peaks,
}

thread_local! {
    static PEAK_CACHE: RefCell<Vec<CachedPeaks>> = const { RefCell::new(Vec::new()) };
}

/// [`peaks`] for the editor's lanes, kept while the same sample, range and width are drawn:
/// a minute of stereo audio costs about 4 ms a frame to reduce again.
pub(super) fn cached_peaks(
    sample: &Arc<Sample>,
    view: (usize, usize),
    width: usize,
    channel: Channel,
    draw: impl FnOnce(&Peaks),
) {
    PEAK_CACHE.with_borrow_mut(|cache| {
        let hit = cache.iter().position(|e| {
            e.view == view
                && e.width == width
                && e.channel == channel
                && e.sample.upgrade().is_some_and(|s| Arc::ptr_eq(&s, sample))
        });
        let at = match hit {
            Some(i) => i,
            None => {
                if cache.len() >= 4 {
                    cache.remove(0);
                }
                cache.push(CachedPeaks {
                    sample: Arc::downgrade(sample),
                    view,
                    width,
                    channel,
                    peaks: peaks(sample, view.0, view.1, width, Some(channel)),
                });
                cache.len() - 1
            }
        };
        draw(&cache[at].peaks);
    });
}

pub fn frames(sample: Option<&Sample>) -> usize {
    sample.map_or(0, |s| s.l.len().min(s.r.len()))
}

/// The frames shown when the view centres on `at` (0..1 of the sample) at `zoom` 0..100.
pub fn view_range(frames: usize, at: f64, zoom: f32) -> (usize, usize) {
    sample_edit::zoom_range(
        frames,
        at * frames as f64,
        f64::from(zoom),
        THEME.sizes.min_span,
    )
}

/// Where `frac` of the sample falls across `width` points, if it is in view.
pub fn x_at(frac: f64, frames: usize, view: (usize, usize), width: f32) -> Option<f32> {
    let (a, b) = view;
    if b <= a || frames == 0 {
        return None;
    }
    let f = frac * frames as f64;
    if f < a as f64 || f > b as f64 {
        return None;
    }
    Some(((f - a as f64) / (b - a) as f64) as f32 * width)
}

impl SampleScreen {
    /// The point the view centres on, 0..1.
    pub fn focus_at(&self) -> f64 {
        let slice = self.slice.unwrap_or(0);
        match self.focus {
            Focus::Start => self.start,
            Focus::End => self.end,
            Focus::Loop => self.loop_at.unwrap_or(self.start),
            Focus::SliceStart => self.slices.get(slice).copied().unwrap_or(self.start),
            Focus::SliceEnd => self.slices.get(slice + 1).copied().unwrap_or(self.end),
        }
    }

    pub fn view(&self) -> (usize, usize) {
        view_range(
            frames(self.wave.as_deref()),
            self.focus_at(),
            self.zoom[self.focus.zoom_index()],
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SampleLayout {
    pub tabs: Rect,
    pub name: Rect,
    pub top_ruler: Rect,
    pub wave: Rect,
    pub lanes: [Rect; 2],
    pub bottom_ruler: Rect,
    pub level: Rect,
    pub pan: Rect,
    pub params: Rect,
}

pub fn sample_layout(m: &Metrics) -> SampleLayout {
    let f = common::frame(m, TAB_ROWS + 1.0, PARAM_ROWS);
    let tabs = Rect::from_min_size(f.header.min, vec2(f.header.width(), m.row * TAB_ROWS));
    let name = Rect::from_min_max(pos2(f.header.left(), tabs.bottom()), f.header.max);
    let ruler = m.row * 0.4;
    let side = (m.row * 0.6).max(m.px * 4.0);
    let top_ruler = Rect::from_min_max(
        pos2(f.body.left() + side, f.body.top()),
        pos2(f.body.right() - side, f.body.top() + ruler),
    );
    let bottom_ruler = Rect::from_min_max(
        pos2(top_ruler.left(), f.body.bottom() - ruler),
        pos2(top_ruler.right(), f.body.bottom()),
    );
    let wave = Rect::from_min_max(
        pos2(top_ruler.left(), top_ruler.bottom()),
        pos2(top_ruler.right(), bottom_ruler.top()),
    );
    let gap = m.px * 2.0;
    let lane_h = (wave.height() - gap) / 2.0;
    let lanes = [
        Rect::from_min_size(wave.min, vec2(wave.width(), lane_h)),
        Rect::from_min_size(
            pos2(wave.left(), wave.top() + lane_h + gap),
            vec2(wave.width(), lane_h),
        ),
    ];
    let level = Rect::from_min_max(
        pos2(f.body.left(), wave.top()),
        pos2(wave.left() - side * 0.3, wave.bottom()),
    );
    let pan = Rect::from_min_max(
        pos2(wave.right() + side * 0.3, wave.top()),
        pos2(f.body.right(), wave.bottom()),
    );
    SampleLayout {
        tabs,
        name,
        top_ruler,
        wave,
        lanes,
        bottom_ruler,
        level,
        pan,
        params: f.params,
    }
}

/// Draws peaks into `lane` with one column per physical pixel.
pub fn draw_peaks(c: &Ctx, lane: Rect, pk: &Peaks, col: Color32) {
    let mut mesh = Mesh::default();
    let mid = lane.center().y;
    let half = lane.height() / 2.0;
    for (i, (lo, hi)) in pk.min.iter().zip(&pk.max).enumerate() {
        let x = lane.left() + i as f32 * c.m.px;
        let top = c.m.snap(mid - hi.clamp(-1.0, 1.0) * half);
        let bottom = c.m.snap(mid - lo.clamp(-1.0, 1.0) * half).max(top + c.m.px);
        mesh.add_colored_rect(
            Rect::from_min_max(pos2(x, top), pos2(x + c.m.px, bottom)),
            col,
        );
    }
    c.p.add(Shape::mesh(mesh));
}

/// Pixel columns across `width` points.
pub fn columns(width: f32, m: &Metrics) -> usize {
    (width / m.px).round().max(0.0) as usize
}

fn ruler(c: &Ctx, r: Rect, up: bool) {
    let n = 16;
    for i in 0..=n {
        let x = r.left() + r.width() * i as f32 / n as f32;
        let h = if i % 4 == 0 {
            r.height() * 0.8
        } else {
            r.height() * 0.35
        };
        let (a, b) = if up {
            (r.bottom() - h, r.bottom())
        } else {
            (r.top(), r.top() + h)
        };
        c.vline(
            x.clamp(r.left() + c.m.px, r.right() - c.m.px),
            a,
            b,
            c.m.line(1.5),
            c.t.dim,
        );
    }
}

pub fn draw(c: &Ctx, s: &SampleScreen) {
    let l = sample_layout(&c.m);
    common::status(c, &s.status);
    common::tabs(c, l.tabs, &s.tabs);
    name_row(c, l.name, s);
    ruler(c, l.top_ruler, true);
    ruler(c, l.bottom_ruler, false);
    side_meters(c, &l, s);
    let wave_col = if s.muted { c.t.wave_muted } else { c.t.wave };
    let frame_col = wave_col.gamma_multiply(0.5);
    for lane in l.lanes {
        if s.wave.is_none() {
            break;
        }
        c.outline(lane, 0.0, frame_col);
        c.hline(
            lane.left(),
            lane.right(),
            lane.center().y,
            c.m.px,
            frame_col,
        );
    }
    let Some(sample) = s.wave.as_deref() else {
        c.label(
            l.wave,
            Align2::CENTER_CENTER,
            "No sample on this pad",
            c.m.font,
            c.t.dim,
        );
        common::params(c, l.params, &s.params);
        return;
    };
    let n = frames(Some(sample));
    let view = s.view();
    let w = l.wave.width();
    let x = |frac: f64| x_at(frac, n, view, w).map(|v| l.wave.left() + v);
    let x_clamped = |frac: f64| {
        let f = frac * n as f64;
        let t = if view.1 > view.0 {
            ((f - view.0 as f64) / (view.1 - view.0) as f64).clamp(0.0, 1.0) as f32
        } else {
            0.0
        };
        l.wave.left() + t * w
    };
    if let Some(sel) = s.slice
        && !s.slices.is_empty()
    {
        let a = s.slices.get(sel).copied().unwrap_or(s.start);
        let b = s.slices.get(sel + 1).copied().unwrap_or(s.end);
        let r = Rect::from_min_max(
            pos2(x_clamped(a), l.wave.top()),
            pos2(x_clamped(b), l.wave.bottom()),
        );
        c.fill(r, c.t.select);
    }
    let cols = columns(w, &c.m);
    for (i, lane) in l.lanes.iter().enumerate() {
        let ch = if i == 0 {
            Channel::Left
        } else {
            Channel::Right
        };
        let wave = s.wave.as_ref().expect("checked above");
        cached_peaks(wave, view, cols, ch, |pk| {
            draw_peaks(c, *lane, pk, wave_col)
        });
    }
    let left_of_start = x_clamped(s.start);
    let right_of_end = x_clamped(s.end);
    if left_of_start > l.wave.left() {
        c.fill(
            Rect::from_min_max(l.wave.min, pos2(left_of_start, l.wave.bottom())),
            c.t.shade,
        );
    }
    if right_of_end < l.wave.right() {
        c.fill(
            Rect::from_min_max(pos2(right_of_end, l.wave.top()), l.wave.max),
            c.t.shade,
        );
    }
    let lw = c.m.line(1.0);
    for (i, &at) in s.slices.iter().enumerate() {
        if let Some(sx) = x(at) {
            let col = if Some(i) == s.slice {
                c.t.text
            } else {
                c.t.dim
            };
            c.vline(sx, l.wave.top(), l.wave.bottom(), lw, col);
        }
    }
    let flag = c.m.row * 0.4;
    let marker = |at: f64, col: Color32, down: bool| {
        if let Some(mx) = x(at) {
            c.vline(mx, l.wave.top(), l.wave.bottom(), lw, col);
            let r = if down {
                Rect::from_center_size(pos2(mx, l.top_ruler.center().y), vec2(flag, flag))
            } else {
                Rect::from_center_size(pos2(mx, l.bottom_ruler.center().y), vec2(flag, flag))
            };
            c.p.add(Shape::rotated_triangle(
                r,
                if down { 0.0 } else { std::f32::consts::PI },
                col,
            ));
        }
    };
    marker(s.start, c.t.text, true);
    marker(s.end, c.t.text, true);
    if let Some(lp) = s.loop_at {
        marker(lp, c.t.blue, false);
    }
    if let Some(ph) = s.playhead
        && let Some(px) = x(ph)
    {
        c.vline(px, l.wave.top(), l.wave.bottom(), c.m.line(1.5), c.t.green);
    }
    overlay(c, l.wave, s.overlay, x_clamped(s.start), x_clamped(s.end));
    common::params(c, l.params, &s.params);
}

fn name_row(c: &Ctx, r: Rect, s: &SampleScreen) {
    let size = c.m.font;
    let ink = if s.muted { c.t.wave_muted } else { c.t.accent };
    let box_s = (r.height() * 0.82).min(c.m.row * 0.9);
    let gap = c.m.px * 3.0;
    let mut right = r.right() - c.m.pad * 0.5;
    if let Some(label) = &s.slice_label {
        let big = r.height() * 0.95;
        let w = c.width_of(label, big);
        c.text(
            pos2(right, r.center().y),
            Align2::RIGHT_CENTER,
            label,
            big,
            c.t.text,
        );
        right -= w + c.m.pad;
    } else {
        let w = c.m.line(1.0);
        let boxes: [(Icon, bool, Color32); 3] = [
            (Icon::Note, s.icons.note_on, c.t.text),
            (Icon::Reverse, s.icons.reverse, c.t.text),
            (Icon::Loop, s.icons.looped, c.t.blue),
        ];
        let w16 = box_s.max(c.width_of("16", box_s * 0.62) + c.m.px * 4.0);
        let total = box_s * 3.0 + w16 + gap * 3.0;
        let mut bx = right - total;
        for (icon, on, fill) in boxes {
            let br = Rect::from_min_size(pos2(bx, r.center().y - box_s / 2.0), vec2(box_s, box_s));
            icons::boxed(c.p, br, icon, on.then_some(fill), c.t.dim, c.t.bg, w);
            bx += box_s + gap;
        }
        let br = Rect::from_min_size(pos2(bx, r.center().y - box_s / 2.0), vec2(w16, box_s));
        let fg = if s.icons.levels {
            c.p.rect_filled(br, w, c.t.text);
            c.t.bg
        } else {
            c.outline(br, w, c.t.dim);
            c.t.dim
        };
        c.label(br, Align2::CENTER_CENTER, "16", box_s * 0.62, fg);
        right -= total + c.m.pad;
    }
    let pad_w = c.width_of(&s.pad, size) + c.m.pad * 1.2;
    let pr = Rect::from_min_max(
        pos2(r.left() + c.m.pad, r.top()),
        pos2(r.left() + c.m.pad + pad_w, r.bottom()),
    );
    c.label(pr, Align2::LEFT_CENTER, &s.pad, size, ink);
    let nr = Rect::from_min_max(pos2(pr.right(), r.top()), pos2(right, r.bottom()));
    c.label(nr, Align2::LEFT_CENTER, &s.name, size * 0.9, ink);
}

fn side_meters(c: &Ctx, l: &SampleLayout, s: &SampleScreen) {
    let w = c.m.line(2.5);
    let lr = Rect::from_center_size(l.level.center(), vec2(w, l.level.height()));
    c.fill(lr, c.t.faint);
    let h = lr.height() * s.level.clamp(0.0, 1.0);
    c.fill(
        Rect::from_min_max(pos2(lr.left(), lr.bottom() - h), lr.max),
        c.t.text,
    );
    let pr = Rect::from_center_size(l.pan.center(), vec2(c.m.line(1.0), l.pan.height()));
    c.fill(pr, c.t.faint);
    let y = pr.center().y - s.pan.clamp(-1.0, 1.0) * pr.height() / 2.0;
    c.fill(
        Rect::from_center_size(pos2(pr.center().x, c.m.snap(y)), vec2(w * 1.6, w * 1.6)),
        c.t.text,
    );
}

/// Envelope and filter sketches over the waveform.
fn overlay(c: &Ctx, r: Rect, o: Overlay, start_x: f32, end_x: f32) {
    let w = c.m.line(2.0);
    let span = (end_x - start_x).max(c.m.px);
    match o {
        Overlay::None => {}
        Overlay::Envelope {
            attack,
            decay,
            from_start,
        } => {
            let peak_x = start_x + span * 0.5 * attack.clamp(0.0, 1.0);
            c.p.line_segment(
                [pos2(start_x, r.bottom()), pos2(peak_x, r.top())],
                Stroke::new(w, c.t.amber),
            );
            let d = span * 0.5 * decay.clamp(0.0, 1.0);
            let (a, b) = if from_start {
                (peak_x, (peak_x + d.max(c.m.px)).min(end_x))
            } else {
                ((end_x - d).max(peak_x), end_x)
            };
            c.p.line_segment(
                [pos2(peak_x, r.top()), pos2(a, r.top())],
                Stroke::new(w, c.t.text),
            );
            c.p.line_segment(
                [pos2(a, r.top()), pos2(b, r.bottom())],
                Stroke::new(w, c.t.green),
            );
        }
        Overlay::Filter { cutoff, reso, kind } => {
            if kind == FilterKind::Off {
                return;
            }
            let level = r.top() + r.height() * 0.38;
            let cx = r.left() + r.width() * cutoff.clamp(0.0, 1.0);
            let bump = r.height() * 0.3 * reso.clamp(0.0, 1.0);
            let slope = r.width() * 0.12;
            let pts = match kind {
                FilterKind::High => vec![
                    pos2(cx - slope, r.bottom()),
                    pos2(cx, level - bump),
                    pos2(cx + slope * 0.4, level),
                    pos2(r.right(), level),
                ],
                FilterKind::Band => vec![
                    pos2(cx - slope * 1.5, r.bottom()),
                    pos2(cx, level - bump),
                    pos2(cx + slope * 1.5, r.bottom()),
                ],
                _ => vec![
                    pos2(r.left(), level),
                    pos2(cx - slope * 0.4, level),
                    pos2(cx, level - bump),
                    pos2(cx + slope, r.bottom()),
                ],
            };
            let pts: Vec<_> = pts
                .into_iter()
                .map(|p| pos2(p.x.clamp(r.left(), r.right()), p.y))
                .collect();
            c.p.with_clip_rect(r)
                .add(Shape::line(pts, Stroke::new(w, c.t.text)));
        }
    }
}
