//! Buttons held down: when each went down and whether anything was done while it was held.
//! A quick tap of SHIFT with nothing else latches it for the next control.

use std::collections::BTreeMap;

use crate::panel::model::ControlId;

/// A press shorter than this, with nothing else done meanwhile, is a tap.
pub const TAP: f64 = 0.35;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hold {
    pub at: f64,
    /// Another control or a pad was used while this was held.
    pub used: bool,
    /// The press itself already did all it does (it turned a latched mode off).
    pub done: bool,
}

#[derive(Debug, Default)]
pub struct Holds {
    down: BTreeMap<ControlId, Hold>,
    /// SHIFT tapped: the next control runs its SHIFT function.
    pub shift_latch: bool,
    /// The knob or fader being dragged that took a latched SHIFT: shifted until let go.
    pub drag_shift: Option<ControlId>,
}

impl Holds {
    pub fn press(&mut self, id: ControlId, now: f64) {
        for (other, h) in self.down.iter_mut() {
            if *other != id {
                h.used = true;
            }
        }
        self.down.insert(
            id,
            Hold {
                at: now,
                used: false,
                done: false,
            },
        );
    }

    /// Lets go; what the hold was, if it was down.
    pub fn release(&mut self, id: ControlId) -> Option<Hold> {
        self.down.remove(id)
    }

    pub fn is_down(&self, id: &str) -> bool {
        self.down.contains_key(id)
    }

    pub fn mark_done(&mut self, id: &str) {
        if let Some(h) = self.down.get_mut(id) {
            h.done = true;
        }
    }

    /// A pad or another control was used: every held control counts as used.
    pub fn use_all(&mut self) {
        for h in self.down.values_mut() {
            h.used = true;
        }
    }

    pub fn shift(&self) -> bool {
        self.shift_latch || self.is_down("shift") || self.drag_shift.is_some()
    }

    /// A control took SHIFT's function: a latched SHIFT is spent.
    pub fn spend_shift(&mut self) {
        self.shift_latch = false;
        if let Some(h) = self.down.get_mut("shift") {
            h.used = true;
        }
    }

    /// Held long enough, or used, to count as a hold rather than a tap.
    pub fn was_hold(h: &Hold, now: f64) -> bool {
        h.used || now - h.at >= TAP
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tap_is_short_and_unused_and_a_press_meanwhile_uses_every_hold() {
        let mut h = Holds::default();
        h.press("mute", 1.0);
        let m = h.release("mute").unwrap();
        assert!(!Holds::was_hold(&m, 1.1));
        assert!(Holds::was_hold(&m, 1.5));
        h.press("mute", 2.0);
        h.press("erase", 2.0);
        h.use_all();
        assert!(h.release("mute").unwrap().used);
        assert!(h.release("erase").unwrap().used);
        assert!(h.release("erase").is_none());
        h.shift_latch = true;
        assert!(h.shift());
        h.spend_shift();
        assert!(!h.shift());
    }
}
