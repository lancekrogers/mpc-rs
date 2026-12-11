//! Real-time audio around the core player: a lock-free command path, cpal output and input, and a null backend.

mod capture;
mod engine;
pub mod fake;
mod input;
pub mod midi;
mod null;
mod output;
mod sender;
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
pub use null::NullBackend;
pub use output::{
    AudioError, Output, OutputInfo, OutputOptions, start_output, start_output_tapped,
    write_converted,
};
pub use sender::Sender;
pub use take_writer::{STREAM_RING_SECONDS, WrittenTake};
pub use tap::{CaptureTap, OutputTap, TapShared};
