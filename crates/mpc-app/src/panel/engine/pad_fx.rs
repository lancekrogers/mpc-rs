//! Pad FX: hold a pad for its effect, at an amount set by the touch (Touch Velocity), the
//! mouse's height or full for a key; K1-K3 edit the selected effect; B1 keeps the selected
//! pad's effect on at its amount and B1 again lets it go. Up to four are heard; a fifth
//! bypasses the oldest until it is released (the engine keeps that order).

use mpc_audio::Command;
use mpc_core::PADS;
use mpc_core::fx::FxCommand;
use mpc_core::fx::pad_specs::pad_fx_specs;
use mpc_core::fx::params::EffectSpec;

use super::EngineModel;
use super::fx::{STEP, knob_of};
use super::screen::{Button, Knob, PadUse, Screen, ScreenId};
use crate::panel::model::{PadLook, Tone};

/// The least amount a touch engages an effect with, so a light or low touch is still heard.
pub const AMOUNT_FLOOR: f64 = 0.2;

const HEARD: usize = 4;

pub struct PadFxScreen;
pub static PAD_FX: PadFxScreen = PadFxScreen;

pub(super) fn pad_spec(i: usize) -> EffectSpec {
    pad_fx_specs().swap_remove(i.min(15))
}

fn name(i: usize) -> &'static str {
    pad_spec(i).name
}

/// A touch's pressure (0..1) as an effect amount.
pub fn amount(pressure: f64) -> f64 {
    if pressure.is_finite() {
        AMOUNT_FLOOR + (1.0 - AMOUNT_FLOOR) * pressure.clamp(0.0, 1.0)
    } else {
        AMOUNT_FLOOR
    }
}

fn pct(a: f64) -> u32 {
    (a * 100.0).round() as u32
}

/// The file's global latch is kept as read for term-mpc, but the panel latches per pad, so
/// the engine's is turned off without touching the project's copy.
pub(super) fn no_global_latch(m: &mut EngineModel) {
    if let Some(ctl) = m.audio.controller_mut() {
        ctl.send(Command::Fx(FxCommand::PadFxLatch(false)));
    }
}

/// A pad's pressure changed: kept for its next press, and sent to the effect it holds.
pub fn pressure(m: &mut EngineModel, local: usize, pressure: f64) {
    let Some(slot) = m.ui.fx.pressure.get_mut(local) else {
        return;
    };
    *slot = pressure.clamp(0.0, 1.0);
    let ui = &m.ui.fx;
    if m.screen != ScreenId::PadFx || !ui.held.contains(&local) || ui.latched.contains_key(&local) {
        return;
    }
    let a = amount(pressure);
    m.ui.fx.amount[local] = a;
    m.send([Command::Fx(FxCommand::PadFxPressure {
        pad: local,
        pressure: a,
    })]);
}

/// Engaged effects with their amounts, oldest first, and whether each is heard.
pub fn engaged(m: &EngineModel) -> Vec<(usize, f64, bool)> {
    let ui = &m.ui.fx;
    let n = ui.order.len();
    ui.order
        .iter()
        .enumerate()
        .map(|(i, &p)| (p, ui.amount[p], i + HEARD >= n))
        .collect()
}

/// The pad B1 acts on: the selected pad while held, else the one touched last.
fn target(m: &EngineModel) -> Option<usize> {
    let ui = &m.ui.fx;
    if ui.held.contains(&ui.pad_sel) {
        Some(ui.pad_sel)
    } else {
        ui.touched
    }
}

fn engage(m: &mut EngineModel, pad: usize) {
    if !m.ui.fx.order.contains(&pad) {
        m.ui.fx.order.push(pad);
    }
}

fn disengage(m: &mut EngineModel, pad: usize) {
    if !m.ui.fx.held.contains(&pad) && !m.ui.fx.latched.contains_key(&pad) {
        m.ui.fx.order.retain(|&p| p != pad);
    }
}

pub fn coach(m: &EngineModel) -> String {
    let on: Vec<String> = engaged(m)
        .into_iter()
        .map(|(p, a, heard)| {
            let by = if heard { "" } else { " bypassed" };
            format!("{} {}%{by}", name(p), pct(a))
        })
        .collect();
    if !m.t().playing {
        return "PLAY first - effects act on what is playing; hold a pad for its effect".into();
    }
    if on.is_empty() {
        "Hold a pad for its effect; B1 keeps it on".into()
    } else {
        format!(
            "On: {} - B1 keeps or lets go the selected pad",
            on.join(", ")
        )
    }
}

impl Screen for PadFxScreen {
    fn title(&self, m: &EngineModel) -> String {
        let i = m.ui.fx.pad_sel;
        format!("PAD FX  {:02} {}", i + 1, name(i))
    }

    fn knob(&self, m: &EngineModel, k: usize, shift: bool) -> Option<Knob> {
        if shift {
            return None;
        }
        let params = m.session.fx.pad_fx.params[m.ui.fx.pad_sel];
        knob_of(&pad_spec(m.ui.fx.pad_sel), k, params[k], Some(&params))
    }

    fn turn(&self, m: &mut EngineModel, k: usize, dir: i32, _shift: bool) {
        let pad = m.ui.fx.pad_sel;
        let v = (m.session.fx.pad_fx.params[pad][k] + dir as f64 * STEP).clamp(0.0, 1.0);
        m.send([Command::Fx(FxCommand::PadFxParam {
            pad,
            index: k,
            value: v,
        })]);
    }

    fn set_knob(&self, m: &mut EngineModel, k: usize, v: f64, _shift: bool) -> bool {
        let pad = m.ui.fx.pad_sel;
        m.send([Command::Fx(FxCommand::PadFxParam {
            pad,
            index: k,
            value: v.clamp(0.0, 1.0),
        })]);
        true
    }

    fn button(&self, m: &EngineModel, b: usize, _shift: bool) -> Option<Button> {
        if b != 0 {
            return None;
        }
        let on = target(m).is_some_and(|p| m.ui.fx.latched.contains_key(&p));
        Some(Button::new(if on { "UNLATCH" } else { "LATCH" }, on))
    }

    fn press(&self, m: &mut EngineModel, _b: usize, _shift: bool) {
        let Some(pad) = target(m) else {
            m.say("Tap a pad first: B1 keeps the selected pad's effect on");
            return;
        };
        if m.ui.fx.latched.remove(&pad).is_some() {
            m.send([Command::Fx(FxCommand::PadFxUnlatch { pad })]);
            disengage(m, pad);
            m.say(format!("{} unlatched", name(pad)));
            return;
        }
        let a = m.ui.fx.amount[pad].max(AMOUNT_FLOOR);
        m.ui.fx.amount[pad] = a;
        m.ui.fx.latched.insert(pad, a);
        engage(m, pad);
        m.send([Command::Fx(FxCommand::PadFxLatchPad { pad, pressure: a })]);
        m.say(format!(
            "{} latched at {}%: select it and B1 again to let go",
            name(pad),
            pct(a)
        ));
    }

    fn pad(&self, m: &mut EngineModel, local: usize, _velocity: u8) -> PadUse {
        m.ui.fx.pad_sel = local;
        m.ui.fx.touched = Some(local);
        if let Some(a) = m.ui.fx.latched.get(&local) {
            m.say(format!(
                "{} latched at {}%: B1 lets go",
                name(local),
                pct(*a)
            ));
            return PadUse::Used;
        }
        let a = amount(m.ui.fx.pressure[local.min(15)]);
        m.ui.fx.amount[local] = a;
        m.ui.fx.held.insert(local);
        engage(m, local);
        m.send([Command::Fx(FxCommand::PadFxDown {
            pad: local,
            pressure: a,
        })]);
        m.say(format!("{} at {}%: B1 keeps it on", name(local), pct(a)));
        PadUse::Held
    }

    fn pad_up(&self, m: &mut EngineModel, pad: usize) {
        let local = pad % PADS;
        if m.ui.fx.held.remove(&local) {
            m.send([Command::Fx(FxCommand::PadFxUp { pad: local })]);
            disengage(m, local);
        }
    }

    fn pad_look(&self, m: &EngineModel, local: usize) -> Option<PadLook> {
        let ui = &m.ui.fx;
        let on = engaged(m).into_iter().find(|e| e.0 == local);
        let latched = ui.latched.contains_key(&local);
        Some(PadLook {
            name: name(local).to_string(),
            color: if latched { Tone::Green } else { Tone::Orange },
            lit: true,
            flash: match on {
                Some((_, _, true)) if latched => 0.6,
                Some((_, _, true)) => 0.9,
                _ => 0.0,
            },
            selected: local == ui.pad_sel,
            muted: on.is_some_and(|e| !e.2),
            tags: on.map_or(String::new(), |e| format!("{}%", pct(e.1))),
            level: on.map(|e| e.1 as f32),
        })
    }

    fn leave(&self, m: &mut EngineModel) {
        let held: Vec<usize> = std::mem::take(&mut m.ui.fx.held).into_iter().collect();
        for &pad in &held {
            disengage(m, pad);
        }
        m.send(
            held.into_iter()
                .map(|pad| Command::Fx(FxCommand::PadFxUp { pad })),
        );
    }
}
