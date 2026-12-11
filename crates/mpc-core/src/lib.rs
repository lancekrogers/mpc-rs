//! Sampler core: samples, kits and the voice mixer. No UI, audio device or threads.

pub mod kit;
pub mod mixer;
pub mod wav;

pub use kit::{Kit, KitError, PADS, PadParams};
pub use mixer::{Hit, MAX_VOICES, Mixer, render_offline};
pub use wav::{Sample, WavError, read_wav};
