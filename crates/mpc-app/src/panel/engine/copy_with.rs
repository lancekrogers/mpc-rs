//! COPY of a pad, held (SHIFT + ERASE) or tapped: B1 copies the sample only, as before; B2
//! also copies the source pad's events in the current sequence onto each target pad.

use super::EngineModel;
use super::latch::Armed;
use super::screen::{Button, ScreenId};

/// A pad copy is waiting for its source or its targets.
pub fn copying_pad(m: &EngineModel) -> bool {
    match (&m.copy, super::latch::armed(m)) {
        (Some(c), _) => !c.seq,
        (None, Some(Armed::Copy(_))) => m.screen != ScreenId::Seq,
        _ => false,
    }
}

/// B1-B3 while a pad copy waits.
pub fn button(m: &EngineModel, b: usize) -> Option<Option<Button>> {
    if !copying_pad(m) {
        return None;
    }
    Some(match b {
        0 => Some(Button::new("SAMPLE ONLY", !m.ui.copy_events)),
        1 => Some(Button::new("+ EVENTS", m.ui.copy_events)),
        _ => None,
    })
}

/// A function button while a pad copy waits; false otherwise.
pub fn press(m: &mut EngineModel, b: usize) -> bool {
    if !copying_pad(m) {
        return false;
    }
    match b {
        0 => m.ui.copy_events = false,
        1 => m.ui.copy_events = true,
        _ => return true,
    }
    super::latch::keep(m);
    let seq = super::seq::current(m) + 1;
    m.say(if m.ui.copy_events {
        format!("COPY sample and its events in SEQ {seq}; B1 for the sample only")
    } else {
        "COPY the sample only; B2 also copies its events".to_string()
    });
    true
}

/// What the choice adds to a coach line.
pub fn hint(m: &EngineModel) -> &'static str {
    if m.ui.copy_events {
        "with events (B1 sample only)"
    } else {
        "sample only (B2 + events)"
    }
}

/// After the pad was copied: its events too, when chosen. Returns how many were copied.
pub fn copy_events(m: &mut EngineModel, from: usize, to: &[usize]) -> Option<usize> {
    if !m.ui.copy_events {
        return None;
    }
    let i = super::seq::current(m);
    let to: Vec<u8> = to.iter().map(|&t| t as u8).collect();
    let n =
        mpc_core::seqtools::copy_pad_events(&mut m.session.project.sequences[i], from as u8, &to);
    m.sequence_changed(i);
    Some(n)
}
