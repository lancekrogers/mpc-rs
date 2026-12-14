//! What each screen gives the panel: K1-K3, B1-B3, the encoder, -/+, the pads and the fader
//! reach the current screen through [`Screen`]; a control the screen leaves out is dead there.

use super::EngineModel;
use crate::panel::model::{PadLook, RowKind};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ScreenId {
    Sample,
    Chop,
    Seq,
    StepEdit,
    TimeCorrect,
    PadFx,
    FlexBeat,
    FxSelect,
    Compressor,
    Song,
    Project,
    Record,
    Resample,
    Fader,
    MidiConfig,
    InputConfig,
    Browser,
    Name,
    Settings,
    Menu,
    ResamplePads,
    Lessons,
}

impl ScreenId {
    /// Opened from another screen and closed back to it.
    pub fn is_menu(self) -> bool {
        matches!(
            self,
            ScreenId::Compressor
                | ScreenId::Fader
                | ScreenId::MidiConfig
                | ScreenId::InputConfig
                | ScreenId::Resample
                | ScreenId::Browser
                | ScreenId::Project
                | ScreenId::TimeCorrect
                | ScreenId::Name
                | ScreenId::Settings
                | ScreenId::Menu
                | ScreenId::Lessons
                | ScreenId::ResamplePads
        )
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Knob {
    pub label: String,
    pub display: String,
    /// 0..1.
    pub meter: f32,
}

impl Knob {
    pub fn new(label: impl Into<String>, display: impl Into<String>, meter: f64) -> Self {
        Self {
            label: label.into(),
            display: display.into(),
            meter: meter.clamp(0.0, 1.0) as f32,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Button {
    pub label: String,
    pub active: bool,
}

impl Button {
    pub fn new(label: impl Into<String>, active: bool) -> Self {
        Self {
            label: label.into(),
            active,
        }
    }
}

/// What a pad press did on a screen.
#[allow(dead_code)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PadUse {
    /// The screen leaves it to play the pad's sound.
    Play,
    /// The screen used it; nothing to do on release.
    Used,
    /// The screen used it and wants the release too.
    Held,
}

/// Every screen's state that outlives a frame.
#[allow(dead_code)]
#[derive(Debug, Default)]
pub struct UiState {
    pub sample: super::sample::SampleUi,
    pub chop: super::chop::ChopUi,
    pub seq: super::seq::SeqUi,
    pub step: super::stepedit::StepUi,
    pub fx: super::fx::FxUi,
    pub song: super::song::SongUi,
    pub project: super::project::ProjectUi,
    pub record: super::record::RecordUi,
    pub rec_length: super::rec_length::RecLengthUi,
    pub menus: super::menus::MenuUi,
    pub browser: super::browser::BrowserUi,
    pub name: super::name::NameUi,
    pub takeover: super::takeover::TakeoverUi,
    pub midi_config: super::midi_config::MidiConfigUi,
    pub midi_in: super::midi_in::MidiInUi,
    pub settings: super::settings::SettingsUi,
    /// ERASE + knob asked to erase this pad's automation of this parameter.
    pub erase_auto: Option<(u8, mpc_core::project::AutoParam)>,
    /// A pad copy takes the source's events in the current sequence too.
    pub copy_events: bool,
    /// ERASE + a pad while armed asks to erase that pad's events in the sequence.
    pub erase_events: Option<u8>,
    /// The pad whose sample ERASE just removed, offered for undo until the next edit.
    pub erased: Option<usize>,
    /// The sequence ERASE just emptied, offered for undo the same way.
    pub erased_seq: Option<usize>,
    pub latch: super::latch::LatchUi,
    pub knob_pick: super::knob_pick::KnobPickUi,
    pub menu: super::menu::MenuUi,
    pub big: super::big::BigUi,
    pub preview: super::preview::PreviewUi,
    pub resample_pads: super::resample_pads::ResamplePadsUi,
    pub resample: super::resample::ResampleUi,
    /// The coach line is turned off in Settings.
    pub coach_off: bool,
    pub touch_velocity: mpc_core::expression::TouchVelocity,
    /// Pressure was chosen but the newest touch played by position: the screen's touch-down
    /// readings have not proven to follow the hit.
    pub touch_fell_back: bool,
    pub silent: super::silent::SilentUi,
    pub learn: super::learn::LearnUi,
}

#[allow(unused_variables)]
pub trait Screen: Sync {
    fn title(&self, m: &EngineModel) -> String;
    /// The display lists rows here, which the encoder walks: what kind of list it is.
    fn rows(&self, m: &EngineModel) -> Option<RowKind> {
        None
    }
    /// Left on a list to pick from: back out of it; false when there is nothing to back out
    /// of on this screen itself.
    fn back(&self, m: &mut EngineModel) -> bool {
        false
    }
    fn knob(&self, m: &EngineModel, k: usize, shift: bool) -> Option<Knob> {
        None
    }
    fn turn(&self, m: &mut EngineModel, k: usize, dir: i32, shift: bool) {}
    /// A knob dragged to an absolute position, when its value is continuous.
    fn set_knob(&self, m: &mut EngineModel, k: usize, v: f64, shift: bool) -> bool {
        false
    }
    fn button(&self, m: &EngineModel, b: usize, shift: bool) -> Option<Button> {
        None
    }
    fn press(&self, m: &mut EngineModel, b: usize, shift: bool) {}
    fn release(&self, m: &mut EngineModel, b: usize) {}
    /// What the encoder does here, if anything.
    fn encoder(&self, m: &EngineModel) -> Option<&'static str> {
        None
    }
    fn turn_encoder(&self, m: &mut EngineModel, dir: i32, shift: bool) {}
    /// Encoder push; false when it does nothing here.
    fn push(&self, m: &mut EngineModel, shift: bool) -> bool {
        false
    }
    /// -/+; false to let them nudge the selected knob.
    fn minus_plus(&self, m: &mut EngineModel, dir: i32) -> bool {
        false
    }
    fn pad(&self, m: &mut EngineModel, local: usize, velocity: u8) -> PadUse {
        PadUse::Play
    }
    fn pad_up(&self, m: &mut EngineModel, pad: usize) {}
    fn pad_look(&self, m: &EngineModel, local: usize) -> Option<PadLook> {
        None
    }
    /// The fader, when the screen uses it itself.
    fn fader(&self, m: &mut EngineModel, dir: i32) -> bool {
        false
    }
    fn enter(&self, m: &mut EngineModel) {}
    fn leave(&self, m: &mut EngineModel) {}
}

/// A list row step from -/+ (or the arrow keys, which act as -/+): + moves up the list and
/// − down, as the guide's -/+ do (p.17); the encoder turns clockwise down the list.
pub fn list_step(dir: i32) -> i32 {
    -dir
}

pub fn get(id: ScreenId) -> &'static dyn Screen {
    match id {
        ScreenId::Sample => &super::sample::SAMPLE,
        ScreenId::Chop => &super::chop::CHOP,
        ScreenId::Seq => &super::seq::SEQ,
        ScreenId::StepEdit => &super::stepedit::STEP_EDIT,
        ScreenId::TimeCorrect => &super::seq::TIME_CORRECT,
        ScreenId::PadFx => &super::pad_fx::PAD_FX,
        ScreenId::FlexBeat => &super::fx::FLEX_BEAT,
        ScreenId::FxSelect => &super::fx::FX_SELECT,
        ScreenId::Compressor => &super::fx::COMPRESSOR,
        ScreenId::Song => &super::song::SONG,
        ScreenId::Project => &super::project::PROJECT,
        ScreenId::Record => &super::record::RECORD,
        ScreenId::Resample => &super::resample::RESAMPLE,
        ScreenId::Fader => &super::menus::FADER,
        ScreenId::MidiConfig => &super::midi_config::MIDI_CONFIG,
        ScreenId::InputConfig => &super::record::INPUT_CONFIG,
        ScreenId::Browser => &super::browser::BROWSER,
        ScreenId::Name => &super::name::NAME,
        ScreenId::Settings => &super::settings::SETTINGS,
        ScreenId::Menu => &super::menu::MENU,
        ScreenId::ResamplePads => &super::resample_pads::RESAMPLE_PADS,
        ScreenId::Lessons => &super::learn::list::LESSONS_SCREEN,
    }
}

/// The knob K`k` on this screen for the SHIFT state; SHIFT falls back to the plain knob.
pub fn knob_for(m: &EngineModel, k: usize, shift: bool) -> Option<Knob> {
    if super::fx::knob_fx_on(m) {
        return super::fx::knob_fx_knob(m, k, shift)
            .or_else(|| super::fx::knob_fx_knob(m, k, false));
    }
    let s = get(m.screen);
    if shift && let Some(knob) = s.knob(m, k, true) {
        return Some(knob);
    }
    s.knob(m, k, false)
}

/// Turns K`k`, using SHIFT's knob when there is one.
pub fn turn_knob(m: &mut EngineModel, k: usize, dir: i32, shift: bool) -> bool {
    if super::fx::knob_fx_on(m) {
        let shift = shift && super::fx::knob_fx_knob(m, k, true).is_some();
        return super::fx::knob_fx_turn(m, k, dir, shift);
    }
    let s = get(m.screen);
    let use_shift = shift && s.knob(m, k, true).is_some();
    if s.knob(m, k, use_shift).is_none() {
        return false;
    }
    s.turn(m, k, dir, use_shift);
    true
}

pub fn button_for(m: &EngineModel, b: usize, shift: bool) -> Option<Button> {
    if m.note_repeat_engaged() {
        return Some(super::controls::repeat_button(m, b, shift));
    }
    if let Some(asking) = super::erase_auto::button(m, b) {
        return asking;
    }
    if let Some(copy) = super::copy_with::button(m, b) {
        return copy;
    }
    get(m.screen).button(m, b, shift)
}
