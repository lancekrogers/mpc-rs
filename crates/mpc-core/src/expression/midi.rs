//! MIDI aftertouch into pad pressure: poly aftertouch presses the pad its note hit, channel
//! aftertouch every pad held on that channel. No allocation, so a driver callback can call it.

use crate::midi::{Held, MidiEvent, MidiMap};

/// Calls `f(pad, pressure 0..1)` for each held pad the message presses.
pub fn aftertouch(map: &MidiMap, held: &Held, e: &MidiEvent, mut f: impl FnMut(u8, f64)) {
    match *e {
        MidiEvent::PolyAftertouch {
            channel,
            note,
            pressure,
        } if map.channel.accepts(channel) => {
            if let Some(pad) = held.pad(channel, note) {
                f(pad, f64::from(pressure.min(127)) / 127.0);
            }
        }
        MidiEvent::ChannelAftertouch { channel, pressure } if map.channel.accepts(channel) => {
            let mut seen = [false; 256];
            for pad in held.on_channel(channel) {
                if !std::mem::replace(&mut seen[pad as usize], true) {
                    f(pad, f64::from(pressure.min(127)) / 127.0);
                }
            }
        }
        _ => {}
    }
}
