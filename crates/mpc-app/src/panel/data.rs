//! What the current screen shows, as plain data for a graphical display: the text grid in
//! [`super::model::Display`] says the same in characters.

/// The parts a screen has; a screen fills those it shows.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ScreenData {
    /// The screen's id ("sample", "chop", "seq", ...).
    pub screen: &'static str,
    /// The page within the screen ("TRIM", "MIX", ...), empty when it has one page.
    pub page: String,
    pub wave: Option<Wave>,
    pub list: Option<List>,
    /// K1-K3 then SHIFT+K1-K3, the parameters the page edits.
    pub values: Vec<Value>,
    /// A step grid (Sequence Mode, Step Edit).
    pub grid: Option<Grid>,
}

/// A sample's waveform with its points, all as fractions 0..1 of the whole sample.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Wave {
    /// Min and max per column (-1..1) over `view`.
    pub min: Vec<f32>,
    pub max: Vec<f32>,
    /// The part of the sample the columns cover.
    pub view: (f64, f64),
    pub start: f64,
    pub end: f64,
    pub loop_point: Option<f64>,
    /// Slice starts (Chop), the first at `start`.
    pub slices: Vec<f64>,
    pub selected_slice: Option<usize>,
    pub reverse: bool,
    /// The marker the zoom follows: 0 start, 1 end, 2 loop.
    pub focus: usize,
    pub frames: usize,
    pub rate: u32,
}

/// A vertical list with one row highlighted.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct List {
    pub title: String,
    pub rows: Vec<String>,
    pub selected: Option<usize>,
    /// Rows drawn as picked (song entries playing, files in use).
    pub marked: Vec<usize>,
}

/// One parameter: its name, value as text and position 0..1.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Value {
    pub label: String,
    pub display: String,
    pub meter: f32,
    /// The encoder and -/+ edit this one.
    pub selected: bool,
    pub shift: bool,
}

/// Rows of steps: one row per pad, `cells` true where an event starts.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Grid {
    pub rows: Vec<(String, Vec<bool>)>,
    /// The step the playhead is on, while playing.
    pub playhead: Option<usize>,
    pub cursor: Option<usize>,
}
