//! Where everything goes: one pure function from the window size to rectangles, used by
//! drawing and by hit-testing alike.
//!
//! Each arrangement is drawn once in design units and scaled to the window, x and y
//! separately within a limited stretch, so nothing can come to overlap at any size. The
//! arrangement whose pads come out larger wins: landscape (the hardware's) on wide
//! windows, portrait (pads at the bottom under the thumbs) on tall ones.

use egui::{Pos2, Rect, pos2, vec2};

use super::model::ControlId;
use super::table::PAD_IDS;

/// Points; egui's point is taken as 1/96 inch (a CSS pixel), so 12 mm is about 45 points.
#[cfg(test)]
pub const MIN_PAD: f32 = 45.0;
/// Small buttons get a hit area at least this big (about 10.6 mm), reaching into the gaps.
pub const MIN_HIT: f32 = 40.0;
/// How far x and y scales may differ.
const MAX_STRETCH: f32 = 1.4;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Pad(usize),
    Button,
    Dial,
    Fader,
    Encoder,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Placed {
    pub id: ControlId,
    pub kind: Kind,
    pub rect: Rect,
    /// Where a touch reaches it: the rect, enlarged for small controls.
    pub hit: Rect,
}

#[derive(Debug, Clone)]
pub struct Layout {
    pub screen: Rect,
    /// Points per design unit (the smaller of the two scales): sizes text and round things.
    pub unit: f32,
    pub controls: Vec<Placed>,
    pub wordmark: Rect,
    pub bank: Rect,
    pub transport: Rect,
    pub display: Rect,
    pub meters: Rect,
    pub grille: Option<Rect>,
    pub fader_info: Option<Rect>,
    pub headings: Vec<(Rect, &'static str)>,
    pub status: Rect,
    /// Where MENU is drawn: everything but the transport column, or the knob row up.
    pub menu: Rect,
    /// The pads a big list covers: the top three rows when that still shows
    /// [`BIG_ROWS`] rows, else all of them.
    pub big_list: Rect,
}

/// The fewest rows a big list over part of the pads must show.
pub const BIG_ROWS: usize = 6;
/// The smallest touch target on a sheet, in points (about 11.6 mm at 96 points an inch).
pub const MIN_TARGET: f32 = 44.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    Pad(usize),
    Control(ControlId),
}

/// An arrangement in design units.
struct Design {
    size: [f32; 2],
    controls: Vec<(ControlId, Kind, [f32; 4])>,
    wordmark: [f32; 4],
    bank: [f32; 4],
    transport: [f32; 4],
    display: [f32; 4],
    meters: [f32; 4],
    grille: Option<[f32; 4]>,
    fader_info: Option<[f32; 4]>,
    headings: Vec<([f32; 4], &'static str)>,
    status: [f32; 4],
    menu: [f32; 4],
}

const BTN_H: f32 = 8.0;

/// App controls the panel draws although the shared binding table marks them off-panel:
/// the input picker opens Settings, HELP is the MENU button, and the coach line.
#[cfg(test)]
pub const PANEL_EXTRAS: [&str; 3] = ["inputpick", "help", "coach"];

fn r(x: f32, y: f32, w: f32, h: f32) -> [f32; 4] {
    [x, y, w, h]
}

fn pads(d: &mut Design, x: f32, y: f32, w: f32, h: f32, gap: f32) {
    let pw = (w - 3.0 * gap) / 4.0;
    let ph = (h - 3.0 * gap) / 4.0;
    for row in 0..4 {
        for col in 0..4 {
            let i = (3 - row) * 4 + col;
            let at = r(
                x + col as f32 * (pw + gap),
                y + row as f32 * (ph + gap),
                pw,
                ph,
            );
            d.controls.push((PAD_IDS[i], Kind::Pad(i), at));
        }
    }
}

/// `ids.len()` buttons side by side across `w`.
fn row(d: &mut Design, ids: &[ControlId], x: f32, y: f32, w: f32, gap: f32) {
    let n = ids.len() as f32;
    let bw = (w - gap * (n - 1.0)) / n;
    for (i, id) in ids.iter().enumerate() {
        d.controls
            .push((id, Kind::Button, r(x + i as f32 * (bw + gap), y, bw, BTN_H)));
    }
}

fn landscape() -> Design {
    const L: f32 = 2.0;
    const C: f32 = 37.0;
    const CW: f32 = 86.0;
    const R: f32 = 126.0;
    const SW: f32 = 32.0;
    let mut d = Design {
        size: [160.0, 154.0],
        controls: Vec::new(),
        wordmark: r(L, 2.0, 19.0, 4.5),
        bank: r(18.0, 7.0, 16.0, 14.0),
        transport: r(L, 23.0, SW, 23.0),
        display: r(C, 8.5, CW, 37.5),
        meters: r(R, 8.5, 8.0, 37.5),
        grille: Some(r(136.0, 8.5, 22.0, 37.5)),
        fader_info: Some(r(14.0, 82.0, 20.0, 50.0)),
        headings: vec![
            (r(L, 48.0, SW, 3.0), "MODE"),
            (r(R, 48.0, SW, 3.0), "PAD PLAY"),
        ],
        status: r(L, 150.0, 156.0, 3.5),
        menu: r(L, 1.5, C + CW - L, 142.0),
    };
    let bw = (CW - 4.0) / 3.0;
    for (i, id) in ["b1", "b2", "b3"].into_iter().enumerate() {
        let at = r(C + i as f32 * (bw + 2.0), 2.0, bw, 5.0);
        d.controls.push((id, Kind::Button, at));
    }
    d.controls
        .push(("inputpick", Kind::Button, r(L + 20.0, 2.0, SW - 20.0, 4.5)));
    d.controls.push(("help", Kind::Button, r(R, 1.5, SW, 6.0)));
    d.controls
        .push(("coach", Kind::Button, r(L, 144.5, 156.0, 5.0)));
    d.controls
        .push(("mainvolume", Kind::Dial, r(L, 7.0, 14.0, 14.0)));
    row(&mut d, &["sample", "seq"], L, 52.0, SW, 1.5);
    row(&mut d, &["padfx", "knobfx"], L, 61.5, SW, 1.5);
    row(&mut d, &["shift", "padbank"], L, 72.0, SW, 1.5);
    d.controls
        .push(("fader", Kind::Fader, r(L, 82.0, 10.0, 50.0)));
    row(&mut d, &["erase", "noterepeat"], L, 134.0, SW, 1.5);
    for (i, id) in ["k1", "k2", "k3"].into_iter().enumerate() {
        let at = r(C + i as f32 * (bw + 2.0), 48.0, bw, 13.0);
        d.controls.push((id, Kind::Dial, at));
    }
    pads(&mut d, C, 63.0, CW, 80.0, 2.0);
    row(&mut d, &["chop", "mute"], R, 52.0, SW, 1.5);
    row(&mut d, &["loop", "16levels"], R, 61.5, SW, 1.5);
    row(&mut d, &["sampleselect", "taptempo"], R, 72.0, SW, 1.5);
    d.controls
        .push(("encoder", Kind::Encoder, r(R, 82.0, SW, 23.0)));
    row(&mut d, &["minus", "plus"], R, 107.5, SW, 1.5);
    row(&mut d, &["samplerecord", "seqrecord"], R, 122.0, SW, 1.5);
    row(&mut d, &["stop", "play"], R, 134.0, SW, 1.5);
    d
}

fn portrait() -> Design {
    const W: f32 = 96.0;
    let mut d = Design {
        size: [100.0, 242.0],
        controls: Vec::new(),
        wordmark: r(2.0, 2.0, 22.0, 5.0),
        bank: r(26.0, 2.0, 10.0, 10.5),
        transport: r(38.0, 2.0, 60.0, 10.5),
        display: r(2.0, 20.0, 86.0, 40.0),
        meters: r(90.0, 20.0, 8.0, 40.0),
        grille: None,
        fader_info: None,
        headings: Vec::new(),
        status: r(2.0, 236.5, W, 3.5),
        menu: r(2.0, 79.5, W, 155.0),
    };
    let bw = (W - 4.0) / 3.0;
    for (i, id) in ["b1", "b2", "b3"].into_iter().enumerate() {
        let at = r(2.0 + i as f32 * (bw + 2.0), 13.5, bw, 5.0);
        d.controls.push((id, Kind::Button, at));
    }
    d.controls
        .push(("inputpick", Kind::Button, r(2.0, 7.5, 11.0, 5.0)));
    d.controls
        .push(("help", Kind::Button, r(14.0, 7.5, 10.0, 5.0)));
    d.controls
        .push(("coach", Kind::Button, r(2.0, 133.5, 96.0, 6.5)));
    let dw = (W - 4.0 * 1.5) / 5.0;
    let dials = [
        ("mainvolume", Kind::Dial),
        ("k1", Kind::Dial),
        ("k2", Kind::Dial),
        ("k3", Kind::Dial),
        ("encoder", Kind::Encoder),
    ];
    for (i, (id, kind)) in dials.into_iter().enumerate() {
        d.controls
            .push((id, kind, r(2.0 + i as f32 * (dw + 1.5), 62.0, dw, 16.0)));
    }
    d.controls
        .push(("fader", Kind::Fader, r(2.0, 79.5, W, 6.0)));
    let rows: [[ControlId; 4]; 5] = [
        ["sample", "seq", "padfx", "knobfx"],
        ["chop", "loop", "16levels", "sampleselect"],
        ["padbank", "taptempo", "minus", "plus"],
        ["samplerecord", "seqrecord", "stop", "play"],
        ["shift", "erase", "noterepeat", "mute"],
    ];
    for (i, ids) in rows.iter().enumerate() {
        row(&mut d, ids, 2.0, 87.0 + i as f32 * (BTN_H + 1.5), W, 1.5);
    }
    pads(&mut d, 2.0, 141.0, W, 93.5, 2.0);
    d
}

/// Scale `d` into `screen`: (x scale, y scale, origin).
fn fit(d: &Design, screen: Rect) -> (f32, f32, Pos2) {
    let fx = screen.width() / d.size[0];
    let fy = screen.height() / d.size[1];
    let s = fx.min(fy);
    let sx = fx.min(s * MAX_STRETCH);
    let sy = fy.min(s * MAX_STRETCH);
    let origin = screen.center() - vec2(d.size[0] * sx, d.size[1] * sy) / 2.0;
    (sx, sy, origin)
}

fn pad_score(d: &Design, screen: Rect) -> f32 {
    let (sx, sy, _) = fit(d, screen);
    let [_, _, w, h] = d.controls.iter().find(|c| c.0 == "pad1").unwrap().2;
    (w * sx).min(h * sy)
}

impl Layout {
    pub fn new(screen: Rect) -> Self {
        let (l, p) = (landscape(), portrait());
        let design = if pad_score(&p, screen) > pad_score(&l, screen) {
            p
        } else {
            l
        };
        Self::place(&design, screen)
    }

    fn place(d: &Design, screen: Rect) -> Self {
        let (sx, sy, o) = fit(d, screen);
        let map = |[x, y, w, h]: [f32; 4]| {
            Rect::from_min_size(pos2(o.x + x * sx, o.y + y * sy), vec2(w * sx, h * sy))
        };
        let mut controls: Vec<Placed> = d
            .controls
            .iter()
            .map(|&(id, kind, at)| {
                let rect = map(at);
                Placed {
                    id,
                    kind,
                    rect,
                    hit: rect,
                }
            })
            .collect();
        for c in controls.iter_mut() {
            if !matches!(c.kind, Kind::Pad(_)) {
                let grow = vec2(
                    ((MIN_HIT - c.rect.width()) / 2.0).max(0.0),
                    ((MIN_HIT - c.rect.height()) / 2.0).max(0.0),
                );
                c.hit = c.rect.expand2(grow).intersect(screen);
            }
        }
        Self {
            screen,
            unit: sx.min(sy),
            controls,
            wordmark: map(d.wordmark),
            bank: map(d.bank),
            transport: map(d.transport),
            display: map(d.display),
            meters: map(d.meters),
            grille: d.grille.map(map),
            fader_info: d.fader_info.map(map),
            headings: d.headings.iter().map(|&(at, s)| (map(at), s)).collect(),
            status: map(d.status),
            menu: map(d.menu),
            big_list: Rect::NOTHING,
        }
        .with_big_list()
    }

    fn with_big_list(mut self) -> Self {
        let pad = |i: usize| {
            self.controls
                .iter()
                .find(|c| c.kind == Kind::Pad(i))
                .map_or(Rect::NOTHING, |c| c.rect)
        };
        let all = (0..16).map(pad).fold(Rect::NOTHING, Rect::union);
        let top = (4..16).map(pad).fold(Rect::NOTHING, Rect::union);
        let rows = super::sheet::list_capacity(top.height());
        self.big_list = if rows >= BIG_ROWS { top } else { all };
        self
    }

    /// Pads under the thumbs, controls above (no speaker grille).
    #[cfg(test)]
    pub fn is_portrait(&self) -> bool {
        self.grille.is_none()
    }

    pub fn get(&self, id: &str) -> Option<&Placed> {
        self.controls.iter().find(|c| c.id == id)
    }

    #[cfg(test)]
    pub fn pad_rect(&self, i: usize) -> Rect {
        self.controls
            .iter()
            .find(|c| c.kind == Kind::Pad(i))
            .map_or(Rect::NOTHING, |c| c.rect)
    }

    /// What a touch at `pos` reaches: a pad or control it is on, else the nearest small
    /// control whose enlarged hit area holds it. Pads are never enlarged.
    pub fn hit(&self, pos: Pos2) -> Option<&Placed> {
        if let Some(c) = self.controls.iter().find(|c| c.rect.contains(pos)) {
            return Some(c);
        }
        self.controls
            .iter()
            .filter(|c| c.hit.contains(pos))
            .min_by(|a, b| {
                a.rect
                    .distance_sq_to_pos(pos)
                    .total_cmp(&b.rect.distance_sq_to_pos(pos))
            })
    }

    pub fn target(&self, pos: Pos2) -> Option<(Target, &Placed)> {
        self.hit(pos).map(|c| {
            let t = match c.kind {
                Kind::Pad(i) => Target::Pad(i),
                _ => Target::Control(c.id),
            };
            (t, c)
        })
    }

    /// Every fixed region that is not a control, for overlap checks.
    pub fn regions(&self) -> Vec<(&'static str, Rect)> {
        let mut v = vec![
            ("wordmark", self.wordmark),
            ("bank", self.bank),
            ("transport", self.transport),
            ("display", self.display),
            ("meters", self.meters),
            ("status", self.status),
        ];
        v.extend(self.grille.map(|g| ("grille", g)));
        v.extend(self.fader_info.map(|g| ("fader info", g)));
        v.extend(self.headings.iter().map(|(rect, s)| (*s, *rect)));
        v
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::panel::table::BINDINGS;

    pub const SIZES: [(f32, f32); 5] = [
        (1280.0, 800.0),
        (800.0, 1280.0),
        (1920.0, 1200.0),
        (1280.0, 800.0),
        (400.0, 860.0),
    ];

    fn screen(w: f32, h: f32) -> Rect {
        Rect::from_min_size(Pos2::ZERO, vec2(w, h))
    }

    #[test]
    fn every_panel_control_is_placed_once() {
        for (w, h) in SIZES {
            let l = Layout::new(screen(w, h));
            for b in BINDINGS
                .iter()
                .chain(crate::panel::table::PANEL_ONLY.iter())
            {
                let n = l.controls.iter().filter(|c| c.id == b.id).count();
                let on = b.panel || PANEL_EXTRAS.contains(&b.id);
                assert_eq!(n, usize::from(on), "{} at {w}x{h}", b.id);
            }
        }
    }

    #[test]
    fn nothing_overlaps_and_everything_is_inside_the_window() {
        for (w, h) in SIZES
            .into_iter()
            .chain([(640.0, 400.0), (1024.0, 600.0), (360.0, 640.0)])
        {
            let l = Layout::new(screen(w, h));
            let mut all: Vec<(&str, Rect)> = l.controls.iter().map(|c| (c.id, c.rect)).collect();
            all.extend(l.regions());
            for (i, (a, ra)) in all.iter().enumerate() {
                assert!(l.screen.contains_rect(*ra), "{a} outside {w}x{h}: {ra:?}");
                assert!(ra.width() > 0.0 && ra.height() > 0.0, "{a}");
                for (b, rb) in &all[i + 1..] {
                    assert!(!ra.intersects(*rb), "{a} overlaps {b} at {w}x{h}");
                }
            }
        }
    }

    #[test]
    fn pads_are_at_least_twelve_millimetres_and_small_controls_reach_forty_points() {
        for (w, h) in SIZES {
            let l = Layout::new(screen(w, h));
            for c in &l.controls {
                match c.kind {
                    Kind::Pad(_) => {
                        assert!(
                            c.rect.width() >= MIN_PAD && c.rect.height() >= MIN_PAD,
                            "{} {w}x{h}",
                            c.id
                        )
                    }
                    _ => {
                        assert!(
                            c.hit.width() >= MIN_HIT - 0.01 && c.hit.height() >= MIN_HIT - 0.01,
                            "{} {w}x{h}",
                            c.id
                        );
                        assert!(c.hit.contains_rect(c.rect));
                    }
                }
            }
        }
    }

    #[test]
    fn wide_windows_get_the_hardware_layout_and_tall_ones_the_portrait() {
        assert!(!Layout::new(screen(1280.0, 800.0)).is_portrait());
        assert!(!Layout::new(screen(1920.0, 1200.0)).is_portrait());
        assert!(Layout::new(screen(800.0, 1280.0)).is_portrait());
        assert!(Layout::new(screen(400.0, 860.0)).is_portrait());
        let p = Layout::new(screen(400.0, 860.0));
        let pad_top = (0..16)
            .map(|i| p.pad_rect(i).top())
            .fold(f32::MAX, f32::min);
        for c in p
            .controls
            .iter()
            .filter(|c| !matches!(c.kind, Kind::Pad(_)))
        {
            assert!(c.rect.bottom() < pad_top, "{} is not above the pads", c.id);
        }
    }

    #[test]
    fn pad_one_is_bottom_left_and_sixteen_top_right() {
        for (w, h) in SIZES {
            let l = Layout::new(screen(w, h));
            let (p1, p4, p13, p16) = (l.pad_rect(0), l.pad_rect(3), l.pad_rect(12), l.pad_rect(15));
            assert!(p1.left() < p4.left() && p1.top() > p13.top());
            assert!(p16.right() > p13.right() && p16.top() < p4.top());
        }
    }

    #[test]
    fn hit_testing_finds_each_control_and_reaches_into_gaps_but_never_onto_a_pad() {
        for (w, h) in SIZES {
            let l = Layout::new(screen(w, h));
            for c in &l.controls {
                assert_eq!(l.hit(c.rect.center()).map(|p| p.id), Some(c.id));
            }
            for c in l.controls.iter().filter(|c| c.hit != c.rect) {
                for p in [
                    c.hit.left_top(),
                    c.hit.right_bottom() - vec2(0.01, 0.01),
                    c.hit.center_top(),
                ] {
                    let got = l.hit(p).unwrap();
                    assert!(
                        !matches!(got.kind, Kind::Pad(_)) || got.rect.contains(p),
                        "{} {w}x{h}",
                        c.id
                    );
                    let on_pad = l
                        .controls
                        .iter()
                        .any(|x| matches!(x.kind, Kind::Pad(_)) && x.rect.contains(p));
                    assert!(
                        !on_pad || matches!(got.kind, Kind::Pad(_)),
                        "{} reaches onto a pad",
                        c.id
                    );
                }
            }
            let small = l.get("b1").unwrap();
            let below = pos2(small.rect.center().x, small.rect.bottom() + 0.5);
            if small.rect.height() < MIN_HIT {
                assert_eq!(l.hit(below).map(|p| p.id), Some("b1"), "{w}x{h}");
            }
            assert!(l.hit(pos2(-5.0, -5.0)).is_none());
        }
    }
}
