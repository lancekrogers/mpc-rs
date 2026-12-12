//! ERASE held while turning a pad-parameter knob in Sample Mode, or moving the FADER set to a
//! pad parameter: asks, then erases that parameter's automation for the selected pad in the
//! current sequence (guide p.41). ERASE + MUTE asks the same way for every recorded mute in
//! the current sequence.

use mpc_core::project::AutoParam;

use super::EngineModel;
use super::params::P;
use super::screen::{Button, ScreenId};
use super::seq::current;

fn auto_param(p: P) -> Option<AutoParam> {
    Some(match p {
        P::Volume => AutoParam::Volume,
        P::Pan => AutoParam::Pan,
        P::Semi => AutoParam::Semi,
        P::Fine => AutoParam::Fine,
        P::AmpAttack => AutoParam::AmpAttack,
        P::AmpDecay => AutoParam::AmpDecay,
        P::FenvAttack => AutoParam::FenvAttack,
        P::FenvDecay => AutoParam::FenvDecay,
        P::FenvDepth => AutoParam::FenvDepth,
        P::VelSens => AutoParam::VelSens,
        P::Offset => AutoParam::Offset,
        P::Cutoff => AutoParam::Cutoff,
        P::Reso => AutoParam::Reso,
        _ => None?,
    })
}

/// Stands for every pad in an ask.
const ANY_PAD: u8 = u8::MAX;

fn matches(a: &mpc_core::project::AutoEvent, pad: u8, param: AutoParam) -> bool {
    (pad == ANY_PAD || a.pad == pad) && a.param == param
}

fn count(m: &EngineModel, pad: u8, param: AutoParam) -> usize {
    m.session.project.sequences[current(m)]
        .automation
        .iter()
        .filter(|a| matches(a, pad, param))
        .count()
}

/// ERASE + MUTE: asks, then erases every recorded mute in the current sequence.
pub fn ask_mutes(m: &mut EngineModel) {
    let seq = current(m) + 1;
    let n = count(m, ANY_PAD, AutoParam::Mute);
    if n == 0 {
        m.say(format!("no recorded mutes in SEQ {seq:02}"));
        return;
    }
    m.ui.erase_auto = Some((ANY_PAD, AutoParam::Mute));
    m.say(format!(
        "erase the {n} recorded mutes in SEQ {seq:02}? B3 Do It, B1 Cancel"
    ));
}

/// K`k` turned with ERASE held.
pub fn ask(m: &mut EngineModel, k: usize, shift: bool) {
    let p = if m.screen == ScreenId::Sample && !super::fx::knob_fx_on(m) {
        let shift = shift && super::sample::param(m, k, true).is_some();
        super::sample::param(m, k, shift)
    } else {
        None
    };
    ask_for(m, p);
}

/// The FADER moved with ERASE held.
pub fn ask_fader(m: &mut EngineModel) {
    let p =
        m.ui.menus
            .fader_on
            .then(|| super::takeover::fader_target(m));
    ask_for(m, p);
}

fn ask_for(m: &mut EngineModel, p: Option<P>) {
    let Some(param) = p.and_then(auto_param) else {
        m.say("ERASE + a knob erases automation of a pad parameter in Sample Mode");
        return;
    };
    let pad = m.sel as u8;
    let (label, seq) = (m.pad_label(m.sel), current(m) + 1);
    let name = format!("{param:?}").to_uppercase();
    if count(m, pad, param) == 0 {
        m.say(format!("no {name} automation on {label} in SEQ {seq:02}"));
        return;
    }
    m.ui.erase_auto = Some((pad, param));
    m.say(format!(
        "erase {name} automation on {label} in SEQ {seq:02}? B3 Do It, B1 Cancel"
    ));
}

/// ERASE + a pad while SEQ REC is armed: asks, then erases every event of that pad in the
/// current sequence.
pub fn ask_events(m: &mut EngineModel, pad: usize) {
    m.ui.erase_events = Some(pad as u8);
    m.say(format!(
        "Erase all events for pad {}? B3 Do It, B1 Cancel",
        m.pad_label(pad)
    ));
}

/// The function buttons while asking: B1 Cancel, B3 Do It.
pub fn button(m: &EngineModel, b: usize) -> Option<Option<Button>> {
    if m.ui.erase_auto.is_none() && m.ui.erase_events.is_none() {
        return None;
    }
    Some(match b {
        0 => Some(Button::new("CANCEL", false)),
        2 => Some(Button::new("DO IT", true)),
        _ => None,
    })
}

/// A function button while asking; false when not asking.
pub fn press(m: &mut EngineModel, b: usize) -> bool {
    if let Some(pad) = m.ui.erase_events.take() {
        if b != 2 {
            m.say("erase cancelled");
            return true;
        }
        let i = current(m);
        let label = m.pad_label(pad as usize);
        m.undo_point(format!("erase pad {label} events in SEQ {}", i + 1));
        let seq = &mut m.session.project.sequences[i];
        let before = seq.events.len();
        seq.events.retain(|e| e.pad != pad);
        let n = before - seq.events.len();
        m.sequence_changed(i);
        m.say(format!(
            "{n} event{} of pad {} erased (SHIFT + - undoes)",
            if n == 1 { "" } else { "s" },
            m.pad_label(pad as usize)
        ));
        return true;
    }
    let Some((pad, param)) = m.ui.erase_auto.take() else {
        return false;
    };
    if b != 2 {
        m.say("erase cancelled");
        return true;
    }
    let n = count(m, pad, param);
    let i = current(m);
    m.undo_point(format!(
        "erase {} automation in SEQ {}",
        param.name(),
        i + 1
    ));
    m.session.project.sequences[i]
        .automation
        .retain(|a| !matches(a, pad, param));
    m.sequence_changed(i);
    m.say(format!(
        "{n} {} automation events erased",
        format!("{param:?}").to_uppercase()
    ));
    true
}
