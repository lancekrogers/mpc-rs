//! Window touches, the direct touchscreen, the mouse and keys through one expression engine:
//! velocity at the press, pressure while held, kept per pad for whatever plays it.

use std::collections::BTreeMap;

use egui::{Key, Pos2, Rect};
use mpc_core::PADS;
use mpc_core::expression::{
    ContactKey, ExpressionEngine, Hit, PressureUpdate, Readout, Sample, TouchVelocity,
    VelocitySource,
};

use crate::layout::KEY_VELOCITY;

pub const DIRECT_DEVICE: u64 = u64::MAX - 1;
pub const MOUSE_DEVICE: u64 = u64::MAX - 2;
pub const KEY_DEVICE: u64 = u64::MAX - 3;

pub fn touch_key(device: u64, id: u64) -> ContactKey {
    ContactKey { device, id }
}

pub fn mouse_key() -> ContactKey {
    ContactKey {
        device: MOUSE_DEVICE,
        id: 0,
    }
}

pub fn key_key(key: Key) -> ContactKey {
    ContactKey {
        device: KEY_DEVICE,
        id: key as u64,
    }
}

/// Height in the pad, 0 at the bottom edge, 1 at the top, past either outside it.
fn up_in(rect: Rect, pos: Pos2) -> f32 {
    (rect.bottom() - pos.y) / rect.height()
}

#[derive(Debug, Default)]
pub struct PadExpression {
    pub engine: ExpressionEngine,
    now: f64,
    rects: BTreeMap<ContactKey, Rect>,
    pressure: [Option<f64>; PADS],
}

impl PadExpression {
    /// Once a frame, before the frame's input: the clock, and pressure the limiter held back.
    pub fn tick(&mut self, now: f64) {
        self.now = now;
        let pressure = &mut self.pressure;
        self.engine.tick(now, |u| keep(pressure, u));
    }

    pub fn down(
        &mut self,
        key: ContactKey,
        pad: usize,
        rect: Rect,
        pos: Pos2,
        force: Option<f64>,
        area: Option<f64>,
    ) -> Hit {
        if rect.height() <= 0.0 {
            return self.press(key, pad, KEY_VELOCITY);
        }
        self.rects.insert(key, rect);
        let s = Sample {
            time: self.now,
            up: up_in(rect, pos),
            force,
            area,
        };
        let mut hit = self.engine.down(key, pad, s);
        if key.device == MOUSE_DEVICE {
            hit.pressure = self.engine.follow_height(key, s.up).unwrap_or(hit.pressure);
        }
        hit
    }

    pub fn set_touch(&mut self, mode: TouchVelocity) {
        self.engine.settings.touch = mode;
    }

    /// Whether the newest touch asked for Pressure and was played by position instead.
    pub fn fell_back(&self) -> bool {
        self.engine.last.is_some_and(|r| r.fallback)
    }

    pub fn press(&mut self, key: ContactKey, pad: usize, velocity: u8) -> Hit {
        self.rects.remove(&key);
        self.engine
            .press(key, pad, velocity, VelocitySource::Key, self.now)
    }

    pub fn moved(&mut self, key: ContactKey, pos: Pos2, force: Option<f64>, area: Option<f64>) {
        let Some(rect) = self.rects.get(&key) else {
            return;
        };
        let s = Sample {
            time: self.now,
            up: up_in(*rect, pos),
            force,
            area,
        };
        if let Some(u) = self.engine.moved(key, s) {
            keep(&mut self.pressure, u);
        }
    }

    pub fn up(&mut self, key: ContactKey) -> Option<usize> {
        self.rects.remove(&key);
        self.engine.up(key)
    }

    /// Lets go of every contact from one device (it was lost, or the window lost focus).
    pub fn release_device(&mut self, device: u64) {
        let keys: Vec<ContactKey> = self
            .engine
            .held()
            .map(|(k, _)| k)
            .filter(|k| k.device == device)
            .collect();
        for k in keys {
            self.up(k);
        }
    }

    /// The newest pressure of each pad since the last call. The grid plays no Pad FX, so
    /// only the panel's Pad FX page takes it.
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn take_pressure(&mut self) -> Vec<PressureUpdate> {
        (0..PADS)
            .filter_map(|pad| {
                self.pressure[pad]
                    .take()
                    .map(|pressure| PressureUpdate { pad, pressure })
            })
            .collect()
    }

    pub fn readout(&self) -> String {
        match &self.engine.last {
            None => "EXPR    none yet".into(),
            Some(r) => describe(r),
        }
    }
}

fn keep(pressure: &mut [Option<f64>; PADS], u: PressureUpdate) {
    if let Some(p) = pressure.get_mut(u.pad) {
        *p = Some(u.pressure);
    }
}

/// Short enough not to be the widest probe row (the window PATH row runs to 91 characters).
fn describe(r: &Readout) -> String {
    let opt = |v: Option<f64>| v.map_or("-".into(), |v| format!("{v:.3}"));
    let range = r.learned.map_or(String::new(), |(n, used, (lo, hi))| {
        let n = n.min(999);
        if used {
            format!("  used {lo:.2}-{hi:.2} n{n}")
        } else {
            format!("  learning n{n}")
        }
    });
    let source = if r.fallback {
        "position*"
    } else {
        r.source.label()
    };
    format!(
        "EXPR    pad {} vel {} {source}  force {} area {}  press {:.2}{range}",
        r.pad + 1,
        r.velocity,
        opt(r.force),
        opt(r.area),
        r.pressure
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::{pad_rects, velocity_at};
    use egui::{pos2, vec2};

    const READOUT_CHARS: usize = 88;

    fn rects() -> [Rect; PADS] {
        pad_rects(Rect::from_min_size(pos2(0.0, 0.0), vec2(400.0, 400.0)), 0.0)
    }

    #[test]
    fn by_position_velocity_matches_the_height_rule() {
        let r = rects();
        let mut e = PadExpression::default();
        e.set_touch(TouchVelocity::Position);
        for i in 0..=120 {
            let pos = pos2(150.0, 190.0 + i as f32 * 1.37);
            let pad = 5;
            let hit = e.down(touch_key(1, 1), pad, r[pad], pos, None, None);
            assert_eq!(hit.velocity, velocity_at(r[pad], pos), "{pos:?}");
        }
    }

    #[test]
    fn a_drag_on_the_pad_is_pressure_and_the_readout_shows_it() {
        let r = rects();
        let mut e = PadExpression::default();
        e.set_touch(TouchVelocity::Position);
        assert_eq!(e.readout(), "EXPR    none yet");
        e.tick(1.0);
        let k = mouse_key();
        let hit = e.down(k, 0, r[0], pos2(50.0, 390.0), None, None);
        assert!(hit.pressure < 0.2);
        e.tick(1.1);
        e.moved(k, pos2(50.0, 310.0), None, None);
        let got = e.take_pressure();
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].pad, 0);
        assert!(got[0].pressure > 0.8, "{got:?}");
        assert!(e.take_pressure().is_empty(), "taken");
        let line = e.readout();
        assert!(
            line.contains("pad 1") && line.contains(" position "),
            "{line}"
        );
        assert!(
            line.contains("force -") && line.contains("press 0.90"),
            "{line}"
        );
        assert_eq!(e.up(k), Some(0));
        e.moved(k, pos2(50.0, 300.0), None, None);
        assert!(e.take_pressure().is_empty());
    }

    #[test]
    fn the_readout_names_force_once_learned() {
        let r = rects();
        let mut e = PadExpression::default();
        e.set_touch(TouchVelocity::Pressure);
        for (i, f) in [0.1, 0.6, 0.3, 0.5, 0.2, 0.4].into_iter().enumerate() {
            let k = touch_key(4, i as u64);
            e.down(k, 2, r[2], r[2].center(), Some(f), Some(0.2));
            e.up(k);
        }
        let hit = e.down(touch_key(4, 9), 2, r[2], r[2].center(), Some(0.55), None);
        assert_eq!(hit.source, VelocitySource::Force);
        let line = e.readout();
        assert!(
            line.contains(" force  force 0.550") && line.contains("used"),
            "{line}"
        );
    }

    #[test]
    fn the_longest_readout_fits() {
        let r = Readout {
            pad: 15,
            velocity: 127,
            source: VelocitySource::Position,
            force: Some(1.0),
            area: Some(0.999),
            pressure: 1.0,
            fallback: true,
            learned: Some((u32::MAX, false, (1.0, 1.0))),
        };
        let line = describe(&r);
        assert!(
            line.chars().count() <= READOUT_CHARS,
            "{} {line}",
            line.len()
        );
    }

    #[test]
    fn keys_keep_their_velocity_and_a_lost_device_lets_go() {
        let r = rects();
        let mut e = PadExpression::default();
        assert_eq!(
            e.press(key_key(Key::Z), 0, KEY_VELOCITY).velocity,
            KEY_VELOCITY
        );
        e.down(
            touch_key(DIRECT_DEVICE, 1),
            3,
            r[3],
            r[3].center(),
            None,
            None,
        );
        e.down(
            touch_key(DIRECT_DEVICE, 2),
            4,
            r[4],
            r[4].center(),
            None,
            None,
        );
        e.release_device(DIRECT_DEVICE);
        let held: Vec<_> = e.engine.held().map(|(_, p)| p).collect();
        assert_eq!(held, vec![0]);
    }

    fn touch(id: u64, phase: egui::TouchPhase, pos: Pos2, force: Option<f32>) -> egui::Event {
        egui::Event::Touch {
            device_id: egui::TouchDeviceId(5),
            id: egui::TouchId(id),
            phase,
            pos,
            force,
        }
    }

    #[test]
    fn a_screen_that_reports_force_plays_by_force_through_the_probe() {
        use crate::input::Probe;
        use egui::TouchPhase::{End, Move, Start};
        let r = rects();
        let mut p = Probe::default();
        p.expr.set_touch(TouchVelocity::Pressure);
        let top = r[0].center_top() + vec2(0.0, 2.0);
        for (i, f) in [0.1, 0.7, 0.3, 0.5, 0.2, 0.6].into_iter().enumerate() {
            let id = i as u64;
            p.handle(
                &[touch(id, Start, top, Some(f)), touch(id, End, top, None)],
                &r,
            );
        }
        p.expr.tick(1.0);
        let hits = p.handle(&[touch(9, Start, top, Some(0.12))], &r);
        assert!(
            hits[0].velocity < 60,
            "a light touch high on the pad: {hits:?}"
        );
        assert!(
            p.expr.readout().contains(" force  "),
            "{}",
            p.expr.readout()
        );
        p.expr.tick(1.1);
        p.handle(&[touch(9, Move, top, Some(0.6))], &r);
        let got = p.expr.take_pressure();
        assert_eq!(got.len(), 1);
        assert!(got[0].pressure > 0.7, "{got:?}");
    }

    #[test]
    fn a_mouse_drag_on_a_held_pad_is_pressure() {
        use crate::input::Probe;
        let r = rects();
        let mut p = Probe::default();
        let button = |pos, pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        p.expr.tick(2.0);
        p.handle(&[button(r[5].center_bottom() - vec2(0.0, 1.0), true)], &r);
        p.expr.tick(2.1);
        p.handle(
            &[egui::Event::PointerMoved(
                r[5].center_top() - vec2(0.0, 9.0),
            )],
            &r,
        );
        let got = p.expr.take_pressure();
        assert_eq!((got[0].pad, got[0].pressure), (5, 1.0));
        p.handle(&[button(r[5].center_top(), false)], &r);
        p.expr.tick(2.2);
        p.handle(&[egui::Event::PointerMoved(r[5].center())], &r);
        assert!(p.expr.take_pressure().is_empty(), "released");
    }
}
