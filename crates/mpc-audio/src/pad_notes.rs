//! Pad MIDI Out for the notes the sequencer plays: the engine stamps them with their frame
//! and puts them in the clock ring, so they leave the MIDI output in time with the audio.
//! The settings are atomics the app sets; the audio thread only reads them.

use std::sync::atomic::{AtomicU8, AtomicU32, Ordering};

use mpc_core::PAD_COUNT;
use mpc_core::midi_sync::PadMidiOut;
use mpc_core::player::SeqNote;

use crate::midi_out::PadNotes;
use crate::sync::{ClockMsg, ClockOut, ClockShared};

const NONE: u8 = 0xFF;
pub(crate) const NO_NOTE: u8 = NONE;
const ON: u32 = 1 << 31;

/// The Pad MIDI Out setting and each pad's note, shared with the audio thread.
#[derive(Debug)]
pub struct PadOut {
    /// Bit 31 on; bits 0-3 channel; bits 4-5 mode.
    setting: AtomicU32,
    notes: [AtomicU8; PAD_COUNT],
}

impl Default for PadOut {
    fn default() -> Self {
        Self {
            setting: AtomicU32::new(0),
            notes: std::array::from_fn(|_| AtomicU8::new(NONE)),
        }
    }
}

fn mode_bits(m: PadMidiOut) -> u32 {
    match m {
        PadMidiOut::Never => 0,
        PadMidiOut::Always => 1,
        PadMidiOut::Empty => 2,
    }
}

impl PadOut {
    fn get(&self) -> Option<PadNotes> {
        let s = self.setting.load(Ordering::Relaxed);
        (s & ON != 0).then_some(PadNotes {
            channel: (s & 0x0F) as u8,
            mode: match (s >> 4) & 3 {
                1 => PadMidiOut::Always,
                2 => PadMidiOut::Empty,
                _ => PadMidiOut::Never,
            },
        })
    }

    fn note(&self, pad: u8) -> Option<u8> {
        let n = self.notes.get(pad as usize)?.load(Ordering::Relaxed);
        (n != NONE).then_some(n & 0x7F)
    }
}

impl ClockShared {
    /// Sequenced notes go out with `notes`, or not at all with None.
    pub fn set_pad_notes(&self, notes: Option<PadNotes>) {
        let s = notes.map_or(0, |n| {
            ON | (n.channel as u32 & 0x0F) | mode_bits(n.mode) << 4
        });
        self.pads.setting.store(s, Ordering::Relaxed);
    }

    /// The note `pad` sends (None: it sends nothing).
    pub fn set_pad_note(&self, pad: usize, note: Option<u8>) {
        if let Some(a) = self.pads.notes.get(pad) {
            a.store(note.map_or(NONE, |n| n & 0x7F), Ordering::Relaxed);
        }
    }
}

/// A one-shot event with no length still gets a Note Off, this long after it.
const DEFAULT_GATE_SECONDS: f64 = 0.1;

impl ClockOut {
    /// The notes the sequencer played in the block `block` was last given. Audio thread: no
    /// allocation, no locking.
    pub fn pad_notes(&mut self, notes: &[SeqNote]) {
        let Some(out) = self.shared().pads.get() else {
            return;
        };
        let gate = (self.rate() as f64 * DEFAULT_GATE_SECONDS) as u32;
        for n in notes {
            if !out.sends(n.has_sample) {
                continue;
            }
            let Some(note) = self.shared().pads.note(n.pad) else {
                continue;
            };
            let ch = out.channel & 0x0F;
            let pad = (n.pad as usize).min(self.held.len() - 1);
            let (bytes, off_after) = if n.vel > 0 {
                let off = match (n.held, n.len) {
                    (true, _) => 0,
                    (false, len) if len >= 1.0 => len as u32,
                    _ => gate,
                };
                if off == 0 {
                    self.held[pad] = note;
                    self.held_channel = ch;
                }
                ([0x90 | ch, note, n.vel.min(127)], off)
            } else {
                self.held[pad] = NONE;
                ([0x80 | ch, note, 0], 0)
            };
            self.push(ClockMsg::new(self.base + n.at as u64, &bytes, off_after));
        }
    }

    /// Play stopped: Note Off for every sequenced Note On pad still sounding on the output.
    pub(crate) fn release_held(&mut self) {
        let (base, ch) = (self.base, self.held_channel);
        for i in 0..self.held.len() {
            let note = std::mem::replace(&mut self.held[i], NONE);
            if note != NONE {
                self.push(ClockMsg::new(base, &[0x80 | ch, note, 0], 0));
            }
        }
    }
}
