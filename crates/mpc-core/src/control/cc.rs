//! MIDI Control Change to K1-K3 and the fader. The guide assigns no CC numbers; the defaults
//! here are this project's own: CC 70-72 (sound controllers 1-3) for K1-K3 and CC 7 (channel
//! volume) for the fader, whose default target is pad volume.

use super::takeover::{Control, Takeovers};
use crate::midi::{Channel, MidiEvent};

pub const DEFAULT_KNOB_CCS: [u8; 3] = [70, 71, 72];
pub const DEFAULT_FADER_CC: u8 = 7;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CcMap {
    pub channel: Channel,
    slots: [Option<Control>; 128],
}

impl Default for CcMap {
    fn default() -> Self {
        let mut m = CcMap::empty();
        for (cc, c) in DEFAULT_KNOB_CCS
            .into_iter()
            .zip([Control::K1, Control::K2, Control::K3])
        {
            m.set(cc, Some(c));
        }
        m.set(DEFAULT_FADER_CC, Some(Control::Fader));
        m
    }
}

impl CcMap {
    pub fn empty() -> CcMap {
        CcMap {
            channel: Channel::Omni,
            slots: [None; 128],
        }
    }

    pub fn get(&self, cc: u8) -> Option<Control> {
        self.slots.get(cc as usize).copied().flatten()
    }

    /// Maps `cc` to `control` (None unmaps it); numbers past 127 are ignored.
    pub fn set(&mut self, cc: u8, control: Option<Control>) {
        if let Some(s) = self.slots.get_mut(cc as usize) {
            *s = control;
        }
    }

    /// Makes `cc` the only number on `control`.
    pub fn learn(&mut self, cc: u8, control: Control) {
        if cc >= 128 {
            return;
        }
        for s in self.slots.iter_mut().filter(|s| **s == Some(control)) {
            *s = None;
        }
        self.slots[cc as usize] = Some(control);
    }

    pub fn ccs_for(&self, control: Control) -> impl Iterator<Item = u8> + '_ {
        (0..128u8).filter(move |&cc| self.slots[cc as usize] == Some(control))
    }

    /// The control a message moves and where to (0..1), if it is a mapped CC on our channel.
    pub fn control(&self, e: &MidiEvent) -> Option<(Control, f64)> {
        match *e {
            MidiEvent::ControlChange {
                channel,
                controller,
                value,
            } if self.channel.accepts(channel) => self
                .get(controller)
                .map(|c| (c, f64::from(value.min(127)) / 127.0)),
            _ => None,
        }
    }

    /// Feeds a message through the controller's takeover. `param` gives the value the
    /// control's parameter has now; `apply` sets it and returns it as stored. The control
    /// moved, if the message was one of ours, and whether the parameter changed.
    pub fn receive(
        &self,
        e: &MidiEvent,
        takeovers: &mut Takeovers,
        knob_fx_on: bool,
        param: impl FnOnce(Control) -> f64,
        apply: impl FnOnce(Control, f64) -> f64,
    ) -> Option<(Control, bool)> {
        let (c, to) = self.control(e)?;
        let applied = takeovers.move_to(c, to, param(c), knob_fx_on, |v| apply(c, v));
        Some((c, applied))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::control::takeover::TakeoverModes;

    fn cc(channel: u8, controller: u8, value: u8) -> MidiEvent {
        MidiEvent::ControlChange {
            channel,
            controller,
            value,
        }
    }

    #[test]
    fn the_default_map_puts_knobs_on_70_to_72_and_the_fader_on_7() {
        let m = CcMap::default();
        assert_eq!(m.get(70), Some(Control::K1));
        assert_eq!(m.get(72), Some(Control::K3));
        assert_eq!(m.get(7), Some(Control::Fader));
        assert_eq!(m.get(1), None);
        assert_eq!(m.control(&cc(3, 71, 127)), Some((Control::K2, 1.0)));
        assert_eq!(m.control(&cc(0, 1, 64)), None);
        let note = MidiEvent::NoteOn {
            channel: 0,
            note: 70,
            velocity: 9,
        };
        assert_eq!(m.control(&note), None);
    }

    #[test]
    fn learn_moves_a_control_to_one_number_and_the_channel_filters() {
        let mut m = CcMap::default();
        m.learn(21, Control::K1);
        assert_eq!(m.get(70), None);
        assert_eq!(m.ccs_for(Control::K1).collect::<Vec<_>>(), vec![21]);
        m.set(22, Some(Control::K1));
        assert_eq!(m.ccs_for(Control::K1).collect::<Vec<_>>(), vec![21, 22]);
        m.set(200, Some(Control::K2));
        m.learn(200, Control::K2);
        assert_eq!(m.ccs_for(Control::K2).collect::<Vec<_>>(), vec![71]);
        m.channel = Channel::Only(9);
        assert_eq!(m.control(&cc(0, 21, 10)), None);
        assert!(m.control(&cc(9, 21, 10)).is_some());
    }

    #[test]
    fn a_cc_knob_learns_its_position_then_takes_over() {
        let m = CcMap::default();
        let mut t = Takeovers::hardware(TakeoverModes::default());
        let mut fader = 0.5;
        let mut send = |value: u8, fader: &mut f64| {
            let now = *fader;
            m.receive(
                &cc(0, 7, value),
                &mut t,
                false,
                |_| now,
                |c, v| {
                    assert_eq!(c, Control::Fader);
                    *fader = v;
                    v
                },
            )
        };
        assert_eq!(send(0, &mut fader), Some((Control::Fader, false)));
        assert_eq!(send(40, &mut fader), Some((Control::Fader, false)));
        assert_eq!(fader, 0.5);
        assert_eq!(send(70, &mut fader), Some((Control::Fader, true)));
        assert!((fader - 70.0 / 127.0).abs() < 1e-12);
        assert_eq!(send(10, &mut fader), Some((Control::Fader, true)));
        assert!((fader - 10.0 / 127.0).abs() < 1e-12);
        assert_eq!(
            m.receive(&cc(0, 5, 1), &mut t, false, |_| 0.0, |_, v| v),
            None
        );
    }
}
