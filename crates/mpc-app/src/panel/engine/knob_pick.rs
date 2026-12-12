//! KNOB FX held and the encoder, the arrows or the wheel turned: the next or previous Knob FX
//! is loaded and named, from any screen. The press already engaged or disengaged it, so the
//! first turn puts that back: holding to choose leaves on or off as it was. A tap that turns it
//! on leaves a few seconds to choose with the encoder or the arrows, for one finger. The wheel
//! over the KNOB FX button steps it without a hold. SHIFT + KNOB FX still opens FX SELECT.

use mpc_audio::Command;
use mpc_core::fx::FxCommand;
use mpc_core::fx::knob::knob_fx_names;

use super::EngineModel;

/// Seconds after a tap that turned the Knob FX on in which a turn chooses it.
pub const WINDOW: f64 = 4.0;

#[derive(Debug, Default)]
pub struct KnobPickUi {
    /// KNOB FX is held from a plain press.
    held: bool,
    /// The press's engage or disengage was put back by a turn.
    restored: bool,
    /// Until when a turn chooses the effect after a tap.
    until: f64,
}

pub fn pressed(m: &mut EngineModel) {
    m.ui.knob_pick = KnobPickUi {
        held: true,
        restored: false,
        until: 0.0,
    };
}

pub fn released(m: &mut EngineModel) {
    let ui = &mut m.ui.knob_pick;
    let tapped = ui.held && !ui.restored;
    ui.held = false;
    if tapped && super::fx::knob_fx_on(m) {
        m.ui.knob_pick.until = m.now + WINDOW;
        let note = m.session.message.clone();
        m.say(format!(
            "{note} - turn the encoder or press Up/Down now to choose another"
        ));
    }
}

/// KNOB FX is held, or was just tapped on: a turn chooses the effect.
pub fn picking(m: &EngineModel) -> bool {
    m.ui.knob_pick.held || m.now < m.ui.knob_pick.until
}

/// Any other control, or SHIFT + KNOB FX, ends the choosing a tap left open.
pub fn other(m: &mut EngineModel, id: &str, shifted: bool) {
    if id != "shift" && (id != "knobfx" || shifted) {
        m.ui.knob_pick.until = 0.0;
    }
}

/// True while a turn of `id` steps the Knob FX instead of doing its own job.
pub fn takes(m: &EngineModel, id: &str) -> bool {
    id == "knobfx" || picking(m) && matches!(id, "encoder" | "arrows")
}

/// `dir` effects on, wrapping round the list.
pub fn step(m: &mut EngineModel, dir: i32) {
    if dir == 0 {
        return;
    }
    if m.ui.knob_pick.held && !m.ui.knob_pick.restored {
        m.ui.knob_pick.restored = true;
        let back = !super::fx::knob_fx_on(m);
        m.send([Command::Fx(FxCommand::KnobFxOn(back))]);
    }
    let names = knob_fx_names();
    let n = names.len() as i32;
    let now = names
        .iter()
        .position(|x| *x == m.session.fx.knob_fx.kind)
        .unwrap_or(0) as i32;
    let at = (now + dir).rem_euclid(n) as usize;
    if !m.ui.knob_pick.held && m.now < m.ui.knob_pick.until {
        m.ui.knob_pick.until = m.now + WINDOW;
    }
    super::fx::load_knob_fx(m, names[at]);
    let state = if super::fx::knob_fx_on(m) {
        "on"
    } else {
        "off"
    };
    m.say(format!(
        "KNOB FX {} ({}/{n}, {state}){}",
        names[at],
        at + 1,
        if m.ui.knob_pick.held {
            " - let go of KNOB FX to keep it"
        } else {
            ""
        }
    ));
}
