//! MIDI input without devices: a byte-stream parser and the note-to-pad map.

mod map;
#[cfg(test)]
mod tests;

pub use map::{
    Channel, DEFAULT_BASE_NOTE, Held, MidiMap, NoteMap, PadEvent, VelocityCurve, curve_velocity,
};

/// One parsed message. Channels are 0-15; data values are 0-127.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MidiEvent {
    NoteOn {
        channel: u8,
        note: u8,
        velocity: u8,
    },
    /// Also a Note On with velocity 0.
    NoteOff {
        channel: u8,
        note: u8,
        velocity: u8,
    },
    PolyAftertouch {
        channel: u8,
        note: u8,
        pressure: u8,
    },
    ControlChange {
        channel: u8,
        controller: u8,
        value: u8,
    },
    ProgramChange {
        channel: u8,
        program: u8,
    },
    ChannelAftertouch {
        channel: u8,
        pressure: u8,
    },
    /// 14 bits, centre 8192.
    PitchBend {
        channel: u8,
        value: u16,
    },
    Clock,
    Start,
    Continue,
    Stop,
    ActiveSensing,
    Reset,
}

impl MidiEvent {
    pub fn channel(&self) -> Option<u8> {
        match *self {
            MidiEvent::NoteOn { channel, .. }
            | MidiEvent::NoteOff { channel, .. }
            | MidiEvent::PolyAftertouch { channel, .. }
            | MidiEvent::ControlChange { channel, .. }
            | MidiEvent::ProgramChange { channel, .. }
            | MidiEvent::ChannelAftertouch { channel, .. }
            | MidiEvent::PitchBend { channel, .. } => Some(channel),
            _ => None,
        }
    }
}

/// Streaming parser: running status, real-time bytes inside messages, SysEx and
/// system common skipped. Any byte sequence is accepted; nothing panics.
#[derive(Debug, Clone, Default)]
pub struct Parser {
    status: Option<u8>,
    data: [u8; 2],
    len: u8,
    in_sysex: bool,
}

fn data_len(status: u8) -> u8 {
    match status & 0xF0 {
        0xC0 | 0xD0 => 1,
        _ => 2,
    }
}

impl Parser {
    pub fn new() -> Self {
        Self::default()
    }

    /// Forgets any partial message and running status (a new connection).
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    pub fn push(&mut self, byte: u8) -> Option<MidiEvent> {
        if byte >= 0xF8 {
            return match byte {
                0xF8 => Some(MidiEvent::Clock),
                0xFA => Some(MidiEvent::Start),
                0xFB => Some(MidiEvent::Continue),
                0xFC => Some(MidiEvent::Stop),
                0xFE => Some(MidiEvent::ActiveSensing),
                0xFF => {
                    self.reset();
                    Some(MidiEvent::Reset)
                }
                _ => None,
            };
        }
        if byte >= 0xF0 {
            self.status = None;
            self.len = 0;
            self.in_sysex = byte == 0xF0;
            return None;
        }
        if byte >= 0x80 {
            self.status = Some(byte);
            self.len = 0;
            self.in_sysex = false;
            return None;
        }
        if self.in_sysex {
            return None;
        }
        let status = self.status?;
        self.data[self.len as usize] = byte;
        self.len += 1;
        if self.len < data_len(status) {
            return None;
        }
        self.len = 0;
        let channel = status & 0x0F;
        let [a, b] = self.data;
        Some(match status & 0xF0 {
            0x80 => MidiEvent::NoteOff {
                channel,
                note: a,
                velocity: b,
            },
            0x90 if b == 0 => MidiEvent::NoteOff {
                channel,
                note: a,
                velocity: 0,
            },
            0x90 => MidiEvent::NoteOn {
                channel,
                note: a,
                velocity: b,
            },
            0xA0 => MidiEvent::PolyAftertouch {
                channel,
                note: a,
                pressure: b,
            },
            0xB0 => MidiEvent::ControlChange {
                channel,
                controller: a,
                value: b,
            },
            0xC0 => MidiEvent::ProgramChange {
                channel,
                program: a,
            },
            0xD0 => MidiEvent::ChannelAftertouch {
                channel,
                pressure: a,
            },
            _ => MidiEvent::PitchBend {
                channel,
                value: a as u16 | (b as u16) << 7,
            },
        })
    }

    /// Feeds a run of bytes, calling `f` for each complete message in order.
    pub fn feed(&mut self, bytes: &[u8], mut f: impl FnMut(MidiEvent)) {
        for &b in bytes {
            if let Some(e) = self.push(b) {
                f(e);
            }
        }
    }
}
