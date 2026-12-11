//! The device's sampling and import limits from its specifications.

/// Longest sample: a take, a Recall or an imported file.
pub const MAX_SAMPLE_SECONDS: f64 = 20.0 * 60.0;
/// What Recall keeps of the input. The guide says 25 s in its operation chapters and 30 s in
/// its specifications; 25 s is used.
pub const RECALL_SECONDS: f64 = 25.0;
/// Import sample rates the guide lists.
pub const IMPORT_RATES: [u32; 3] = [44_100, 48_000, 96_000];
/// Import bit depths the guide lists (integer PCM).
pub const IMPORT_BITS: [u16; 2] = [16, 24];
