use std::sync::mpsc::{Sender, channel};
use std::time::Duration;

use egui::{TouchDeviceId, TouchId, vec2};

use super::*;
use crate::layout::pad_rects;

/// The panel is turned a quarter and overhangs the 800x800 window, as a portrait panel used
/// in landscape with the window not filling the screen: u = 1000 y - 100, v = 900 - 1000 x.
fn at(u: f64, v: f64) -> Point {
    [(900.0 - v) / 1000.0, (u + 100.0) / 1000.0]
}

/// Pad centres in window points, for the four pads used to calibrate and a fifth.
const SPOTS: [(f64, f64); 5] = [
    (100.0, 700.0),
    (700.0, 700.0),
    (500.0, 100.0),
    (100.0, 300.0),
    (300.0, 500.0),
];

struct Rig {
    tx: Sender<Msg>,
    touch: Touch,
    probe: Probe,
    rects: [Rect; PADS],
    ctx: egui::Context,
    t0: Instant,
    ms: u64,
    view: View,
    hits: Vec<PadHit>,
    actions: Vec<PadAction>,
}

impl Rig {
    fn new() -> Rig {
        let (tx, rx) = channel();
        let mut r = Rig {
            tx,
            touch: Touch::with_source(rx),
            probe: Probe::default(),
            rects: pad_rects(Rect::from_min_size(Pos2::ZERO, vec2(800.0, 800.0)), 0.0),
            ctx: egui::Context::default(),
            t0: Instant::now(),
            ms: 0,
            view: View {
                size: vec2(800.0, 800.0),
                ppp: 1.5,
                focused: true,
                origin: None,
            },
            hits: Vec::new(),
            actions: Vec::new(),
        };
        r.step(
            vec![Msg::Opened(DeviceInfo {
                name: "test panel".into(),
                path: "/dev/input/event0".into(),
                slots: 10,
                aspect: 0.62,
            })],
            vec![],
        );
        r
    }

    fn now(&self) -> Instant {
        self.t0 + Duration::from_millis(self.ms)
    }

    fn step(&mut self, msgs: Vec<Msg>, events: Vec<Event>) {
        self.ms += 16;
        for m in msgs {
            self.tx.send(m).unwrap();
        }
        let out = self.touch.frame(
            &self.ctx,
            self.view,
            self.now(),
            &events,
            &self.rects,
            &mut self.probe,
        );
        self.hits.extend(self.probe.handle(&events, &self.rects));
        self.actions.extend(self.probe.take_actions());
        self.hits.extend(out.hits);
        self.actions.extend(out.actions);
    }

    fn dev(&self, fingers: &[(u64, Phase, (f64, f64))]) -> Msg {
        Msg::Frame {
            contacts: fingers
                .iter()
                .map(|&(id, phase, (u, v))| Contact {
                    id,
                    phase,
                    pos: at(u, v),
                    time: Duration::ZERO,
                    force: None,
                    area: None,
                    raw: Default::default(),
                })
                .collect(),
            seen: self.now() + Duration::from_millis(4),
        }
    }

    /// One finger down on both paths, then up on both.
    fn tap(&mut self, id: u64, spot: (f64, f64)) {
        let down = self.dev(&[(id, Phase::Down, spot)]);
        self.step(vec![down], vec![win(id, TouchPhase::Start, spot)]);
        let up = self.dev(&[(id, Phase::Up, spot)]);
        self.step(vec![up], vec![win(id, TouchPhase::End, spot)]);
    }

    fn calibrate(&mut self) {
        for (i, s) in SPOTS[..4].iter().enumerate() {
            self.tap(100 + i as u64, *s);
        }
        assert!(self.touch.calib.fitted().is_some());
        self.step(vec![], vec![]);
        assert!(self.touch.direct_owns);
        self.hits.clear();
        self.actions.clear();
    }

    fn take(&mut self) -> (Vec<(usize, Source)>, usize) {
        let hits = std::mem::take(&mut self.hits)
            .iter()
            .map(|h| (h.pad, h.source))
            .collect();
        let releases = std::mem::take(&mut self.actions)
            .iter()
            .filter(|a| matches!(a, PadAction::Release { .. }))
            .count();
        (hits, releases)
    }
}

fn win(id: u64, phase: TouchPhase, (u, v): (f64, f64)) -> Event {
    Event::Touch {
        device_id: TouchDeviceId(1),
        id: TouchId(id),
        phase,
        pos: pos2(u as f32, v as f32),
        force: None,
    }
}

#[test]
fn before_calibration_the_window_plays_each_tap_once() {
    let mut r = Rig::new();
    r.tap(1, SPOTS[0]);
    assert_eq!(r.take(), (vec![(0, Source::Touch)], 1));
    assert!(!r.touch.direct_owns);
    let lines = r.touch.readout(&r.probe);
    assert!(lines[0].contains("window plays"), "{}", lines[0]);
    assert!(lines[1].contains("uncalibrated 1/4"), "{}", lines[1]);
    assert!(lines[1].ends_with("tap pads one at a time, not in a line"));
}

#[test]
fn after_four_taps_the_device_plays_and_the_window_does_not() {
    let mut r = Rig::new();
    r.calibrate();
    r.tap(9, SPOTS[4]);
    let (hits, releases) = r.take();
    assert_eq!(hits, vec![(5, Source::Direct)]);
    assert_eq!(releases, 1);
    let lines = r.touch.readout(&r.probe);
    assert!(lines[0].contains("device plays"), "{}", lines[0]);
    assert!(
        lines[1].contains("calibrated 0.0 px over 5 pairs"),
        "{}",
        lines[1]
    );
}

#[test]
fn a_third_finger_plays_when_the_compositor_cancels_the_window_touches() {
    let mut r = Rig::new();
    r.calibrate();
    let f = [SPOTS[0], SPOTS[1], SPOTS[2]];
    let down = r.dev(&[
        (1, Phase::Down, f[0]),
        (2, Phase::Down, f[1]),
        (3, Phase::Down, f[2]),
    ]);
    r.step(
        vec![down],
        vec![
            win(1, TouchPhase::Start, f[0]),
            win(2, TouchPhase::Start, f[1]),
            win(3, TouchPhase::Start, f[2]),
            win(1, TouchPhase::Cancel, f[0]),
            win(2, TouchPhase::Cancel, f[1]),
            win(3, TouchPhase::Cancel, f[2]),
        ],
    );
    let (hits, releases) = r.take();
    assert_eq!(
        hits,
        vec![
            (0, Source::Direct),
            (3, Source::Direct),
            (14, Source::Direct)
        ]
    );
    assert_eq!(releases, 0, "the cancel does not cut the sound");
    assert_eq!(r.probe.max_simultaneous, 3);
    assert_eq!(r.probe.touch_cancels, 3);
    let up = r.dev(&[
        (1, Phase::Up, f[0]),
        (2, Phase::Up, f[1]),
        (3, Phase::Up, f[2]),
    ]);
    r.step(vec![up], vec![]);
    assert_eq!(r.take(), (vec![], 3));
}

#[test]
fn an_unfocused_window_plays_nothing_and_losing_focus_releases() {
    let mut r = Rig::new();
    r.calibrate();
    let down = r.dev(&[(1, Phase::Down, SPOTS[0])]);
    r.step(vec![down], vec![]);
    assert_eq!(r.take().0.len(), 1);
    r.view.focused = false;
    r.step(vec![], vec![]);
    assert_eq!(r.take(), (vec![], 1));
    let down = r.dev(&[(2, Phase::Down, SPOTS[1])]);
    r.step(vec![down], vec![]);
    let up = r.dev(&[(1, Phase::Up, SPOTS[0]), (2, Phase::Up, SPOTS[1])]);
    r.step(vec![up], vec![]);
    assert_eq!(r.take(), (vec![], 0));
    assert_eq!(r.touch.unfocused_ignored, 1);
}

#[test]
fn touches_outside_the_window_are_ignored() {
    let mut r = Rig::new();
    r.calibrate();
    let off = (-50.0, 400.0);
    let down = r.dev(&[(1, Phase::Down, off), (2, Phase::Down, (400.0, 850.0))]);
    r.step(vec![down], vec![]);
    assert_eq!(r.take(), (vec![], 0));
    assert_eq!(r.touch.outside_ignored, 2);
}

#[test]
fn a_resize_hands_back_to_the_window_once_every_finger_is_up() {
    let mut r = Rig::new();
    r.calibrate();
    let down = r.dev(&[(1, Phase::Down, SPOTS[0])]);
    r.step(vec![down], vec![win(1, TouchPhase::Start, SPOTS[0])]);
    r.view.size = vec2(820.0, 800.0);
    r.step(vec![], vec![]);
    assert!(r.touch.direct_owns, "a finger is still down");
    let up = r.dev(&[(1, Phase::Up, SPOTS[0])]);
    r.step(vec![up], vec![win(1, TouchPhase::End, SPOTS[0])]);
    assert_eq!(r.take(), (vec![(0, Source::Direct)], 1));
    r.tap(2, SPOTS[1]);
    assert_eq!(r.take(), (vec![(3, Source::Touch)], 1));
    assert!(r.touch.readout(&r.probe)[1].contains("window resized"));
}

#[test]
fn losing_the_device_releases_its_pads_and_falls_back() {
    let mut r = Rig::new();
    r.calibrate();
    let down = r.dev(&[(1, Phase::Down, SPOTS[0]), (2, Phase::Down, SPOTS[1])]);
    r.step(vec![down], vec![]);
    r.step(vec![Msg::Lost("device unplugged".into())], vec![]);
    assert_eq!(
        r.take(),
        (vec![(0, Source::Direct), (3, Source::Direct)], 2)
    );
    r.step(vec![], vec![win(5, TouchPhase::Start, SPOTS[2])]);
    assert_eq!(r.take(), (vec![(14, Source::Touch)], 0));
    assert!(r.touch.readout(&r.probe)[0].contains("direct touch lost: device unplugged"));
}

#[test]
fn a_chord_before_calibration_plays_once_per_finger() {
    let mut r = Rig::new();
    let down = r.dev(&[(1, Phase::Down, SPOTS[0]), (2, Phase::Down, SPOTS[1])]);
    r.step(
        vec![down],
        vec![
            win(1, TouchPhase::Start, SPOTS[0]),
            win(2, TouchPhase::Start, SPOTS[1]),
        ],
    );
    assert_eq!(r.take(), (vec![(0, Source::Touch), (3, Source::Touch)], 0));
    assert_eq!(r.touch.calib.pair_count(), 0);
}

#[test]
fn every_number_in_the_readout_survives_long_text() {
    let mut r = Rig::new();
    r.calibrate();
    r.probe.touch_cancels = 1_234_567;
    r.touch.unfocused_ignored = 2_345_678;
    r.touch.outside_ignored = 3_456_789;
    r.touch.max_direct = 10;
    r.touch.path = Path::Direct(DeviceInfo {
        name: "n".repeat(200),
        path: "/dev/input/event12".into(),
        slots: 10,
        aspect: 1.0,
    });
    let lines = r.touch.readout(&r.probe);
    assert!(lines[0].contains("max 10") && lines[0].contains("event12"));
    for n in ["px over 4 pairs", "1234567", "2345678", "3456789"] {
        assert!(lines[1].contains(n), "{n}: {}", lines[1]);
    }
    r.touch
        .calib
        .invalidate("touches stopped matching (window moved?)");
    let lines = r.touch.readout(&r.probe);
    for n in ["uncalibrated 0/4", "1234567", "3456789", "window moved?"] {
        assert!(lines[1].contains(n), "{n}: {}", lines[1]);
    }
}

#[test]
fn unavailable_says_why_and_markers_need_a_device() {
    let (tx, rx) = channel();
    let mut t = Touch::with_source(rx);
    tx.send(Msg::Unavailable(
        "permission denied on /dev/input/event9 - add your user to the input group".into(),
    ))
    .unwrap();
    let mut probe = Probe::default();
    let view = View {
        size: vec2(800.0, 600.0),
        ppp: 1.0,
        focused: true,
        origin: None,
    };
    let rects = pad_rects(Rect::from_min_size(Pos2::ZERO, view.size), 0.0);
    t.frame(
        &egui::Context::default(),
        view,
        Instant::now(),
        &[],
        &rects,
        &mut probe,
    );
    let lines = t.readout(&probe);
    assert!(lines[0].starts_with("PATH    window  permission denied"));
    assert!(t.markers().is_empty());
}

#[test]
fn uncalibrated_markers_use_the_guess_and_calibrated_ones_the_fit() {
    let mut r = Rig::new();
    let down = r.dev(&[(1, Phase::Down, SPOTS[0])]);
    r.step(vec![down], vec![]);
    let m = r.touch.markers();
    assert_eq!(m.len(), 1);
    assert!(!m[0].2);
    let up = r.dev(&[(1, Phase::Up, SPOTS[0])]);
    r.step(vec![up], vec![]);
    r.calibrate();
    let down = r.dev(&[(2, Phase::Down, SPOTS[3])]);
    r.step(vec![down], vec![]);
    let m = r.touch.markers();
    assert!(m[0].2);
    assert!((m[0].1 - pos2(100.0, 300.0)).length() < 0.01);
}

fn sized(id: u64, phase: Phase, (u, v): (f64, f64), area: f64) -> Contact {
    Contact {
        id,
        phase,
        pos: at(u, v),
        time: Duration::ZERO,
        force: None,
        area: Some(area),
        raw: Default::default(),
    }
}

#[test]
fn contact_size_from_the_device_sets_velocity_and_pressure() {
    let mut r = Rig::new();
    r.calibrate();
    let seen = r.now();
    let frame = |c: Contact| Msg::Frame {
        contacts: vec![c],
        seen,
    };
    r.probe
        .expr
        .set_touch(mpc_core::expression::TouchVelocity::Pressure);
    for (i, a) in [0.10, 0.30, 0.15, 0.25, 0.2, 0.28].into_iter().enumerate() {
        let id = 20 + i as u64;
        r.step(vec![frame(sized(id, Phase::Down, SPOTS[4], a))], vec![]);
        r.step(vec![frame(sized(id, Phase::Up, SPOTS[4], a))], vec![]);
    }
    r.hits.clear();
    r.probe.expr.tick(1.0);
    r.step(vec![frame(sized(30, Phase::Down, SPOTS[4], 0.12))], vec![]);
    let soft = r.hits[0].velocity;
    assert!(
        r.probe.expr.readout().contains(" area  force -"),
        "{}",
        r.probe.expr.readout()
    );
    r.probe.expr.tick(1.1);
    r.step(vec![frame(sized(30, Phase::Move, SPOTS[4], 0.3))], vec![]);
    let got = r.probe.expr.take_pressure();
    assert_eq!(got.len(), 1, "a wider contact presses harder");
    assert_eq!(got[0].pad, 5);
    assert!(got[0].pressure > 0.8, "{got:?}");
    r.step(vec![frame(sized(31, Phase::Down, SPOTS[0], 0.3))], vec![]);
    assert!(r.hits[1].velocity > soft + 40, "{:?}", r.hits);
    assert_eq!(r.probe.expr.engine.held().count(), 2);
    r.view.focused = false;
    r.step(vec![], vec![]);
    assert_eq!(r.probe.expr.engine.held().count(), 0, "focus lost lets go");
}
