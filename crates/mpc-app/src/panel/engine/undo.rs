//! Undo and redo in the panel's words: with nothing left one way, the notice says what the
//! other way would bring back and which buttons do it.

use super::EngineModel;

/// After UNDO or REDO: when there was nothing to do, name the other way.
pub fn nothing_note(m: &mut EngineModel, undo: bool) {
    let h = m.deck.history();
    let other = if undo { h.next_redo() } else { h.next_undo() };
    if !m.session.message.starts_with("nothing to") {
        return;
    }
    let word = if undo { "undo" } else { "redo" };
    let note = match other {
        Some((name, at)) if undo => {
            format!(
                "nothing to undo - SHIFT + + redoes {at}/{}: {name}",
                h.len()
            )
        }
        Some((name, at)) => {
            format!(
                "nothing to redo - SHIFT + - undoes {at}/{}: {name}",
                h.len()
            )
        }
        None => format!("nothing to {word}: no edits yet"),
    };
    m.say(note);
}
