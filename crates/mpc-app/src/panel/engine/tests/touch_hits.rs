//! Touchscreen taps from kernel events to sound: the multitouch decoder, the direct path,
//! the panel's input and expression, the engine model and the rendered audio.

use std::sync::mpsc::{Sender, channel};
use std::time::{Duration, Instant};

use egui::{Pos2, Rect, vec2};
use mpc_core::expression::{AUDIBLE_FLOOR, TouchVelocity};

use super::{Rig, peak};
use crate::panel::model::{PanelAction, PanelModel};
use crate::panel::{DirectTouch, Layout, PanelInput};
use crate::touch::mt::{
    ABS_MT_POSITION_X, ABS_MT_POSITION_Y, ABS_MT_PRESSURE, ABS_MT_SLOT, ABS_MT_TOUCH_MAJOR,
    ABS_MT_TRACKING_ID, Axis, EV_ABS, EV_SYN, Fed, Mt, SYN_REPORT, Size,
};
use crate::touch::saved::{self, Geometry};
use crate::touch::{DeviceInfo, Msg, Touch, View};

const W: f32 = 1280.0;
const H: f32 = 800.0;
const SPAN: i32 = 10_000;
const DEVICE: &str = "test touchscreen";

pub type Ev = (u16, u16, i32);

/// How the down frame carries the size values.
#[derive(Clone, Copy, Debug)]
pub enum Order {
    /// Pressure and major in the same SYN frame as the new tracking id.
    SameFrame,
    /// Pressure and major one SYN frame after the tracking id.
    NextFrame,
}

fn abs(code: u16, v: i32) -> Ev {
    (EV_ABS, code, v)
}

const SYN: Ev = (EV_SYN, SYN_REPORT, 0);

/// The captured screen: every touch-down near 10 of 255 pressure, ramping to 40-70 over the
/// next frames and 0 at lift; contact size 0-3 of 255.
pub const PRESSURES: [&[i32]; 5] = [
    &[10, 41],
    &[10, 58, 63, 64],
    &[10, 60, 67, 68],
    &[10, 45, 52],
    &[10, 61, 69, 66],
];
pub const MAJORS: [i32; 5] = [2, 1, 3, 2, 1];

/// One tap on slot 0 at device point `at` (0..SPAN).
pub fn tap_events(tracking: i32, at: [i32; 2], i: usize, order: Order) -> Vec<Ev> {
    let ramp = PRESSURES[i % PRESSURES.len()];
    let major = MAJORS[i % MAJORS.len()];
    let mut evs = vec![
        abs(ABS_MT_SLOT, 0),
        abs(ABS_MT_TRACKING_ID, tracking),
        abs(ABS_MT_POSITION_X, at[0]),
        abs(ABS_MT_POSITION_Y, at[1]),
    ];
    let size = [
        abs(ABS_MT_PRESSURE, ramp[0]),
        abs(ABS_MT_TOUCH_MAJOR, major),
    ];
    match order {
        Order::SameFrame => {
            evs.extend(size);
            evs.push(SYN);
        }
        Order::NextFrame => {
            evs.push(SYN);
            evs.extend(size);
            evs.push(SYN);
        }
    }
    for p in &ramp[1..] {
        evs.extend([abs(ABS_MT_PRESSURE, *p), SYN]);
    }
    evs.extend([
        abs(ABS_MT_PRESSURE, 0),
        abs(ABS_MT_TOUCH_MAJOR, 0),
        abs(ABS_MT_TRACKING_ID, -1),
        SYN,
    ]);
    evs
}

pub fn screen_mt() -> Mt {
    let ax = Axis { min: 0, max: SPAN };
    let size = Size {
        pressure: Some(Axis { min: 0, max: 255 }),
        major: Some(Axis { min: 0, max: 255 }),
        width: None,
    };
    Mt::new(10, ax, ax).with_size(size)
}

pub struct TouchRig {
    pub r: Rig,
    tx: Sender<Msg>,
    pub direct: DirectTouch,
    pub input: PanelInput,
    pub layout: Layout,
    pub mt: Mt,
    ctx: egui::Context,
    t0: Instant,
    ms: u64,
    pub view: View,
    pub actions: Vec<PanelAction>,
}

impl TouchRig {
    /// The bundled kit, with a calibration saved for this window so the device plays at once.
    pub fn new() -> TouchRig {
        TouchRig::with(Rig::bundled())
    }

    pub fn with(mut r: Rig) -> TouchRig {
        let truth = crate::touch::fit::Affine {
            row_x: [f64::from(W), 0.0, 0.0],
            row_y: [0.0, f64::from(H), 0.0],
        };
        let g = Geometry::new(DEVICE, vec2(W, H), 1.0, false);
        let kept = saved::put(None, &g, &truth, 0.001);
        r.m.set_setting(saved::KEY, Some(kept));
        let (tx, rx) = channel();
        let mut t = TouchRig {
            r,
            tx,
            direct: DirectTouch::with(Touch::with_source(rx)),
            input: PanelInput::default(),
            layout: Layout::new(Rect::from_min_size(Pos2::ZERO, vec2(W, H))),
            mt: screen_mt(),
            ctx: egui::Context::default(),
            t0: Instant::now(),
            ms: 0,
            view: View {
                size: vec2(W, H),
                ppp: 1.0,
                focused: true,
                origin: None,
            },
            actions: Vec::new(),
        };
        t.tx.send(Msg::Opened(DeviceInfo {
            name: DEVICE.into(),
            path: "/dev/input/event0".into(),
            slots: 10,
            aspect: 1.6,
        }))
        .unwrap();
        t.frame(vec![]);
        t.frame(vec![]);
        assert!(t.direct.touch.owns(), "the saved fit plays from launch");
        t
    }

    pub fn device_point(&self, p: Pos2) -> [i32; 2] {
        [
            (p.x / W * SPAN as f32).round() as i32,
            (p.y / H * SPAN as f32).round() as i32,
        ]
    }

    pub fn frame(&mut self, events: Vec<egui::Event>) {
        self.ms += 16;
        let now = self.r.now;
        let panel = self.r.m.view();
        self.input.tick(now);
        self.input.expr.set_touch(self.r.m.touch_velocity());
        self.direct.frame(
            &self.ctx,
            (self.view, false),
            self.t0 + Duration::from_millis(self.ms),
            &events,
            &mut self.input,
            &self.layout,
            &panel,
            &mut self.r.m,
        );
        for a in self.input.handle(&events, &self.layout, &panel) {
            self.actions.push(a.clone());
            self.r.act(a);
        }
        self.r.m.touch_fell_back(self.input.expr.fell_back());
    }

    /// Feeds kernel events; each SYN frame with contacts reaches the panel as one app frame.
    pub fn feed(&mut self, evs: &[Ev]) {
        for &(k, c, v) in evs {
            if let Fed::Frame(contacts) = self.mt.feed(k, c, v, Duration::ZERO) {
                let seen = self.t0 + Duration::from_millis(self.ms + 4);
                self.tx.send(Msg::Frame { contacts, seen }).unwrap();
                self.frame(vec![]);
            }
        }
    }

    pub fn pad(&self, i: usize) -> Pos2 {
        self.layout.pad_rect(i).center()
    }

    /// The velocities the panel sent with each pad down since the last call.
    pub fn velocities(&mut self) -> Vec<u8> {
        std::mem::take(&mut self.actions)
            .into_iter()
            .filter_map(|a| match a {
                PanelAction::PadDown { velocity, .. } => Some(velocity),
                _ => None,
            })
            .collect()
    }
}

/// The five captured taps on pad 1 (it has a sample in the bundled kit), twice over: the
/// velocity and rendered peak of each.
pub fn play_capture(mode: TouchVelocity, order: Order) -> (Vec<u8>, Vec<f32>, TouchRig) {
    let mut t = TouchRig::new();
    t.r.m.ui.touch_velocity = mode;
    let at = t.device_point(t.pad(0));
    let mut peaks = Vec::new();
    for i in 0..10 {
        t.feed(&tap_events(100 + i as i32, at, i, order));
        peaks.push(peak(&t.r.run(0.08)));
        t.r.run(0.3);
    }
    (t.velocities(), peaks, t)
}

/// At the commit before this test, the same taps by the same order gave
/// SameFrame [64, 64, 64, 64, 1, 82, 1, 127, 73, 1] and NextFrame all 64: once four
/// touch-downs had taught it a contact-size range of 1-3 of 255, the smallest contacts hit at
/// velocity 1, which at full velocity sensitivity is about -84 dB.
#[test]
fn the_captured_taps_all_sound_at_the_chosen_modes_velocity() {
    for order in [Order::SameFrame, Order::NextFrame] {
        for (mode, want) in [
            (TouchVelocity::Full, 127),
            (TouchVelocity::Position, 84),
            (TouchVelocity::Pressure, 84),
        ] {
            let (v, p, t) = play_capture(mode, order);
            assert_eq!(v, vec![want; 10], "{mode:?} {order:?}");
            assert!(p.iter().all(|&p| p > 0.1), "{mode:?} {order:?}: {p:?}");
            if mode == TouchVelocity::Pressure {
                assert!(t.r.m.ui.touch_fell_back, "said to have fallen back");
                assert!(
                    super::super::settings::touch_velocity_text(&t.r.m).contains("by position")
                );
            }
        }
    }
}

#[test]
fn falling_back_from_pressure_is_said_once() {
    let mut t = TouchRig::new();
    t.r.m.ui.touch_velocity = TouchVelocity::Pressure;
    let at = t.device_point(t.pad(0));
    t.feed(&tap_events(1, at, 0, Order::SameFrame));
    assert!(
        t.r.status().contains("pads play by position"),
        "{}",
        t.r.status()
    );
    t.r.m.session.message.clear();
    t.feed(&tap_events(2, at, 1, Order::SameFrame));
    assert!(!t.r.status().contains("by position"), "{}", t.r.status());
}

/// Fingers going down together on separate slots, each with the captured touch-down pressure.
fn chord_events(pads: &[Pos2], t: &TouchRig, base: i32, lift: bool) -> Vec<Ev> {
    let mut evs = Vec::new();
    for (slot, p) in pads.iter().enumerate() {
        let [x, y] = t.device_point(*p);
        evs.push(abs(ABS_MT_SLOT, slot as i32));
        if lift {
            evs.extend([abs(ABS_MT_PRESSURE, 0), abs(ABS_MT_TRACKING_ID, -1)]);
        } else {
            evs.extend([
                abs(ABS_MT_TRACKING_ID, base + slot as i32),
                abs(ABS_MT_POSITION_X, x),
                abs(ABS_MT_POSITION_Y, y),
                abs(ABS_MT_PRESSURE, 10),
                abs(ABS_MT_TOUCH_MAJOR, 1 + slot as i32 % 3),
            ]);
        }
    }
    evs.push(SYN);
    evs
}

#[test]
fn three_and_four_finger_chords_all_sound_in_every_mode() {
    for mode in TouchVelocity::ALL {
        for n in [3usize, 4] {
            let mut t = TouchRig::new();
            t.r.m.ui.touch_velocity = mode;
            for round in 0..3 {
                let pads: Vec<Pos2> = (0..n).map(|i| t.pad(i)).collect();
                let down = chord_events(&pads, &t, 10 * round + 1, false);
                t.feed(&down);
                let v = t.velocities();
                assert_eq!(v.len(), n, "{mode:?} {n} fingers");
                assert!(v.iter().all(|&v| v >= AUDIBLE_FLOOR), "{mode:?}: {v:?}");
                assert!(peak(&t.r.run(0.08)) > 0.1, "{mode:?} {n}");
                t.feed(&chord_events(&pads, &t, 0, true));
                t.r.run(0.3);
            }
        }
    }
}

#[test]
fn touch_velocity_is_chosen_in_settings_and_kept_for_the_next_launch() {
    use super::super::screen::{self, ScreenId};
    use crate::startup::Open;
    let root = super::scratch("touch-velocity");
    let (mut r, _) = super::persist::start(&root, &Open::Default, false, &super::persist::LISTING);
    assert_eq!(r.m.ui.touch_velocity, TouchVelocity::Full, "the default");
    let row = super::super::settings::rows(&r.m)
        .iter()
        .position(|(label, _)| label == "Touch Velocity")
        .expect("a Settings row");
    r.m.ui.settings.at = row;
    let settings = screen::get(ScreenId::Settings);
    settings.minus_plus(&mut r.m, 1);
    assert_eq!(r.m.ui.touch_velocity, TouchVelocity::Position);
    assert!(r.status().contains("POSITION"), "{}", r.status());
    settings.minus_plus(&mut r.m, 1);
    assert_eq!(r.m.ui.touch_velocity, TouchVelocity::Pressure);
    r.m.closing();
    let (r, _) = super::persist::start(&root, &Open::Default, false, &super::persist::LISTING);
    assert_eq!(r.m.ui.touch_velocity, TouchVelocity::Pressure);
    let file: serde_json::Value = serde_json::from_slice(
        &std::fs::read(crate::dirs::Dirs::under(&root).settings_file()).unwrap(),
    )
    .unwrap();
    assert_eq!(file["touchVelocity"], "pressure");
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn the_touch_log_has_a_line_per_down_and_up_with_raw_values_and_the_outcome() {
    let dir = super::scratch("touch-log");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("touch.log");
    let mut t = TouchRig::new();
    let direct = std::mem::replace(
        &mut t.direct,
        DirectTouch::with(Touch::with_source(channel().1)),
    );
    t.direct = direct.logging(&path);
    let at = t.device_point(t.pad(0));
    t.feed(&tap_events(1, at, 0, Order::SameFrame));
    t.feed(&tap_events(2, at, 1, Order::NextFrame));
    let text = std::fs::read_to_string(&path).unwrap();
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), 5, "{text}");
    assert!(lines[0].starts_with('#'));
    let down = lines[1];
    for want in [
        " down id=",
        "pressure=10 major=2",
        "hit=pad1 vel=127 src=full",
    ] {
        assert!(down.contains(want), "{want}: {down}");
    }
    assert!(lines[2].contains(" up ") && lines[2].contains("pressure=0 major=0"));
    assert!(
        lines[3].contains("pressure=- major=-") && lines[3].contains("vel=127"),
        "the next frame's pressure is not known at the down: {}",
        lines[3]
    );
    assert!(!text.contains("/dev/") && !text.contains(DEVICE), "{text}");
    std::fs::remove_dir_all(&dir).unwrap();
}
