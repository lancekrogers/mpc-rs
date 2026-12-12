//! KNOB FX held and the encoder, the arrows or the wheel turned: the next or previous Knob FX
//! is loaded and named, from any screen. The press already engaged or disengaged it, so the
//! first turn puts that back: holding to choose leaves on or off as it was. The wheel over the
//! KNOB FX button steps it without a hold. SHIFT + KNOB FX still opens FX SELECT.

use mpc_audio::Command;
use mpc_core::fx::FxCommand;
use mpc_core::fx::knob::knob_fx_names;

use super::EngineModel;

#[derive(Debug, Default)]
pub struct KnobPickUi {
    /// KNOB FX is held from a plain press.
    held: bool,
    /// The press's engage or disengage was put back by a turn.
    restored: bool,
}

pub fn pressed(m: &mut EngineModel) {
    m.ui.knob_pick = KnobPickUi {
        held: true,
        restored: false,
    };
}

pub fn released(m: &mut EngineModel) {
    m.ui.knob_pick.held = false;
}

pub fn held(m: &EngineModel) -> bool {
    m.ui.knob_pick.held
}

/// True while a turn of `id` steps the Knob FX instead of doing its own job.
pub fn takes(m: &EngineModel, id: &str) -> bool {
    id == "knobfx" || m.ui.knob_pick.held && matches!(id, "encoder" | "arrows")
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
