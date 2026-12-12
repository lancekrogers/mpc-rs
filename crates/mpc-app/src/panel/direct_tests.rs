//! The touchscreen read directly, through the panel's own input and the shared touch path:
//! synthetic device frames and window touches, as the compositor sends them.

use std::collections::BTreeMap;
use std::sync::mpsc::{Sender, channel};
use std::time::{Duration, Instant};

use egui::{Event, Pos2, Rect, TouchDeviceId, TouchId, TouchPhase, pos2, vec2};
use serde_json::Value;

use super::direct::DirectTouch;
use super::input::PanelInput;
use super::layout::Layout;
use super::model::{Contact, PanelAction, PanelModel, PanelView};
use crate::touch::fit::Affine;
use crate::touch::mt::{Contact as Finger, Phase};
use crate::touch::saved::{self, Geometry};
use crate::touch::{DeviceInfo, Msg, Touch, View};

const W: f32 = 1280.0;
const H: f32 = 800.0;
const DEVICE: &str = "test touchscreen";

/// A model that only keeps settings.
#[derive(Default)]
struct Settings(BTreeMap<String, Value>);

impl PanelModel for Settings {
    fn view(&self) -> PanelView {
        PanelView::default()
    }
    fn act(&mut self, _action: PanelAction) {}
    fn setting(&self, key: &str) -> Option<Value> {
        self.0.get(key).cloned()
    }
    fn set_setting(&mut self, key: &str, value: Option<Value>) {
        match value {
            Some(v) => self.0.insert(key.into(), v),
            None => self.0.remove(key),
        };
    }
}

/// The panel is the device's 0..1 square stretched over the window.
fn truth() -> Affine {
    Affine {
        row_x: [f64::from(W), 0.0, 0.0],
        row_y: [0.0, f64::from(H), 0.0],
    }
}

struct Rig {
    tx: Sender<Msg>,
    direct: DirectTouch,
    input: PanelInput,
    layout: Layout,
    panel: PanelView,
    model: Settings,
    ctx: egui::Context,
    t0: Instant,
    ms: u64,
    view: View,
    out: Vec<PanelAction>,
    pressure: Vec<(usize, f32)>,
}

impl Rig {
    fn new(model: Settings) -> Rig {
        let (tx, rx) = channel();
        let mut r = Rig {
            tx,
            direct: DirectTouch::with(Touch::with_source(rx)),
            input: PanelInput::default(),
            layout: Layout::new(Rect::from_min_size(Pos2::ZERO, vec2(W, H))),
            panel: PanelView::default(),
            model,
            ctx: egui::Context::default(),
            t0: Instant::now(),
            ms: 0,
            view: View {
                size: vec2(W, H),
                ppp: 1.5,
                focused: true,
                origin: None,
            },
            out: Vec::new(),
            pressure: Vec::new(),
        };
        r.step(
            vec![Msg::Opened(DeviceInfo {
                name: DEVICE.into(),
                path: "/dev/input/event0".into(),
                slots: 10,
                aspect: 1.6,
            })],
            vec![],
        );
        r
    }

    fn geometry() -> Geometry {
        Geometry::new(DEVICE, vec2(W, H), 1.5, false)
    }

    fn now(&self) -> Instant {
        self.t0 + Duration::from_millis(self.ms)
    }

    fn step(&mut self, msgs: Vec<Msg>, events: Vec<Event>) {
        self.ms += 16;
        for m in msgs {
            self.tx.send(m).unwrap();
        }
        self.input.tick(self.ms as f64 / 1000.0);
        self.direct.frame(
            &self.ctx,
            (self.view, false),
            self.now(),
            &events,
            &mut self.input,
            &self.layout,
            &self.panel,
            &mut self.model,
        );
        for a in self.input.handle(&events, &self.layout, &self.panel) {
            match a {
                PanelAction::Pressure { pad, pressure } => self.pressure.push((pad, pressure)),
                a => self.out.push(a),
            }
        }
    }

    fn dev(&self, fingers: &[(u64, Phase, Pos2)]) -> Msg {
        self.dev_sized(fingers, None)
    }

    fn dev_sized(&self, fingers: &[(u64, Phase, Pos2)], area: Option<f64>) -> Msg {
        Msg::Frame {
            contacts: fingers
                .iter()
                .map(|&(id, phase, p)| Finger {
                    id,
                    phase,
                    pos: [f64::from(p.x / W), f64::from(p.y / H)],
                    time: Duration::ZERO,
                    force: None,
                    area,
                    raw: Default::default(),
                })
                .collect(),
            seen: self.now() + Duration::from_millis(4),
        }
    }

    /// One finger down and up on both paths.
    fn tap(&mut self, id: u64, at: Pos2) {
        let down = self.dev(&[(id, Phase::Down, at)]);
        self.step(vec![down], vec![win(id, TouchPhase::Start, at)]);
        let up = self.dev(&[(id, Phase::Up, at)]);
        self.step(vec![up], vec![win(id, TouchPhase::End, at)]);
    }

    fn calibrate(&mut self) {
        for (i, pad) in [0, 3, 12, 9].into_iter().enumerate() {
            let at = self.pad(pad);
            self.tap(100 + i as u64, at);
        }
        self.step(vec![], vec![]);
        assert!(self.direct.touch.owns());
        assert_eq!(self.badge(), "touch: direct");
        self.out.clear();
    }

    fn pad(&self, i: usize) -> Pos2 {
        self.layout.pad_rect(i).center()
    }

    fn at(&self, id: &str) -> Pos2 {
        self.layout.get(id).unwrap().rect.center()
    }

    fn take(&mut self) -> Vec<PanelAction> {
        std::mem::take(&mut self.out)
    }

    fn badge(&self) -> String {
        self.direct.badge().unwrap_or_default()
    }
}

fn win(id: u64, phase: TouchPhase, pos: Pos2) -> Event {
    Event::Touch {
        device_id: TouchDeviceId(1),
        id: TouchId(id),
        phase,
        pos,
        force: None,
    }
}

fn downs(actions: &[PanelAction]) -> Vec<(usize, Contact)> {
    actions
        .iter()
        .filter_map(|a| match a {
            PanelAction::PadDown { pad, contact, .. } => Some((*pad, *contact)),
            _ => None,
        })
        .collect()
}

fn ups(actions: &[PanelAction]) -> usize {
    actions
        .iter()
        .filter(|a| matches!(a, PanelAction::PadUp { .. }))
        .count()
}

#[test]
fn three_and_four_fingers_play_four_pads_while_the_compositor_cancels_window_touches() {
    for n in [3u64, 4] {
        let mut r = Rig::new(Settings::default());
        r.calibrate();
        let fingers: Vec<(u64, Phase, Pos2)> = (1..=n)
            .map(|i| (i, Phase::Down, r.pad(i as usize)))
            .collect();
        let down = r.dev(&fingers);
        r.step(
            vec![down],
            vec![
                win(1, TouchPhase::Start, r.pad(1)),
                win(2, TouchPhase::Start, r.pad(2)),
                win(1, TouchPhase::Cancel, r.pad(1)),
                win(2, TouchPhase::Cancel, r.pad(2)),
            ],
        );
        let got = r.take();
        let want: Vec<(usize, Contact)> =
            (1..=n).map(|i| (i as usize, Contact::Direct(i))).collect();
        assert_eq!(downs(&got), want, "{n} fingers");
        assert_eq!(ups(&got), 0, "the cancel does not cut the sound");
        assert!((1..=n as usize).all(|p| r.input.pad_held(p)));
        let lift: Vec<(u64, Phase, Pos2)> =
            (1..=n).map(|i| (i, Phase::Up, r.pad(i as usize))).collect();
        let up = r.dev(&lift);
        r.step(vec![up], vec![]);
        assert_eq!(ups(&r.take()), n as usize);
        assert_eq!(r.direct.touch.max_direct, n as usize);
    }
}

#[test]
fn a_chord_on_pads_plays_under_a_held_shift() {
    let mut r = Rig::new(Settings::default());
    r.calibrate();
    let shift = r.at("shift");
    let down = r.dev(&[(1, Phase::Down, shift)]);
    r.step(vec![down], vec![win(1, TouchPhase::Start, shift)]);
    let chord = r.dev(&[
        (2, Phase::Down, r.pad(4)),
        (3, Phase::Down, r.pad(5)),
        (4, Phase::Down, r.pad(6)),
    ]);
    r.step(vec![chord], vec![win(1, TouchPhase::Cancel, shift)]);
    let got = r.take();
    assert!(matches!(
        got[0],
        PanelAction::Press {
            control: "shift",
            contact: Contact::Direct(1),
            ..
        }
    ));
    assert_eq!(
        downs(&got),
        vec![
            (4, Contact::Direct(2)),
            (5, Contact::Direct(3)),
            (6, Contact::Direct(4))
        ]
    );
    assert!(
        r.input.held("shift"),
        "the window's cancel does not let go of SHIFT"
    );
    let up = r.dev(&[(1, Phase::Up, shift)]);
    r.step(vec![up], vec![]);
    assert_eq!(
        r.take(),
        vec![PanelAction::Release {
            control: "shift",
            contact: Contact::Direct(1)
        }]
    );
}

#[test]
fn a_direct_finger_drags_a_knob_and_the_fader_and_taps_the_encoder() {
    let mut r = Rig::new(Settings::default());
    r.calibrate();
    let k1 = r.at("k1");
    let down = r.dev(&[(1, Phase::Down, k1)]);
    r.step(vec![down], vec![]);
    let moved = r.dev(&[(1, Phase::Move, k1 - vec2(0.0, 110.0))]);
    r.step(vec![moved], vec![]);
    let got = r.take();
    assert!(
        matches!(got[..], [PanelAction::Set { control: "k1", value }] if (value - 0.5).abs() < 0.01),
        "{got:?}"
    );
    let f = r.layout.get("fader").unwrap().rect;
    let at = pos2(f.center().x, f.bottom() - f.height() * 0.25);
    let down = r.dev(&[(2, Phase::Down, at)]);
    r.step(vec![down], vec![]);
    assert!(
        matches!(r.take()[..], [PanelAction::Set { control: "fader", value }] if (value - 0.25).abs() < 0.02)
    );
    let e = r.at("encoder");
    let down = r.dev(&[(3, Phase::Down, e)]);
    r.step(vec![down], vec![]);
    let up = r.dev(&[(3, Phase::Up, e)]);
    r.step(vec![up], vec![]);
    let got = r.take();
    assert!(matches!(
        got[..],
        [
            PanelAction::Press {
                control: "encoder",
                ..
            },
            PanelAction::Release {
                control: "encoder",
                ..
            }
        ]
    ));
}

#[test]
fn losing_focus_or_the_device_releases_everything_without_a_push() {
    let mut r = Rig::new(Settings::default());
    r.calibrate();
    let (pad, button, enc) = (r.pad(2), r.at("play"), r.at("encoder"));
    let down = r.dev(&[
        (1, Phase::Down, pad),
        (2, Phase::Down, button),
        (3, Phase::Down, enc),
    ]);
    r.step(vec![down], vec![]);
    r.take();
    r.view.focused = false;
    r.step(vec![], vec![Event::WindowFocused(false)]);
    let got = r.take();
    assert_eq!(ups(&got), 1);
    assert!(got.contains(&PanelAction::Release {
        control: "play",
        contact: Contact::Direct(2)
    }));
    assert!(
        !got.iter().any(|a| matches!(
            a,
            PanelAction::Press {
                control: "encoder",
                ..
            }
        )),
        "a cut-short touch on the encoder is not a push: {got:?}"
    );
    assert!(!r.input.pad_held(2) && !r.input.held("play"));
    let down = r.dev(&[(4, Phase::Down, pad)]);
    r.step(vec![down], vec![]);
    assert!(
        downs(&r.take()).is_empty(),
        "unfocused touches play nothing"
    );

    r.view.focused = true;
    let lift = r.dev(&[
        (1, Phase::Up, pad),
        (2, Phase::Up, button),
        (3, Phase::Up, enc),
        (4, Phase::Up, pad),
    ]);
    r.step(vec![lift], vec![]);
    assert!(r.take().is_empty(), "nothing is released twice");
    let down = r.dev(&[(5, Phase::Down, pad), (6, Phase::Down, button)]);
    r.step(vec![down], vec![]);
    assert_eq!(downs(&r.take()), vec![(2, Contact::Direct(5))]);
    r.step(vec![Msg::Lost("unplugged".into())], vec![]);
    let got = r.take();
    assert_eq!(ups(&got), 1);
    assert!(got.contains(&PanelAction::Release {
        control: "play",
        contact: Contact::Direct(6)
    }));
    assert_eq!(r.badge(), "touch: direct lost");
    r.step(vec![], vec![win(9, TouchPhase::Start, r.pad(7))]);
    assert_eq!(
        downs(&r.take()),
        vec![(7, Contact::Touch(9))],
        "the window plays again"
    );
}

#[test]
fn uncalibrated_the_window_plays_and_the_badge_counts_the_taps() {
    let mut r = Rig::new(Settings::default());
    assert_eq!(r.badge(), "touch: calibrating 0/4");
    let at = r.pad(5);
    r.tap(1, at);
    let got = r.take();
    assert_eq!(downs(&got), vec![(5, Contact::Touch(1))]);
    assert_eq!(ups(&got), 1);
    assert_eq!(r.badge(), "touch: calibrating 1/4");
    assert!(!r.direct.touch.owns());
}

#[test]
fn both_paths_reporting_one_finger_play_it_once() {
    let mut r = Rig::new(Settings::default());
    r.calibrate();
    let at = r.pad(10);
    r.tap(7, at);
    let got = r.take();
    assert_eq!(downs(&got), vec![(10, Contact::Direct(7))]);
    assert_eq!(ups(&got), 1);
}

#[test]
fn the_path_that_plays_changes_only_with_every_finger_up() {
    let mut r = Rig::new(Settings::default());
    for (i, pad) in [0, 3, 12].into_iter().enumerate() {
        let at = r.pad(pad);
        r.tap(100 + i as u64, at);
    }
    let held = r.pad(9);
    let down = r.dev(&[(50, Phase::Down, held)]);
    r.step(vec![down], vec![win(50, TouchPhase::Start, held)]);
    r.step(vec![], vec![]);
    assert!(r.direct.touch.calib.fitted().is_some());
    assert!(!r.direct.touch.owns(), "a finger is still down");
    r.take();
    r.step(vec![], vec![win(50, TouchPhase::End, held)]);
    assert_eq!(ups(&r.take()), 1, "the window lets go of what it played");
    r.step(vec![], vec![]);
    assert!(!r.direct.touch.owns(), "the device still sees the finger");
    let up = r.dev(&[(50, Phase::Up, held)]);
    r.step(vec![up], vec![]);
    r.step(vec![], vec![]);
    assert!(r.direct.touch.owns());
    assert!(r.take().is_empty());
}

#[test]
fn a_good_fit_is_kept_in_the_settings_and_restored_in_the_same_geometry() {
    let mut r = Rig::new(Settings::default());
    r.calibrate();
    let kept = r.model.setting(saved::KEY);
    let (map, _) = saved::find(kept.as_ref(), &Rig::geometry()).expect("kept");
    let p = map.apply([0.25, 0.5]);
    assert!((p[0] - 320.0).abs() < 0.01 && (p[1] - 400.0).abs() < 0.01);

    let mut r = Rig::new(r.model);
    assert_eq!(r.badge(), "touch: direct (saved)");
    let chord = r.dev(&[
        (1, Phase::Down, r.pad(0)),
        (2, Phase::Down, r.pad(1)),
        (3, Phase::Down, r.pad(2)),
    ]);
    r.step(vec![chord], vec![]);
    assert_eq!(downs(&r.take()).len(), 3, "plays before any tap");
    let lift = r.dev(&[
        (1, Phase::Up, r.pad(0)),
        (2, Phase::Up, r.pad(1)),
        (3, Phase::Up, r.pad(2)),
    ]);
    r.step(vec![lift], vec![]);
    let at = r.pad(14);
    r.tap(4, at);
    assert_eq!(r.badge(), "touch: direct", "an agreeing tap confirms it");
    assert_eq!(downs(&r.take()), vec![(14, Contact::Direct(4))]);

    r.view.size = vec2(1000.0, H);
    r.step(vec![], vec![]);
    assert_eq!(
        r.badge(),
        "touch: calibrating 0/4",
        "nothing kept for this size"
    );
}

#[test]
fn a_restored_fit_that_disagrees_with_two_taps_is_dropped_and_forgotten() {
    let wrong = Affine {
        row_x: [f64::from(W), 0.0, -200.0],
        row_y: [0.0, f64::from(H), 150.0],
    };
    let mut model = Settings::default();
    let other = Geometry::new(DEVICE, vec2(900.0, 700.0), 1.0, true);
    let s = saved::put(None, &other, &truth(), 0.1);
    let s = saved::put(Some(s), &Rig::geometry(), &wrong, 0.2);
    model.set_setting(saved::KEY, Some(s));
    let mut r = Rig::new(model);
    assert_eq!(r.badge(), "touch: direct (saved)");
    let (a, b) = (r.pad(5), r.pad(10));
    r.tap(1, a);
    assert_eq!(
        r.badge(),
        "touch: direct (saved)",
        "one stray tap is not enough"
    );
    r.tap(2, b);
    assert_eq!(
        r.badge(),
        "touch: recalibrating 2/4, the saved fit did not match"
    );
    let kept = r.model.setting(saved::KEY);
    assert!(saved::find(kept.as_ref(), &Rig::geometry()).is_none());
    assert!(
        saved::find(kept.as_ref(), &other).is_some(),
        "other geometries stay"
    );
    r.step(vec![], vec![]);
    assert!(!r.direct.touch.owns());
    let at = r.pad(7);
    r.tap(3, at);
    assert_eq!(downs(&r.take()).last(), Some(&(7, Contact::Touch(3))));
}

#[test]
fn contact_size_from_the_device_sets_velocity_and_pressure_on_the_panel() {
    let mut r = Rig::new(Settings::default());
    r.calibrate();
    r.input
        .expr
        .set_touch(mpc_core::expression::TouchVelocity::Pressure);
    let at = r.pad(5);
    let mut velocities = Vec::new();
    for (i, area) in [0.10, 0.30, 0.15, 0.25, 0.2, 0.28, 0.12, 0.3]
        .into_iter()
        .enumerate()
    {
        let id = 20 + i as u64;
        let down = r.dev_sized(&[(id, Phase::Down, at)], Some(area));
        r.step(vec![down], vec![]);
        let up = r.dev_sized(&[(id, Phase::Up, at)], Some(area));
        r.step(vec![up], vec![]);
        if let Some(PanelAction::PadDown { velocity, .. }) = r
            .take()
            .into_iter()
            .find(|a| matches!(a, PanelAction::PadDown { .. }))
        {
            velocities.push(velocity);
        }
    }
    assert_eq!(velocities.len(), 8);
    assert!(
        velocities[7] > velocities[6] + 40,
        "a wider contact hits harder: {velocities:?}"
    );
    let down = r.dev_sized(&[(40, Phase::Down, at)], Some(0.12));
    r.step(vec![down], vec![]);
    assert!(
        r.input.expr.readout().contains(" area "),
        "{}",
        r.input.expr.readout()
    );
    r.pressure.clear();
    r.ms += 100;
    let pressed = r.dev_sized(&[(40, Phase::Move, at)], Some(0.3));
    r.step(vec![pressed], vec![]);
    r.ms += 100;
    r.step(vec![], vec![]);
    let last = r.pressure.iter().rev().find(|(pad, _)| *pad == 5);
    assert!(
        last.is_some_and(|(_, p)| *p > 0.8),
        "a wider contact presses harder: {:?}",
        r.pressure
    );
}

#[test]
fn taps_in_a_line_ask_for_spread_instead_of_counting_past_four() {
    let mut r = Rig::new(Settings::default());
    for (i, pad) in [0, 1, 2, 3, 0].into_iter().enumerate() {
        let at = r.pad(pad);
        r.tap(100 + i as u64, at);
    }
    assert!(r.direct.touch.calib.fitted().is_none());
    assert_eq!(r.badge(), "touch: calibrating, spread the taps out");
    for (i, pad) in [12, 9].into_iter().enumerate() {
        let at = r.pad(pad);
        r.tap(200 + i as u64, at);
    }
    r.step(vec![], vec![]);
    assert_eq!(r.badge(), "touch: direct");
}

/// A list of twelve settings on the display, the first highlighted.
fn listing() -> PanelView {
    use super::gfx::{Icon, ListScreen, Row, Screen};
    PanelView {
        rows: Some(super::model::RowKind::Values),
        gfx: Some(Screen::List(ListScreen {
            rows: (0..12)
                .map(|i| Row::new(Icon::None, format!("row {i}"), "v"))
                .collect(),
            selected: Some(0),
            ..ListScreen::default()
        })),
        ..PanelView::default()
    }
}

#[test]
fn a_direct_finger_on_the_display_taps_or_drags_the_list_while_pads_play() {
    use super::model::RowAction;
    let mut r = Rig::new(Settings::default());
    r.calibrate();
    r.panel = listing();
    let rows = super::gfx::list_rows(
        r.layout.display,
        r.layout.unit,
        1.0,
        r.panel.gfx.as_ref().unwrap(),
    )
    .unwrap();
    let row = rows.shown[2].1.center();
    let down = r.dev(&[(1, Phase::Down, row)]);
    r.step(vec![down], vec![win(1, TouchPhase::Start, row)]);
    let chord = r.dev(&[
        (1, Phase::Move, row),
        (2, Phase::Down, r.pad(4)),
        (3, Phase::Down, r.pad(5)),
    ]);
    r.step(vec![chord], vec![win(1, TouchPhase::Cancel, row)]);
    let got = r.take();
    assert_eq!(
        downs(&got),
        vec![(4, Contact::Direct(2)), (5, Contact::Direct(3))]
    );
    assert!(!got.iter().any(|a| matches!(a, PanelAction::Row(_))));
    let up = r.dev(&[
        (1, Phase::Up, row),
        (2, Phase::Up, r.pad(4)),
        (3, Phase::Up, r.pad(5)),
    ]);
    r.step(vec![up], vec![]);
    let got = r.take();
    assert_eq!(ups(&got), 2);
    assert!(
        got.contains(&PanelAction::Row(RowAction::Tap(2))),
        "{got:?}"
    );

    let from = rows.shown[4].1.center();
    let down = r.dev(&[(4, Phase::Down, from)]);
    r.step(vec![down], vec![]);
    let to = from - vec2(0.0, rows.row_h * 2.0);
    let moved = r.dev(&[(4, Phase::Move, to)]);
    r.step(vec![moved], vec![]);
    let up = r.dev(&[(4, Phase::Up, to)]);
    r.step(vec![up], vec![]);
    let moves: i32 = r
        .take()
        .iter()
        .map(|a| match a {
            PanelAction::Row(RowAction::Move(n)) => *n,
            PanelAction::Row(RowAction::Tap(_)) => panic!("a drag is not a tap"),
            _ => 0,
        })
        .sum();
    assert_eq!(moves, 2, "dragging up two rows goes down two");
}

/// Two fingers at once on two pads: the window sees them on the pads; the device's taps, by a
/// wrong saved fit, land outside the window. Chords never pair for calibration, so only the
/// misses can tell.
fn chord_missing(r: &mut Rig, ids: [u64; 2], pads: [usize; 2]) {
    let (a, b) = (r.pad(pads[0]), r.pad(pads[1]));
    let down = r.dev(&[(ids[0], Phase::Down, a), (ids[1], Phase::Down, b)]);
    r.step(
        vec![down],
        vec![
            win(ids[0], TouchPhase::Start, a),
            win(ids[1], TouchPhase::Start, b),
        ],
    );
    let up = r.dev(&[(ids[0], Phase::Up, a), (ids[1], Phase::Up, b)]);
    r.step(
        vec![up],
        vec![
            win(ids[0], TouchPhase::End, a),
            win(ids[1], TouchPhase::End, b),
        ],
    );
}

#[test]
fn device_touches_that_keep_missing_while_the_window_lands_on_pads_drop_the_saved_fit() {
    let wrong = Affine {
        row_x: [f64::from(W), 0.0, 3000.0],
        row_y: [0.0, f64::from(H), 0.0],
    };
    let mut model = Settings::default();
    model.set_setting(
        saved::KEY,
        Some(saved::put(None, &Rig::geometry(), &wrong, 0.2)),
    );
    let mut r = Rig::new(model);
    assert_eq!(r.badge(), "touch: direct (saved)");
    chord_missing(&mut r, [1, 2], [5, 6]);
    assert_eq!(
        r.badge(),
        "touch: direct (saved)",
        "two misses are not enough"
    );
    assert!(
        downs(&r.take()).is_empty(),
        "nothing played: the device owns"
    );
    chord_missing(&mut r, [3, 4], [9, 10]);
    assert_eq!(
        r.badge(),
        "touch: recalibrating 0/4, touches missed the pads"
    );
    let kept = r.model.setting(saved::KEY);
    assert!(
        saved::find(kept.as_ref(), &Rig::geometry()).is_none(),
        "forgotten"
    );
    r.step(vec![], vec![]);
    assert!(!r.direct.touch.owns());
    let at = r.pad(7);
    r.tap(9, at);
    assert_eq!(
        downs(&r.take()),
        vec![(7, Contact::Touch(9))],
        "the window plays"
    );
}

#[test]
fn taps_off_the_controls_with_a_good_fit_keep_it() {
    let mut r = Rig::new(Settings::default());
    r.calibrate();
    let blank = pos2(2.0, 2.0);
    assert!(r.layout.target(blank).is_none(), "a corner with no control");
    for i in 0..5 {
        r.tap(30 + i, blank);
    }
    assert_eq!(r.badge(), "touch: direct");
}

#[test]
fn a_fit_kept_at_one_window_position_is_not_restored_at_another() {
    let mut r = Rig::new(Settings::default());
    r.view.origin = Some(pos2(40.0, 30.0));
    r.step(vec![], vec![]);
    r.calibrate();
    let mut r = Rig::new(r.model);
    r.view.origin = Some(pos2(40.0, 30.0));
    r.step(vec![], vec![]);
    assert_eq!(r.badge(), "touch: direct (saved)");
    let mut r = Rig::new(r.model);
    r.view.origin = Some(pos2(400.0, 30.0));
    r.step(vec![], vec![]);
    assert_eq!(r.badge(), "touch: calibrating 0/4", "same size, moved");
}
