use super::MidiEvent;
use crate::kit::{BANKS, PAD_COUNT, PADS};

/// The usual pad-controller layout: pad 1 is note 36 (C1 in the C3 = 60 convention).
pub const DEFAULT_BASE_NOTE: u8 = 36;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Channel {
    #[default]
    Omni,
    /// 0-15 (MIDI channel 1-16).
    Only(u8),
}

impl Channel {
    pub fn accepts(self, channel: u8) -> bool {
        match self {
            Channel::Omni => true,
            Channel::Only(c) => c == channel,
        }
    }
}

/// Note number to pad within the bank (0-15).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoteMap {
    slots: [Option<u8>; 128],
}

impl Default for NoteMap {
    fn default() -> Self {
        Self::from_base(DEFAULT_BASE_NOTE)
    }
}

impl NoteMap {
    pub fn empty() -> Self {
        Self { slots: [None; 128] }
    }

    /// Sixteen consecutive notes from `base` on pads 1-16; notes past 127 are left out.
    pub fn from_base(base: u8) -> Self {
        let mut map = Self::empty();
        for slot in 0..PADS as u8 {
            if let Some(note) = base.checked_add(slot).filter(|&n| n < 128) {
                map.slots[note as usize] = Some(slot);
            }
        }
        map
    }

    pub fn get(&self, note: u8) -> Option<u8> {
        self.slots.get(note as usize).copied().flatten()
    }

    /// Maps `note` to `slot` (None unmaps it). Out-of-range values are ignored.
    pub fn set(&mut self, note: u8, slot: Option<u8>) {
        if slot.is_some_and(|s| s as usize >= PADS) {
            return;
        }
        if let Some(s) = self.slots.get_mut(note as usize) {
            *s = slot;
        }
    }

    /// Makes `note` the only note on `slot`.
    pub fn learn(&mut self, note: u8, slot: u8) {
        if note >= 128 || slot as usize >= PADS {
            return;
        }
        for s in self.slots.iter_mut().filter(|s| **s == Some(slot)) {
            *s = None;
        }
        self.slots[note as usize] = Some(slot);
    }

    /// The notes on `slot`, lowest first.
    pub fn notes_for(&self, slot: u8) -> impl Iterator<Item = u8> + '_ {
        (0..128u8).filter(move |&n| self.slots[n as usize] == Some(slot))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum VelocityCurve {
    #[default]
    Linear,
    /// Light playing comes out louder (square root).
    Soft,
    /// Needs a firmer hit (square).
    Hard,
}

impl VelocityCurve {
    pub fn name(self) -> &'static str {
        match self {
            VelocityCurve::Linear => "linear",
            VelocityCurve::Soft => "soft",
            VelocityCurve::Hard => "hard",
        }
    }

    pub fn from_name(s: &str) -> Option<Self> {
        match s {
            "linear" => Some(VelocityCurve::Linear),
            "soft" => Some(VelocityCurve::Soft),
            "hard" => Some(VelocityCurve::Hard),
            _ => None,
        }
    }
}

/// 0 stays 0; any other velocity stays within 1-127.
pub fn curve_velocity(curve: VelocityCurve, velocity: u8) -> u8 {
    let v = velocity.min(127);
    if v == 0 {
        return 0;
    }
    let x = v as f64 / 127.0;
    let y = match curve {
        VelocityCurve::Linear => return v,
        VelocityCurve::Soft => x.sqrt(),
        VelocityCurve::Hard => x * x,
    };
    ((y * 127.0).round() as u8).clamp(1, 127)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PadEvent {
    /// `pad` is 0-127 across the eight banks.
    Hit {
        pad: u8,
        velocity: u8,
    },
    Release {
        pad: u8,
    },
}

/// How notes reach pads: channel filter, note map, bank, velocity curve and Full Level.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MidiMap {
    pub channel: Channel,
    pub notes: NoteMap,
    /// 0-7 (bank A-H); the note map addresses pads within it.
    pub bank: u8,
    pub curve: VelocityCurve,
    /// Every hit at 127, as term-mpc's `fullLevel`.
    pub full_level: bool,
}

impl MidiMap {
    pub fn pad_for(&self, channel: u8, note: u8) -> Option<u8> {
        if !self.channel.accepts(channel) || self.bank as usize >= BANKS {
            return None;
        }
        let pad = self.bank as usize * PADS + self.notes.get(note)? as usize;
        (pad < PAD_COUNT).then_some(pad as u8)
    }

    pub fn velocity(&self, velocity: u8) -> u8 {
        if self.full_level && velocity > 0 {
            127
        } else {
            curve_velocity(self.curve, velocity)
        }
    }

    /// The pad event for a message, if any. A note off releases the pad its note on hit,
    /// even if the map changed in between.
    pub fn apply(&self, held: &mut Held, event: &MidiEvent) -> Option<PadEvent> {
        match *event {
            MidiEvent::NoteOn {
                channel,
                note,
                velocity,
            } => {
                let pad = self.pad_for(channel, note)?;
                held.press(channel, note, pad);
                Some(PadEvent::Hit {
                    pad,
                    velocity: self.velocity(velocity),
                })
            }
            MidiEvent::NoteOff { channel, note, .. } => held
                .lift(channel, note)
                .map(|pad| PadEvent::Release { pad }),
            _ => None,
        }
    }
}

/// Which pad each sounding (channel, note) hit. Fixed size; no allocation.
#[derive(Debug, Clone)]
pub struct Held {
    pads: [[u8; 128]; 16],
}

impl Default for Held {
    fn default() -> Self {
        Self {
            pads: [[0; 128]; 16],
        }
    }
}

impl Held {
    fn slot(&mut self, channel: u8, note: u8) -> Option<&mut u8> {
        self.pads.get_mut(channel as usize)?.get_mut(note as usize)
    }

    pub fn press(&mut self, channel: u8, note: u8, pad: u8) {
        if let Some(s) = self.slot(channel, note) {
            *s = pad.saturating_add(1);
        }
    }

    pub fn lift(&mut self, channel: u8, note: u8) -> Option<u8> {
        let s = self.slot(channel, note)?;
        let pad = s.checked_sub(1);
        *s = 0;
        pad
    }

    /// Lifts every held note, reporting each pad once.
    pub fn release_all(&mut self, mut f: impl FnMut(u8)) {
        let mut seen = [false; 256];
        for s in self.pads.iter_mut().flat_map(|c| c.iter_mut()) {
            if let Some(pad) = s.checked_sub(1)
                && !std::mem::replace(&mut seen[pad as usize], true)
            {
                f(pad);
            }
            *s = 0;
        }
    }

    pub fn any(&self) -> bool {
        self.pads.iter().flatten().any(|&s| s != 0)
    }

    /// The pad a sounding note hit.
    pub fn pad(&self, channel: u8, note: u8) -> Option<u8> {
        self.pads
            .get(channel as usize)?
            .get(note as usize)?
            .checked_sub(1)
    }

    /// The pads sounding notes on `channel` hit, lowest note first.
    pub fn on_channel(&self, channel: u8) -> impl Iterator<Item = u8> + '_ {
        self.pads
            .get(channel as usize)
            .into_iter()
            .flatten()
            .filter_map(|s| s.checked_sub(1))
    }
}
