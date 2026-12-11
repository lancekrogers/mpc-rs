//! Sampler core: samples, kits, pad parameters and the voice mixer. No UI, audio device or threads.

pub mod dsp;
pub mod kit;
pub mod mixer;
pub mod pad;
pub mod params;
pub mod stretch;
mod voice;
pub mod wav;

pub use kit::{Kit, KitError, PADS};
pub use mixer::{BLOCK, Event, MAX_VOICES, Mixer, render_offline};
pub use pad::{DecayFrom, FilterType, PadParams, Warp, WarpMode};
pub use wav::{Sample, WavError, read_wav};
