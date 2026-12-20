//! What a tablet's system does for the app that a computer's file manager does there: files
//! chosen by the person come in, and a finished file goes out.

use std::path::{Path, PathBuf};

/// True where the app is started from a command line, so a message may name a flag, and the
/// keys beside the controls are worth showing.
pub const DESKTOP: bool = cfg!(not(any(target_os = "ios", target_os = "android")));

pub trait Host {
    /// Shows the system's file picker for audio files.
    fn pick_audio(&self) -> Result<(), String>;
    /// Copies of the files chosen since the last call, for the app to move or delete.
    fn picked(&self) -> Vec<PathBuf>;
    /// Shows the system's share sheet for `file`.
    fn share(&self, file: &Path) -> Result<(), String>;
}
