//! Sampler core: samples, kits, pad parameters, the voice mixer and term-mpc's project file. No UI, audio device or threads.

pub mod dsp;
pub mod export;
pub mod kit;
pub mod mixer;
pub mod pad;
pub mod params;
pub mod player;
pub mod project;
pub mod seq;
pub mod seqedit;
pub mod song;
pub mod stretch;
pub mod timing;
mod voice;
pub mod wav;

pub use kit::{BANKS, Kit, KitError, PAD_COUNT, PADS};
pub use mixer::{BLOCK, Event, MAX_VOICES, Mixer, WarpSet, render_offline};
pub use pad::{DecayFrom, FilterType, PadParams, Warp, WarpMode};
pub use player::Player;
pub use wav::{Sample, WavError, read_wav};
