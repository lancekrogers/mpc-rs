//! The only interface between the panel and whatever plays the sounds: the panel draws a
//! [`PanelView`] and sends [`PanelAction`]s. Controls are named by their table id.

use std::collections::BTreeMap;

use egui::Key;

pub type ControlId = &'static str;

/// What a model gives the panel to draw, and how it is told what the hands did.
pub trait PanelModel {
    /// The clock in seconds, before this frame's actions.
    fn begin(&mut self, _now: f64) {}
    fn view(&self) -> PanelView;
    fn act(&mut self, action: PanelAction);
    /// Called once a frame with the clock in seconds; true asks for another frame soon.
    fn tick(&mut self, _now: f64) -> bool {
        false
    }
    /// A value kept in the app settings (saved with the project, where there is one).
    fn setting(&self, _key: &str) -> Option<serde_json::Value> {
        None
    }
    /// Keeps a value in the app settings; None removes it.
    fn set_setting(&mut self, _key: &str, _value: Option<serde_json::Value>) {}
    /// The screen takes touch: a touchscreen was found or a window touch arrived.
    fn touch_seen(&mut self) {}
    /// How a touch or click on a pad sets its velocity.
    fn touch_velocity(&self) -> mpc_core::expression::TouchVelocity {
        Default::default()
    }
    /// Once a frame: whether the newest touch asked for Pressure and played by position.
    fn touch_fell_back(&mut self, _fell_back: bool) {}
}

/// Which finger, the mouse, or which key holds a pad or control down.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Contact {
    Touch(u64),
    /// A finger on the touchscreen read directly, by its kernel tracking id.
    Direct(u64),
    Mouse,
    Key(Key),
}

#[derive(Debug, Clone, PartialEq)]
pub enum PanelAction {
    /// A pad of the current bank (0 = pad 1). `shift`: SHIFT is on or the key was shifted.
    PadDown {
        pad: usize,
        velocity: u8,
        contact: Contact,
        shift: bool,
    },
    PadUp {
        pad: usize,
        contact: Contact,
    },
    /// How hard a held pad is pressed now, 0..1; first sent just before its PadDown.
    Pressure {
        pad: usize,
        pressure: f32,
    },
    /// A button, the encoder's push, or a keyboard-only control.
    Press {
        control: ControlId,
        contact: Contact,
        shift: bool,
    },
    Release {
        control: ControlId,
        contact: Contact,
    },
    /// Knobs, the encoder, MAIN VOLUME, the fader by key and the arrows: whole steps, up positive.
    Turn {
        control: ControlId,
        steps: i32,
        shift: bool,
    },
    /// The fader dragged to a position, 0 bottom to 1 top.
    Set {
        control: ControlId,
        value: f32,
    },
    /// A control drawn dead was pressed or turned; the model says why.
    Dead {
        control: ControlId,
        shift: bool,
    },
    /// "What is this?" was armed and this control was touched: explain it, do nothing else.
    Explain(ControlId),
    /// The list on the display, moved or used from the display itself or the arrow keys.
    Row(RowAction),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowAction {
    /// The highlight moved by whole rows, positive down the list.
    Move(i32),
    /// Row `i` of the list touched: highlighted, or used when it already is.
    Tap(usize),
    /// The highlighted row's value stepped (+1 up), on a list of settings.
    Change(i32),
    /// The highlighted row opened or chosen, on a list to pick from.
    Open,
    /// Back out of a list to pick from: up a folder, or closed.
    Back,
    /// Row `i` highlighted, never used: a tap on a big list's row.
    Select(usize),
    /// Row `i` highlighted and used at once: a MENU entry, or a big list row's button.
    Go(usize),
    /// The big list moved off the pads (true) or back over them (false).
    Pads(bool),
}

/// A sheet of large touch targets over part of the panel: MENU, or the display's list shown
/// big. The display underneath keeps showing the device's own page.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Sheet {
    pub kind: SheetKind,
    pub title: String,
    pub items: Vec<SheetItem>,
    /// The highlighted row, counting rows only.
    pub selected: Option<usize>,
    pub act: SheetAct,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SheetKind {
    /// Over everything but the transport column: a tap on an entry goes there.
    #[default]
    Menu,
    /// Over the pads, with PADS to move it off them.
    List,
}

#[derive(Debug, Clone, PartialEq)]
pub enum SheetItem {
    Heading(String),
    Row {
        label: String,
        /// Drawn at the right: a value, or the device's buttons for a MENU entry.
        detail: String,
        /// Cannot be changed here.
        dim: bool,
        /// What is in use now (the pad's sample, the chosen effect).
        mark: bool,
    },
}

/// What the highlighted row of a sheet offers.
#[derive(Debug, Clone, PartialEq, Default)]
pub enum SheetAct {
    /// A tap on any row uses it.
    #[default]
    Go,
    /// A button on the row, with this word, uses it.
    Use(String),
    /// − and + on the row step its value.
    Change,
    /// Nothing; the page asks for B1 or B3.
    Wait,
}

/// What the display's list is: settings whose values change, or things to pick.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowKind {
    Values,
    Pick,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Light {
    /// In effect.
    Lit,
    /// Does something here.
    #[default]
    On,
    /// Does nothing on this screen: drawn dim, a press only says so.
    Dead,
    /// Waiting for the next step (armed, queued, a combined mode): lit and unlit in turn.
    Blink,
}

/// Named colours; the panel's palette turns them into pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tone {
    #[default]
    Text,
    Dim,
    Faint,
    Black,
    White,
    Red,
    Green,
    Yellow,
    Orange,
    Blue,
    Cyan,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Span {
    pub text: String,
    pub fg: Tone,
    pub bg: Option<Tone>,
    pub bold: bool,
}

impl Span {
    pub fn new(text: impl Into<String>, fg: Tone) -> Self {
        Self {
            text: text.into(),
            fg,
            ..Self::default()
        }
    }

    pub fn on(mut self, bg: Tone) -> Self {
        self.bg = Some(bg);
        self
    }

    pub fn bold(mut self) -> Self {
        self.bold = true;
        self
    }
}

/// One row of the display's character grid.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Line(pub Vec<Span>);

impl Line {
    pub fn plain(text: impl Into<String>) -> Self {
        Self(vec![Span::new(text, Tone::Text)])
    }

    #[cfg(test)]
    pub fn chars(&self) -> usize {
        self.0.iter().map(|s| s.text.chars().count()).sum()
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Tab {
    pub label: String,
    pub active: bool,
}

/// The display: B1-B3 tabs over a monospace grid of `cols` x `rows` characters.
#[derive(Debug, Clone, PartialEq)]
pub struct Display {
    pub tabs: [Tab; 3],
    pub cols: usize,
    pub rows: usize,
    pub lines: Vec<Line>,
}

impl Default for Display {
    fn default() -> Self {
        Self {
            tabs: Default::default(),
            cols: 48,
            rows: 12,
            lines: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct PadLook {
    pub name: String,
    /// The pad's colour: its outline when lit, its fill on a hit.
    pub color: Tone,
    /// Holds something (a sample, a sequence with notes).
    pub lit: bool,
    /// 0..1, the hit flash.
    pub flash: f32,
    pub selected: bool,
    pub muted: bool,
    /// Short flags drawn in a corner (M, L, R, H).
    pub tags: String,
    /// 0..1, a bar up the pad's side (a Pad FX amount).
    pub level: Option<f32>,
}

/// A knob, the fader, MAIN VOLUME or the encoder.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct DialLook {
    pub label: String,
    pub display: String,
    /// 0..1 (unused for the encoder).
    pub value: f32,
    pub active: bool,
    /// The fader LED's brightness 0..1, when it does not follow `value`.
    pub led: Option<f32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TransportState {
    #[default]
    Stopped,
    Playing,
    /// SEQ REC pressed, waiting for PLAY.
    Armed,
    /// Counting in before recording: beat `beat` of `of`.
    CountIn {
        beat: u8,
        of: u8,
    },
    Recording,
    /// Sample Record waits for sound above the threshold.
    SampleArmed,
    /// Sample Record is taking audio: seconds so far.
    Sampling {
        seconds: u32,
    },
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Transport {
    pub state: TransportState,
    /// Bar, beat, tick: "001.01.000".
    pub position: String,
    pub sequence: String,
    pub bpm: String,
}

/// Peaks 0..1; `input` replaces L/R while sampling.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Meters {
    pub left: f32,
    pub right: f32,
    pub input: Option<f32>,
    /// The highest recent peaks, held for a moment.
    pub hold_left: f32,
    pub hold_right: f32,
    /// Something reached full scale recently.
    pub clip: bool,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct PanelView {
    pub display: Display,
    pub pads: [PadLook; 16],
    /// Lights by control id; a control not listed is [`Light::On`].
    pub lights: BTreeMap<ControlId, Light>,
    /// k1-k3, fader, mainvolume, encoder.
    pub dials: BTreeMap<ControlId, DialLook>,
    pub meters: Meters,
    pub transport: Transport,
    /// 0 = bank A.
    pub bank: u8,
    pub shift: bool,
    /// The phase of every blinking light: lit when true.
    pub blink: bool,
    /// The next step in plain words for the current state; None when the coach is off.
    pub coach: Option<String>,
    /// The audio output runs (the LED under the bank letter).
    pub power: bool,
    pub project: String,
    pub status: String,
    /// Short notes drawn on the status line beside the project name (read-only, touch).
    pub badges: Vec<String>,
    /// The display shows a list: the arrow keys, the wheel over the display and touches on it
    /// move along it, and the wheel over the encoder scrolls up on scroll-up.
    pub rows: Option<RowKind>,
    /// The display drawn as graphics; None draws [`Self::display`] as text.
    pub gfx: Option<super::gfx::Screen>,
    /// MENU or a big list over part of the panel; touches there go to it.
    pub sheet: Option<Sheet>,
    /// A pop-up asks a question: the pads are drawn dim, as the device dims them.
    pub pads_dim: bool,
    /// The learning layer around the device's controls.
    pub learn: Learn,
}

/// What the learning layer draws: a lesson's outlined controls and its band under the
/// panel, and the "What is this?" card over the display.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Learn {
    /// Controls outlined for the step; every other control is drawn a little dim. A region
    /// ("display", "transport") may be named too.
    pub highlight: Vec<ControlId>,
    /// 0..1: the outline's pulse.
    pub pulse: f32,
    /// The lesson band under the panel; the panel is laid out above it while it shows.
    pub band: Option<Band>,
    /// The explanation of a control, over the display.
    pub card: Option<Card>,
    /// "What is this?" waits for a control: the next one is explained, not used.
    pub armed: bool,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Band {
    /// The lesson and the step: "Record a first beat  ·  step 3 of 7".
    pub title: String,
    /// What to do and why, or what just happened.
    pub text: String,
    /// What the last press did when it was not the step's, and how to get back.
    pub note: String,
    /// `text` confirms a finished step.
    pub done: bool,
    /// The words on the band's three buttons; an empty one is not drawn.
    pub buttons: [String; 3],
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Card {
    pub title: String,
    pub lines: Vec<String>,
}

impl PanelView {
    pub fn light(&self, id: &str) -> Light {
        self.lights.get(id).copied().unwrap_or_default()
    }

    /// The light as drawn now: a blinking one is lit or unlit by the phase.
    pub fn shown(&self, id: &str) -> Light {
        match self.light(id) {
            Light::Blink if self.blink => Light::Lit,
            Light::Blink => Light::On,
            l => l,
        }
    }

    pub fn dial(&self, id: &str) -> DialLook {
        self.dials.get(id).cloned().unwrap_or_default()
    }
}
