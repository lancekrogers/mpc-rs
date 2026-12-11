//! The Fader menu (SHIFT+PAD 9: the encoder picks a target, B3 turns the fader on or off).

use super::EngineModel;
use super::params::P;
use super::screen::{Button, Screen};
use crate::panel::model::RowKind;

use crate::panel::model::DialLook;

pub const FADER_TARGETS: [P; 7] = [
    P::Volume,
    P::Pan,
    P::Semi,
    P::AmpAttack,
    P::AmpDecay,
    P::Cutoff,
    P::KitVolume,
];

#[derive(Debug)]
pub struct MenuUi {
    pub knob_sel: usize,
    pub repeat_window: usize,
    pub fader_target: usize,
    pub fader_on: bool,
    /// SAMPLE SELECT's highlight (see `browser`).
    pub at: usize,
}

impl Default for MenuUi {
    fn default() -> Self {
        Self {
            knob_sel: 0,
            repeat_window: 1,
            fader_target: 0,
            fader_on: true,
            at: 0,
        }
    }
}

fn target(m: &EngineModel) -> P {
    FADER_TARGETS[m.ui.menus.fader_target.min(FADER_TARGETS.len() - 1)]
}

fn fader_off(m: &mut EngineModel) -> bool {
    if !m.ui.menus.fader_on {
        m.say("the fader is off: SHIFT+PAD 9, B3 turns it on");
        return true;
    }
    false
}

/// The fader moved by detents: the target of the selected pad.
pub fn fader_step(m: &mut EngineModel, steps: i32) {
    if fader_off(m) {
        return;
    }
    let p = target(m);
    for _ in 0..steps.unsigned_abs() {
        p.step(m, steps.signum());
    }
    let k = p.knob(m);
    m.say(format!("FADER {} {}", k.label, k.display));
}

/// The fader dragged to `v` (0..1).
pub fn fader_set(m: &mut EngineModel, v: f64) {
    if fader_off(m) {
        return;
    }
    let p = target(m);
    if !p.set(m, v) {
        let now = p.knob(m).meter as f64;
        let steps = ((v - now) * 20.0).round() as i32;
        for _ in 0..steps.unsigned_abs() {
            p.step(m, steps.signum());
        }
    }
}

pub fn fader_look(m: &EngineModel) -> DialLook {
    let k = target(m).knob(m);
    DialLook {
        label: k.label,
        display: if m.ui.menus.fader_on {
            k.display
        } else {
            "OFF".into()
        },
        value: super::takeover::fader_position(m, k.meter),
        active: m.ui.menus.fader_on,
        led: m.ui.menus.fader_on.then(|| super::takeover::fader_light(m)),
    }
}

pub struct FaderScreen;
pub static FADER: FaderScreen = FaderScreen;

impl Screen for FaderScreen {
    fn rows(&self, _m: &EngineModel) -> Option<RowKind> {
        Some(RowKind::Pick)
    }

    fn title(&self, m: &EngineModel) -> String {
        format!("FADER  {}", if m.ui.menus.fader_on { "ON" } else { "OFF" })
    }

    fn button(&self, m: &EngineModel, b: usize, _shift: bool) -> Option<Button> {
        (b == 2).then(|| {
            Button::new(
                if m.ui.menus.fader_on { "ON" } else { "OFF" },
                m.ui.menus.fader_on,
            )
        })
    }

    fn press(&self, m: &mut EngineModel, _b: usize, _shift: bool) {
        m.ui.menus.fader_on = !m.ui.menus.fader_on;
        let on = m.ui.menus.fader_on;
        m.say(if on { "fader on" } else { "fader off" });
    }

    fn encoder(&self, _m: &EngineModel) -> Option<&'static str> {
        Some("target")
    }

    fn turn_encoder(&self, m: &mut EngineModel, dir: i32, _shift: bool) {
        let n = FADER_TARGETS.len() as i32;
        m.ui.menus.fader_target = (m.ui.menus.fader_target as i32 + dir).clamp(0, n - 1) as usize;
    }

    fn push(&self, m: &mut EngineModel, _shift: bool) -> bool {
        let label = target(m).label(m.pad(m.sel));
        m.close_menu();
        m.say(format!("the fader moves {label}"));
        true
    }

    fn minus_plus(&self, m: &mut EngineModel, dir: i32) -> bool {
        self.turn_encoder(m, super::screen::list_step(dir), false);
        true
    }
}
