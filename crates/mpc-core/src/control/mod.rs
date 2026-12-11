//! Hardware-style controls: takeover for the absolute knobs and the fader, and MIDI CC to them.

pub mod cc;
pub mod takeover;

pub use cc::{CcMap, DEFAULT_FADER_CC, DEFAULT_KNOB_CCS};
pub use takeover::{
    Arrow, Control, NEAR, Takeover, TakeoverMode, TakeoverModes, Takeovers, fader_led,
};
