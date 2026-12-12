//! ERASE and COPY by taps, for a mouse or one finger: a quick tap of ERASE with nothing else
//! pressed arms it for one pad; a quick SHIFT + ERASE arms COPY for a source pad, then a
//! destination pad. The pad tap does what the hold would and disarms. A second ERASE tap, BACK
//! (Esc), any other control or [`TIMEOUT`] seconds without a pad cancel it. The holds work as
//! before.
//!
//! The other holds need no latch: a tap of PAD BANK already steps the bank, MUTE and NOTE
//! REPEAT already latch with a tap, and a tap of SAMPLE or SAMPLE SELECT opens its page.

use super::EngineModel;
use super::pads::Role;
use super::screen::ScreenId;

/// Seconds an armed ERASE or COPY waits for a pad.
pub const TIMEOUT: f64 = 8.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Armed {
    Erase,
    /// The source, once tapped.
    Copy(Option<usize>),
}

#[derive(Debug, Default)]
pub struct LatchUi {
    pub armed: Option<Armed>,
    at: f64,
}

pub fn armed(m: &EngineModel) -> Option<Armed> {
    m.ui.latch.armed
}

fn arm(m: &mut EngineModel, a: Armed) {
    m.ui.latch.armed = Some(a);
    m.ui.latch.at = m.now;
}

/// ERASE was tapped: armed for the next pad.
pub fn arm_erase(m: &mut EngineModel) {
    arm(m, Armed::Erase);
    let what = super::coach::erase_what(m);
    m.say(format!(
        "ERASE armed: {what}; tap ERASE again or Esc to cancel"
    ));
}

/// SHIFT + ERASE was tapped with no pad picked: COPY waits for a source pad.
pub fn arm_copy(m: &mut EngineModel) {
    arm(m, Armed::Copy(None));
    m.ui.copy_events = false;
    m.say(format!(
        "COPY armed: tap the {} to copy from; tap ERASE again or Esc to cancel",
        what(m)
    ));
}

/// A choice was made while armed: the wait starts again.
pub fn keep(m: &mut EngineModel) {
    m.ui.latch.at = m.now;
}

fn what(m: &EngineModel) -> &'static str {
    if m.screen == ScreenId::Seq {
        "sequence's pad"
    } else {
        "pad"
    }
}

pub fn cancel(m: &mut EngineModel, why: &str) {
    if let Some(a) = m.ui.latch.armed.take() {
        let name = if a == Armed::Erase { "ERASE" } else { "COPY" };
        m.say(format!("{name} cancelled{why}"));
    }
}

/// Once a tick: an armed latch with no pad for [`TIMEOUT`] seconds lets go.
pub fn tick(m: &mut EngineModel) {
    if m.ui.latch.armed.is_some() && m.now - m.ui.latch.at > TIMEOUT {
        cancel(m, ": no pad was tapped");
    }
}

/// A control other than a pad was pressed. True when the press only cancelled the latch;
/// SHIFT + ERASE cancels it and goes on to COPY.
pub fn control(m: &mut EngineModel, id: &str, shifted: bool) -> bool {
    if m.ui.latch.armed.is_none()
        || id == "shift"
        || matches!(id, "b1" | "b2") && super::copy_with::copying_pad(m)
    {
        return false;
    }
    cancel(m, "");
    if id == "back" || (id == "erase" && !shifted) {
        m.holds.mark_done(id);
        return true;
    }
    false
}

/// A pad tapped while armed: the erase or copy. None when nothing is armed.
pub fn pad(m: &mut EngineModel, local: usize, abs: usize, velocity: u8) -> Option<Role> {
    match m.ui.latch.armed? {
        Armed::Erase => {
            m.ui.latch.armed = None;
            Some(m.erase_pad(local, abs, velocity))
        }
        Armed::Copy(None) => {
            let from = abs;
            if m.screen != ScreenId::Seq {
                m.sel = abs;
            }
            arm(m, Armed::Copy(Some(from)));
            let name = copy_name(m, from);
            m.say(format!(
                "COPY {name}: tap the {} to copy to; tap ERASE again or Esc to cancel",
                what(m)
            ));
            Some(Role::Nothing)
        }
        Armed::Copy(Some(from)) if from == abs => {
            m.say("that is the source: tap another pad to copy to");
            Some(Role::Nothing)
        }
        Armed::Copy(Some(from)) => {
            m.ui.latch.armed = None;
            m.copy = Some(super::Copy {
                seq: m.screen == ScreenId::Seq,
                from,
                to: vec![abs],
            });
            m.finish_copy();
            Some(Role::Nothing)
        }
    }
}

/// The source as the coach line names it.
pub fn copy_name(m: &EngineModel, from: usize) -> String {
    if m.screen == ScreenId::Seq {
        format!("SEQ {}", from + 1)
    } else {
        format!("pad {}", m.pad_label(from))
    }
}

/// The coach line while armed.
pub fn coach(m: &EngineModel) -> Option<String> {
    Some(match m.ui.latch.armed? {
        Armed::Erase => format!(
            "ERASE armed - {}; tap ERASE again or Esc to cancel",
            super::coach::erase_what(m)
        ),
        Armed::Copy(None) => format!("COPY armed - tap the {} to copy from; Esc cancels", what(m)),
        Armed::Copy(Some(from)) if m.screen != ScreenId::Seq => format!(
            "COPY {}, {} - tap the pad to copy to; Esc cancels",
            copy_name(m, from),
            super::copy_with::hint(m)
        ),
        Armed::Copy(Some(from)) => format!(
            "COPY {} - tap the {} to copy to; Esc cancels",
            copy_name(m, from),
            what(m)
        ),
    })
}
