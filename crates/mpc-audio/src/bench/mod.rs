//! Latency and load benches. `engine` runs anywhere with no device; `device` and
//! `loopback` open real devices and are for a person at the machine.

pub mod clicks;
pub mod device;
pub mod engine;
pub mod load;
pub mod loopback;
pub mod stats;
mod streams;

pub use streams::{Clock, OutputDevice, StreamErrors, list_outputs};
