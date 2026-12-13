//! Real-time audio around the core player: a lock-free command path, cpal output and input, and a null backend.

pub mod bench;
mod capture;
mod engine;
pub mod fake;
mod input;
mod input_list;
pub mod midi;
mod midi_out;
mod midi_tee;
mod null;
mod output;
mod pad_notes;
mod preview;
mod sender;
mod sync;
mod take_writer;
mod tap;

pub use capture::{Capture, CaptureStatus, PUMP_PERIOD, PumpThread, Source, spawn_pump};
pub use engine::{
    COMMAND_CAPACITY, Command, Controller, EVENT_CAPACITY, Engine, MAX_BLOCK, Status, Transport,
    Trash, engine_pair,
};
pub use input::{
    CaptureError, CpalInputs, InputFeed, InputHost, InputShared, InputSpec, OpenedInput, resolve,
};
pub use input_list::{InputDevice, SYSTEM_DEFAULT, alsa_inputs, disambiguate, jack_running};
pub use midi_out::{MidiOut, MidiSink, OutStats, PadNotes};
#[cfg(unix)]
pub use midi_tee::VirtualSource;
pub use midi_tee::{
    MidiIn, MidirSink, PHASE_TOLERANCE_TICKS, SharedSender, SyncReport, TeeSource, TransportSink,
    encode, list_output_ports,
};
pub use null::NullBackend;
pub use output::{
    AudioError, Output, OutputInfo, OutputOptions, start_output, start_output_prepared,
    start_output_tapped, write_converted,
};
pub use preview::Clip as PreviewClip;
pub use sender::Sender;
pub use sync::{CLOCK_RING, ClockFeed, ClockMsg, ClockOut, ClockShared, clock_pair};
pub use take_writer::{STREAM_RING_SECONDS, WrittenTake};
pub use tap::{CaptureTap, OutputTap, TapShared};
