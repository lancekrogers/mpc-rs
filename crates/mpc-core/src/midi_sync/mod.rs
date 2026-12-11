//! MIDI sync and the MIDI Configuration settings: following an external clock or time code,
//! sending clock and time code from the audio clock, and the rows the guide lists. No devices
//! or threads.

mod clock_in;
mod clock_out;
mod mtc;
mod settings;
#[cfg(test)]
mod tests;

pub use clock_in::{
    BPM_HYSTERESIS, BPM_STEP, ClockFollower, FIT_PULSES, GAP_US, MIN_PULSES, SyncAction,
};
pub use clock_out::{BlockTransport, ClockGen};
pub use mtc::{
    FPS, FULL_FRAME_LEN, MTC_GAP_US, MtcAction, MtcFollower, MtcGen, full_frame, quarter_frame,
    seconds_at, ticks_at,
};
pub use settings::{MidiPort, MidiSettings, PadMidiOut, ProgramChange, SyncMode};

/// MIDI clock pulses per quarter note.
pub const PULSES_PER_QUARTER: usize = 24;
/// Sequencer ticks per quarter note.
pub const TICKS_PER_QUARTER: f64 = crate::timing::PPQ as f64;
/// Ticks between clock pulses (40).
pub const PPQ_PER_PULSE: f64 = TICKS_PER_QUARTER / PULSES_PER_QUARTER as f64;
