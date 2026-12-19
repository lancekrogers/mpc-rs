//! MENU (the panel's MENU button or `?`): every mode and page in plain words, grouped by
//! task, each with the device's own button combination beside it. Choosing an entry presses
//! that combination for the user, so it lands exactly where the device's buttons would.

use super::EngineModel;
use super::screen::{Button, Screen, ScreenId};
use crate::host::DESKTOP;
use crate::panel::model::{Contact, RowKind};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Via {
    Press(&'static str),
    Shift(&'static str),
    /// SHIFT + PAD n (0-based): the function printed under the pad.
    ShiftPad(usize),
    /// The guided Resample pads page.
    ResamplePads,
    /// The lessons.
    Learn,
    /// A tablet's file picker.
    Import,
    /// A tablet's share sheet for the last song exported.
    Share,
}

#[derive(Debug, Clone, Copy)]
pub struct Entry {
    pub task: &'static str,
    pub name: &'static str,
    pub combo: &'static str,
    pub via: Via,
    /// Where it lands, for pages; None for a switch that stays on the page.
    pub lands: Option<ScreenId>,
}

const fn e(
    task: &'static str,
    name: &'static str,
    combo: &'static str,
    via: Via,
    lands: Option<ScreenId>,
) -> Entry {
    Entry {
        task,
        name,
        combo,
        via,
        lands,
    }
}

use ScreenId as S;
use Via::*;

pub const ENTRIES: [Entry; 32] = [
    e(
        "Learn",
        "Lessons: the controls step by step",
        "CTRL+G",
        Learn,
        Some(S::Lessons),
    ),
    e(
        "Play",
        "Play samples (Sample Mode)",
        "SAMPLE",
        Press("sample"),
        Some(S::Sample),
    ),
    e(
        "Play",
        "Pick and play sequences",
        "SEQ",
        Press("seq"),
        Some(S::Seq),
    ),
    e("Play", "Mute pads", "MUTE", Press("mute"), None),
    e(
        "Play",
        "Note Repeat",
        "NOTE REPEAT",
        Press("noterepeat"),
        None,
    ),
    e(
        "Record a sample",
        "Sample Record",
        "SAMPLE RECORD",
        Press("samplerecord"),
        Some(S::Record),
    ),
    e(
        "Record a sample",
        "Input Config",
        "SHIFT + SAMPLE",
        Shift("sample"),
        Some(S::InputConfig),
    ),
    e(
        "Edit a sample",
        "Choose this pad's sample",
        "SAMPLE SELECT",
        Press("sampleselect"),
        Some(S::Browser),
    ),
    e(
        "Edit a sample",
        "Chop",
        "CHOP",
        Press("chop"),
        Some(S::Chop),
    ),
    e(
        "Edit a sample",
        "Trim to Start/End",
        "SHIFT + PAD 13",
        ShiftPad(12),
        None,
    ),
    e(
        "Edit a sample",
        "Save this sample",
        "SHIFT + SAMPLE SELECT",
        Shift("sampleselect"),
        None,
    ),
    e(
        "Edit a sample",
        "Erase: then tap a pad",
        "ERASE (tap or hold)",
        Press("erase"),
        None,
    ),
    e(
        "Edit a sample",
        "Copy: then a pad, then where to",
        "SHIFT + ERASE",
        Shift("erase"),
        None,
    ),
    e("Fix a mistake", "Undo", "SHIFT + -", Shift("minus"), None),
    e("Fix a mistake", "Redo", "SHIFT + +", Shift("plus"), None),
    e(
        "Edit a sample",
        "Fader target",
        "SHIFT + PAD 9",
        ShiftPad(8),
        Some(S::Fader),
    ),
    e(
        "Record a sequence",
        "Sequence Mode (then SEQ RECORD, PLAY)",
        "SEQ",
        Press("seq"),
        Some(S::Seq),
    ),
    e(
        "Record a sequence",
        "Count-in on/off",
        "SHIFT + PAD 4",
        ShiftPad(3),
        None,
    ),
    e(
        "Record a sequence",
        "Metronome Off/On/Rec",
        "SHIFT + TAP TEMPO",
        Shift("taptempo"),
        None,
    ),
    e(
        "Record a sequence",
        "Rec Quantize on/off",
        "SHIFT + PAD 10",
        ShiftPad(9),
        None,
    ),
    e(
        "Edit a sequence",
        "Step Edit",
        "SHIFT + SEQ",
        Shift("seq"),
        Some(S::StepEdit),
    ),
    e(
        "Edit a sequence",
        "Time Correct",
        "SHIFT + PAD 14",
        ShiftPad(13),
        Some(S::TimeCorrect),
    ),
    e(
        "Effects",
        "Pad FX",
        "PAD FX",
        Press("padfx"),
        Some(S::PadFx),
    ),
    e(
        "Effects",
        "Flex Beat",
        "SHIFT + PAD FX",
        Shift("padfx"),
        Some(S::FlexBeat),
    ),
    e(
        "Effects",
        "Choose the Knob FX and its pads",
        "SHIFT + KNOB FX",
        Shift("knobfx"),
        Some(S::FxSelect),
    ),
    e(
        "Effects",
        "Compressor",
        "SHIFT + PAD 5",
        ShiftPad(4),
        Some(S::Compressor),
    ),
    e(
        "Effects",
        "Resample the sequence onto a pad",
        "SHIFT + PAD 11",
        ShiftPad(10),
        Some(S::Resample),
    ),
    e(
        "Effects",
        "Resample pads... (guided)",
        "MENU only",
        ResamplePads,
        Some(S::ResamplePads),
    ),
    e(
        "Song",
        "Song",
        "SHIFT + PAD 12",
        ShiftPad(11),
        Some(S::Song),
    ),
    e(
        "Project & files",
        "Project: save, load, new",
        "SHIFT + PAD 16",
        ShiftPad(15),
        Some(S::Project),
    ),
    e(
        "Settings",
        "Settings: input, touch, coach",
        "SETTINGS",
        Press("inputpick"),
        Some(S::Settings),
    ),
    e(
        "Settings",
        "MIDI Config",
        "SHIFT + PAD 8",
        ShiftPad(7),
        Some(S::MidiConfig),
    ),
];

/// What a tablet adds, where no file manager sits beside the app.
const ON_A_TABLET: [Entry; 2] = [
    e(
        "Project & files",
        "Import audio from Files",
        "MENU only",
        Import,
        None,
    ),
    e(
        "Project & files",
        "Share the last exported song",
        "MENU only",
        Share,
        None,
    ),
];

/// The entries this device has, in order.
pub fn entries(m: &EngineModel) -> impl Iterator<Item = &'static Entry> + use<> {
    let more: &'static [Entry] = if m.host.is_some() { &ON_A_TABLET } else { &[] };
    ENTRIES.iter().chain(more)
}

#[derive(Debug, Default)]
pub struct MenuUi {
    pub at: usize,
}

/// The rows as shown: what it is, and the device's way to it. Undo and Redo name the edit
/// they would act on and its place in the history.
pub fn rows(m: &EngineModel) -> Vec<(String, String)> {
    let h = m.deck.history();
    entries(m)
        .map(|e| {
            let name = match e.via {
                Via::Shift("minus") => match h.next_undo() {
                    Some((n, at)) => format!("Undo: {n} ({at} of {})", h.len()),
                    None => "Undo (nothing to undo)".into(),
                },
                Via::Shift("plus") => match h.next_redo() {
                    Some((n, at)) => format!("Redo: {n} ({at} of {})", h.len()),
                    None => "Redo (nothing to redo)".into(),
                },
                _ => e.name.to_string(),
            };
            let combo = if DESKTOP || e.combo != "CTRL+G" {
                e.combo
            } else {
                "MENU only"
            };
            (format!("{}: {name}", e.task), combo.to_string())
        })
        .collect()
}

/// MENU: opens the menu, or closes it when open.
pub fn toggle(m: &mut EngineModel) {
    if m.screen == ScreenId::Menu {
        m.close_menu();
    } else {
        m.set_screen(ScreenId::Menu);
    }
}

/// Does entry `i` the device's way: its buttons are pressed for the user.
pub fn run(m: &mut EngineModel, i: usize) {
    let Some(entry) = entries(m).nth(i).copied() else {
        return;
    };
    m.close_menu();
    match entry.via {
        Via::Press(id) => {
            m.press(id, false);
            m.release(id);
        }
        Via::Shift(id) => {
            m.press(id, true);
            m.release(id);
        }
        Via::ShiftPad(pad) => {
            m.pad_down(pad, 100, Contact::Mouse, true);
            m.pad_up(Contact::Mouse);
        }
        Via::ResamplePads => super::resample_pads::open(m),
        Via::Learn => super::learn::list::open(m),
        Via::Import => super::files_io::import(m),
        Via::Share => super::files_io::share_last(m),
    }
    if entry.lands.is_none() || m.screen == ScreenId::Menu {
        return;
    }
    let said = m.session.message.clone();
    m.say(format!("{said}  (next time: {})", entry.combo));
}

pub struct MenuScreen;
pub static MENU: MenuScreen = MenuScreen;

impl Screen for MenuScreen {
    fn title(&self, _m: &EngineModel) -> String {
        "MENU  every page, and its buttons".into()
    }

    fn rows(&self, _m: &EngineModel) -> Option<RowKind> {
        Some(RowKind::Pick)
    }

    fn button(&self, _m: &EngineModel, b: usize, _shift: bool) -> Option<Button> {
        match b {
            0 => Some(Button::new("CLOSE", false)),
            2 => Some(Button::new("GO", false)),
            _ => None,
        }
    }

    fn press(&self, m: &mut EngineModel, b: usize, _shift: bool) {
        if b == 0 {
            m.close_menu();
        } else {
            run(m, m.ui.menu.at);
        }
    }

    fn encoder(&self, _m: &EngineModel) -> Option<&'static str> {
        Some("item")
    }

    fn turn_encoder(&self, m: &mut EngineModel, dir: i32, _shift: bool) {
        let n = entries(m).count() as i32;
        m.ui.menu.at = (m.ui.menu.at as i32 + dir).clamp(0, n - 1) as usize;
    }

    fn push(&self, m: &mut EngineModel, _shift: bool) -> bool {
        run(m, m.ui.menu.at);
        true
    }

    fn minus_plus(&self, m: &mut EngineModel, dir: i32) -> bool {
        self.turn_encoder(m, super::screen::list_step(dir), false);
        true
    }
}
