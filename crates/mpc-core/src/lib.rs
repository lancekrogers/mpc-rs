//! Sampler core: samples, kits, pad parameters, the voice mixer and term-mpc's project file. No UI, audio device or threads.

pub mod chop;
pub mod control;
pub mod dsp;
pub mod export;
pub mod expression;
pub mod fx;
pub mod kit;
pub mod levels;
pub mod midi;
pub mod mixer;
pub mod pad;
pub mod params;
pub mod player;
pub mod project;
pub mod record;
pub mod resample;
pub mod sample_edit;
pub mod sample_file;
pub mod seq;
pub mod seqedit;
pub mod seqtools;
pub mod song;
pub mod stretch;
pub mod take;
pub mod timing;
mod voice;
pub mod wav;

pub use kit::{BANKS, Kit, KitError, PAD_COUNT, PADS};
pub use mixer::{BLOCK, Event, KitChange, MAX_VOICES, Mixer, WarpSet, render_offline};
pub use pad::{DecayFrom, FilterType, PadParams, Warp, WarpMode};
pub use player::Player;
pub use wav::{Sample, WavError, read_wav};
