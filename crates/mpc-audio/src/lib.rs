//! Real-time audio around the core mixer: a lock-free command path, cpal output and input, and a null backend.

mod capture;
mod engine;
pub mod fake;
mod input;
mod null;
mod output;
mod tap;

pub use capture::{Capture, CaptureStatus, PUMP_PERIOD, PumpThread, Source, spawn_pump};
pub use engine::{COMMAND_CAPACITY, Command, Controller, Engine, MAX_BLOCK, Status, engine_pair};
pub use input::{
    CaptureError, CpalInputs, InputFeed, InputHost, InputShared, InputSpec, OpenedInput, resolve,
};
pub use null::NullBackend;
pub use output::start_output_tapped;
pub use output::{AudioError, Output, OutputInfo, OutputOptions, start_output, write_converted};
pub use tap::{CaptureTap, OutputTap, TapShared};
