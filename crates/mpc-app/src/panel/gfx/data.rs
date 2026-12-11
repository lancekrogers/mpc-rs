//! What each kind of screen shows: plain data, filled by a model, drawn by the painters.

use std::sync::Arc;

use mpc_core::wav::Sample;

use super::icons::Icon;
use super::theme::Ink;

/// One screen of the display.
#[derive(Debug, Clone, PartialEq)]
pub enum Screen {
    /// Waveform editor: Trim, Mix, Amp Env, Tune, Play, Filter, Filt Env and Chop pages.
    Sample(SampleScreen),
    /// Sample Record: input meters, threshold, recording time, the take as it grows.
    Record(RecordScreen),
    /// Sequence Mode: tempo, position, and the sequence's pad lanes.
    Sequence(SequenceScreen),
    StepEdit(StepEditScreen),
    /// Browsers, menus, the song list, the Knob FX list.
    List(ListScreen),
    NameEntry(NameScreen),
    /// Sixteen cells laid out as the pads: Pad FX, Flex Beat, Time Correct, mutes, 16 Levels.
    Grid(GridScreen),
    Compressor(CompressorScreen),
    /// A box over a dimmed screen: 16 Level type, the Knob FX effect, confirmations.
    Popup {
        under: Box<Screen>,
        popup: Popup,
    },
}

/// The green bar along the top and the battery.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Status {
    /// 0..1: how far the playhead is through the sequence.
    pub progress: Option<f32>,
    pub battery: Option<f32>,
    pub charging: bool,
}

/// One of the three B1-B3 tabs, with a dash per page it cycles through.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct TabCell {
    pub label: String,
    pub active: bool,
    pub pages: u8,
    pub page: u8,
}

/// A B1-B3 label that is not a page tab: Back, Cancel, Do It!, Preview.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Button {
    pub label: String,
    pub ink: Ink,
    pub icon: Icon,
    pub boxed: bool,
    /// Boxed and filled.
    pub on: bool,
}

impl Button {
    pub fn text(label: impl Into<String>, ink: Ink) -> Self {
        Self {
            label: label.into(),
            ink,
            ..Self::default()
        }
    }

    pub fn boxed(label: impl Into<String>, on: bool) -> Self {
        Self {
            label: label.into(),
            boxed: true,
            on,
            ..Self::default()
        }
    }
}

/// Where a knob's physical position is against its parameter until it takes over.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Takeover {
    #[default]
    Caught,
    /// Turn up to reach the value.
    Up,
    Down,
}

/// What one of K1-K3 edits.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Knob {
    pub label: String,
    /// Shown after the label when there is room.
    pub value: String,
    /// 0..1, the bar under the label.
    pub level: Option<f32>,
    /// The bar is a dot around a centre (pan, tune) instead of a fill.
    pub centred: bool,
    /// A row of `n` steps with step `i` lit, instead of a bar.
    pub steps: Option<(u8, u8)>,
    pub ink: Ink,
    pub takeover: Takeover,
    /// A padlock after the label, closed when true.
    pub lock: Option<bool>,
}

impl Knob {
    pub fn new(label: impl Into<String>, level: f32) -> Self {
        Self {
            label: label.into(),
            level: Some(level),
            ..Self::default()
        }
    }
}

/// The K1-K3 row along the bottom.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Params {
    pub knobs: [Option<Knob>; 3],
    /// The parameter the ENCODER edits, bracketed.
    pub selected: Option<usize>,
    /// SHIFT gives more parameters here.
    pub shift: bool,
    /// A coloured band behind the row (Knob FX engaged).
    pub band: Option<Ink>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PadIcons {
    pub note_on: bool,
    pub reverse: bool,
    pub looped: bool,
    pub levels: bool,
}

/// The edit point the view centres on; each of Start, End and Loop keeps its own zoom.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Focus {
    #[default]
    Start,
    End,
    Loop,
    SliceStart,
    SliceEnd,
}

impl Focus {
    /// Which of the three zoom levels this point uses.
    pub fn zoom_index(self) -> usize {
        match self {
            Focus::Start | Focus::SliceStart => 0,
            Focus::End | Focus::SliceEnd => 1,
            Focus::Loop => 2,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FilterKind {
    #[default]
    Off,
    Classic,
    Low,
    High,
    Band,
}

/// A curve drawn over the waveform.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum Overlay {
    #[default]
    None,
    /// 0..1 each; the decay runs to the end, or from the start when `from_start`.
    Envelope {
        attack: f32,
        decay: f32,
        from_start: bool,
    },
    Filter {
        cutoff: f32,
        reso: f32,
        kind: FilterKind,
    },
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct SampleScreen {
    pub status: Status,
    pub tabs: [TabCell; 3],
    /// "A01".
    pub pad: String,
    pub name: String,
    pub icons: PadIcons,
    /// The slice number at the right of the name row in Chop.
    pub slice_label: Option<String>,
    pub wave: Option<Arc<Sample>>,
    pub muted: bool,
    /// Fractions 0..1 of the sample.
    pub start: f64,
    pub end: f64,
    pub loop_at: Option<f64>,
    /// 0..100 for Start, End and Loop.
    pub zoom: [f32; 3],
    pub focus: Focus,
    /// Slice starts as fractions of the sample, ascending; the last slice ends at `end`.
    pub slices: Vec<f64>,
    pub slice: Option<usize>,
    pub playhead: Option<f64>,
    /// 0..1, the volume bar left of the waveform.
    pub level: f32,
    /// -1..1, the pan dot right of the waveform.
    pub pan: f32,
    pub overlay: Overlay,
    pub params: Params,
}

/// A meter channel: linear peak amplitudes 0..1.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Level {
    pub level: f32,
    /// Held peak.
    pub peak: f32,
    pub clip: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RecState {
    #[default]
    Waiting,
    /// Waiting for the input to cross the threshold.
    Armed,
    Recording,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct RecordScreen {
    pub status: Status,
    /// Off, Auto or On.
    pub monitor: String,
    pub speaker_off: bool,
    pub above_threshold: bool,
    pub state: RecState,
    pub seconds: f32,
    /// The take so far, drawn while recording.
    pub take: Option<Arc<Sample>>,
    pub left: Level,
    /// None for a mono source.
    pub right: Option<Level>,
    /// dBFS, -96..0.
    pub threshold_db: f32,
    /// The input in use and where to change it.
    pub input: String,
    /// Why nothing can record, in plain words; drawn in place of the prompt.
    pub notice: Option<String>,
    /// Said when takes are not kept (no project folder).
    pub footnote: Option<String>,
    pub params: Params,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Transport {
    #[default]
    Stopped,
    Playing,
    Armed,
    CountIn {
        beat: u8,
        of: u8,
    },
    Recording,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Note {
    pub tick: u32,
    pub velocity: u8,
}

/// One pad's notes in the sequence.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Lane {
    pub label: String,
    pub ink: Ink,
    pub notes: Vec<Note>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct SequenceScreen {
    pub status: Status,
    pub bpm: f64,
    /// SEQ or GBL.
    pub bpm_mode: String,
    pub rec_quant: bool,
    pub name: String,
    pub time_sig: String,
    /// Off, On or Rec.
    pub metronome: String,
    pub count_in: bool,
    pub transport: Transport,
    /// Bar, beat, tick from 1, 1, 0.
    pub position: (u32, u32, u32),
    pub ticks_per_bar: u32,
    pub beats_per_bar: u32,
    pub bars: u32,
    pub playhead_tick: Option<u32>,
    pub lanes: Vec<Lane>,
    pub queued: Option<String>,
    pub params: Params,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct StepEvent {
    pub pad: String,
    /// "001:02:952".
    pub time: String,
    pub velocity: u8,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct StepEditScreen {
    pub status: Status,
    pub bpm: f64,
    pub name: String,
    pub position: (u32, u32, u32),
    pub events: Vec<StepEvent>,
    pub selected: Option<usize>,
    /// First event shown.
    pub top: usize,
    pub params: Params,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Row {
    pub icon: Icon,
    pub label: String,
    pub middle: String,
    pub value: String,
    pub ink: Ink,
    /// A small boxed tag after the label: "x2" for a song entry played twice.
    pub badge: Option<String>,
}

impl Row {
    pub fn new(icon: Icon, label: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            icon,
            label: label.into(),
            value: value.into(),
            ..Self::default()
        }
    }
}

/// The path under a browser: "Samples/" dim, "Snares" bright.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Footer {
    pub dim: String,
    pub bright: String,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct ListScreen {
    pub status: Status,
    pub buttons: [Option<Button>; 3],
    pub rows: Vec<Row>,
    pub selected: Option<usize>,
    /// First row shown; see [`super::lists::scroll_top`].
    pub top: usize,
    pub footer: Option<Footer>,
    pub params: Option<Params>,
    /// Colour of the selected row's text; by default plain rows turn blue.
    pub select_ink: Option<Ink>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct NameScreen {
    pub status: Status,
    pub buttons: [Option<Button>; 3],
    pub prompt: String,
    pub name: String,
    /// Character the ENCODER edits; may be one past the end.
    pub cursor: usize,
    /// "Internal", "Save to External".
    pub target: String,
    pub shift: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CellState {
    #[default]
    Off,
    On,
    /// Outlined: the pad the knobs edit.
    Selected,
    Muted,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Cell {
    pub label: String,
    /// A small curve (0..1 heights) drawn instead of the label: Flex Beat.
    pub glyph: Option<Vec<f32>>,
    pub state: CellState,
    pub ink: Ink,
    /// 0..1, a bar along the cell's foot (16 Levels).
    pub level: Option<f32>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct GridScreen {
    pub status: Status,
    pub buttons: [Option<Button>; 3],
    /// Pad 1 first; drawn as the pads lie, pad 13 top left.
    pub cells: Vec<Cell>,
    /// A big readout bottom left in place of K1 (Time Correct's Q).
    pub big: Option<String>,
    pub params: Option<Params>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct CompressorScreen {
    pub status: Status,
    pub color: bool,
    pub bypass: bool,
    pub input: [Level; 2],
    /// Gain reduction now, dB (positive).
    pub reduction_db: f32,
    /// 0..1, how hard the curve bends.
    pub amount: f32,
    pub params: Params,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Popup {
    pub title: String,
    pub value: String,
    pub icon: Icon,
    pub ink: Ink,
}
