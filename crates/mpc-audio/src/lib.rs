//! Real-time audio around the core player: a lock-free command path, cpal output and a null backend.

mod engine;
mod null;
mod output;

pub use engine::{
    COMMAND_CAPACITY, Command, Controller, EVENT_CAPACITY, Engine, MAX_BLOCK, Status, Transport,
    Trash, engine_pair,
};
pub use null::NullBackend;
pub use output::{AudioError, Output, OutputInfo, OutputOptions, start_output, write_converted};
