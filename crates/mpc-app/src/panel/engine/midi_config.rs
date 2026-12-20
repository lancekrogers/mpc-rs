//! MIDI Configuration (SHIFT+PAD 8): one row per setting. The ENCODER, the Up/Down arrows or a
//! tap picks a row; -/+, Left/Right or K1 changes it, a push or a second tap steps it round;
//! B1 goes back. The MIDI rows are kept in the project's app settings; the MIDI In port is
//! read-only. The last row resets them, the takeover modes and the input settings: B3 YES,
//! B1 NO.

use mpc_core::control::{TakeoverMode, TakeoverModes};
use mpc_core::midi_sync::MidiSettings;
use serde_json::Value;

use crate::midi_link::SETTINGS_KEY;

use super::EngineModel;
use super::screen::{Button, Knob, Screen};
use crate::panel::model::RowKind;

#[derive(Debug, Default)]
pub struct MidiConfigUi {
    pub at: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Row {
    Port,
    Midi(&'static str, &'static [&'static str]),
    Params,
    KnobFx,
    Fader,
    Reset,
}

const RESET_ASK: &str = "Reset Factory Settings: B3 YES resets every setting, B1 NO";

const CHANNELS: [&str; 16] = [
    "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14", "15", "16",
];
const IN_CHANNELS: [&str; 17] = [
    "All", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14", "15", "16",
];
const SYNC: [&str; 3] = ["Off", "Midi Clock", "MTC"];
const ON_OFF: [&str; 2] = ["Off", "On"];

const ROWS: [Row; 14] = [
    Row::Port,
    Row::Midi("MIDI Port", &["External", "USB"]),
    Row::Midi("MIDI In Channel", &IN_CHANNELS),
    Row::Midi("MIDI Out Channel", &CHANNELS),
    Row::Midi("Pad MIDI In", &ON_OFF),
    Row::Midi("Pad MIDI Out", &["Never", "Always", "Empty"]),
    Row::Midi("MIDI Sync In", &SYNC),
    Row::Midi("MIDI Sync Out", &SYNC),
    Row::Midi("MIDI Thru", &ON_OFF),
    Row::Midi("Receive Program Change", &["Off", "Sequence"]),
    Row::Params,
    Row::KnobFx,
    Row::Fader,
    Row::Reset,
];

/// The MIDI rows as saved in the project.
pub fn settings(m: &EngineModel) -> MidiSettings {
    m.session
        .project
        .app
        .as_ref()
        .map_or_else(MidiSettings::default, |a| {
            MidiSettings::from_settings(a, SETTINGS_KEY)
        })
}

fn midi_value(m: &EngineModel, name: &str) -> String {
    settings(m).to_json()[name]
        .as_str()
        .unwrap_or_default()
        .to_string()
}

/// The choice `dir` from `i` among `n`; `round` goes past the last back to the first.
fn next_index(i: usize, n: usize, dir: i32, round: bool) -> usize {
    let (i, n) = (i as i32, n as i32);
    if round {
        (i + dir).rem_euclid(n) as usize
    } else {
        (i + dir).clamp(0, n - 1) as usize
    }
}

fn change_midi(m: &mut EngineModel, name: &str, values: &[&str], dir: i32, round: bool) {
    let now = midi_value(m, name);
    let i = values.iter().position(|&v| v == now).unwrap_or(0);
    let next = values[next_index(i, values.len(), dir, round)];
    let mut json = settings(m).to_json();
    json[name] = Value::from(next);
    let s = MidiSettings::from_json(&json);
    m.session
        .project
        .app
        .get_or_insert_with(Default::default)
        .insert(SETTINGS_KEY.into(), s.to_json());
    m.session.dirty = true;
    if let Some(link) = m.link.as_mut() {
        link.apply(s);
    }
    let note = match (name, next) {
        ("MIDI Port", _) if !crate::midi_link::OWN_PORT => {
            " (USB works on macOS, Linux and iPad only)"
        }
        ("MIDI Port", _) => " (opens the ports at the next launch)",
        _ if m.link.is_none() => " (saved; MIDI is not running)",
        _ => "",
    };
    m.say(format!("{name}: {next}{note}"));
}

pub(super) fn modes(m: &EngineModel) -> TakeoverModes {
    m.ui.takeover.panel.modes
}

pub(super) fn cycle(mode: TakeoverMode, dir: i32, round: bool) -> TakeoverMode {
    let all = TakeoverMode::ALL;
    let i = all.iter().position(|&x| x == mode).unwrap_or(0);
    all[next_index(i, all.len(), dir, round)]
}

/// Why the MIDI ports cannot be changed on a page.
pub const IN_CHOSEN: &str = if crate::host::DESKTOP {
    "MIDI In is read-only: it is chosen at launch (--midi <port>)"
} else {
    "MIDI In is whatever controller is plugged in"
};
pub const OUT_CHOSEN: &str = if crate::host::DESKTOP {
    "MIDI Out is read-only: it is chosen at launch (--midi-out <port>)"
} else {
    "MIDI Out goes to other apps: set MIDI Port to USB in MIDI Config, then restart"
};

/// The rows as shown: label and value.
pub fn rows(m: &EngineModel) -> Vec<(String, String)> {
    let t = modes(m);
    ROWS.iter()
        .map(|r| match r {
            Row::Port => {
                let mut line = m.midi.probe_line();
                if m.link.as_ref().is_some_and(|l| l.following()) {
                    line.push_str("  following clock");
                }
                ("MIDI In".into(), line)
            }
            Row::Midi(name, _) => (name.to_string(), midi_value(m, name)),
            Row::Params => ("Param Takeover".into(), t.params.label().into()),
            Row::KnobFx => ("Knob FX Takeover".into(), t.knob_fx.label().into()),
            Row::Fader => ("Fader Takeover".into(), t.fader.label().into()),
            Row::Reset => ("Reset Factory Settings".into(), "B3 YES / B1 NO".into()),
        })
        .collect()
}

pub fn selected(m: &EngineModel) -> usize {
    m.ui.midi_config.at.min(ROWS.len() - 1)
}

/// Row `i` shows a setting the app cannot change: the MIDI input port.
pub fn read_only(i: usize) -> bool {
    ROWS.get(i) == Some(&Row::Port)
}

fn change(m: &mut EngineModel, dir: i32, round: bool) {
    let mut t = modes(m);
    let (name, mode) = match ROWS[selected(m)] {
        Row::Port => {
            m.say(IN_CHOSEN);
            return;
        }
        Row::Midi(name, values) => return change_midi(m, name, values, dir, round),
        Row::Reset => return m.say(RESET_ASK),
        Row::Params => {
            t.params = cycle(t.params, dir, round);
            ("Param Takeover", t.params)
        }
        Row::KnobFx => {
            t.knob_fx = cycle(t.knob_fx, dir, round);
            ("Knob FX Takeover", t.knob_fx)
        }
        Row::Fader => {
            t.fader = cycle(t.fader, dir, round);
            ("Fader Takeover", t.fader)
        }
    };
    super::takeover::set_modes(m, t);
    m.say(format!("{name}: {}", mode.label()));
}

pub struct MidiConfigScreen;
pub static MIDI_CONFIG: MidiConfigScreen = MidiConfigScreen;

impl Screen for MidiConfigScreen {
    fn rows(&self, _m: &EngineModel) -> Option<RowKind> {
        Some(RowKind::Values)
    }

    fn title(&self, _m: &EngineModel) -> String {
        "MIDI CONFIG".into()
    }

    fn knob(&self, m: &EngineModel, k: usize, _shift: bool) -> Option<Knob> {
        let t = modes(m);
        let mode = match ROWS[selected(m)] {
            Row::Port => return None,
            Row::Midi(name, values) => {
                let v = midi_value(m, name);
                let i = values.iter().position(|&x| x == v).unwrap_or(0);
                let at = i as f64 / (values.len() - 1).max(1) as f64;
                return (k == 0).then(|| Knob::new(name.to_uppercase(), v, at));
            }
            Row::Params => t.params,
            Row::KnobFx => t.knob_fx,
            Row::Fader => t.fader,
            Row::Reset => return None,
        };
        (k == 0).then(|| {
            let (label, value) = rows(m).swap_remove(selected(m));
            let i = TakeoverMode::ALL
                .iter()
                .position(|&x| x == mode)
                .unwrap_or(0);
            Knob::new(label.to_uppercase(), value, i as f64 / 2.0)
        })
    }

    fn turn(&self, m: &mut EngineModel, _k: usize, dir: i32, _shift: bool) {
        change(m, dir.signum(), false);
    }

    fn button(&self, m: &EngineModel, b: usize, _shift: bool) -> Option<Button> {
        let reset = ROWS[selected(m)] == Row::Reset;
        match (b, reset) {
            (0, false) => Some(Button::new("BACK", false)),
            (2, false) => Some(Button::new("SETTINGS", false)),
            (0, true) => Some(Button::new("NO", false)),
            (2, true) => Some(Button::new("YES", true)),
            _ => None,
        }
    }

    fn press(&self, m: &mut EngineModel, b: usize, _shift: bool) {
        if ROWS[selected(m)] == Row::Reset {
            m.ui.midi_config.at = selected(m) - 1;
            if b == 2 {
                reset(m);
            } else {
                m.say("nothing was reset");
            }
            return;
        }
        if b == 2 {
            m.set_screen(super::screen::ScreenId::Settings);
        } else {
            m.close_menu();
        }
    }

    fn encoder(&self, _m: &EngineModel) -> Option<&'static str> {
        Some("setting")
    }

    fn turn_encoder(&self, m: &mut EngineModel, dir: i32, _shift: bool) {
        let n = ROWS.len() as i32;
        m.ui.midi_config.at = (selected(m) as i32 + dir).clamp(0, n - 1) as usize;
        if ROWS[selected(m)] == Row::Reset {
            m.say(RESET_ASK);
        }
    }

    fn push(&self, m: &mut EngineModel, _shift: bool) -> bool {
        change(m, 1, true);
        true
    }

    fn minus_plus(&self, m: &mut EngineModel, dir: i32) -> bool {
        change(m, dir, false);
        true
    }
}

/// Every MIDI row, takeover mode and input setting back to its default; the input goes
/// back to the system default at the next launch. Touch calibration and projects are kept.
fn reset(m: &mut EngineModel) {
    let s = MidiSettings::default();
    let app = m.session.project.app.get_or_insert_with(Default::default);
    app.insert(SETTINGS_KEY.into(), s.to_json());
    for key in [
        crate::capture::INPUT_ID_KEY,
        crate::capture::REC_GAIN_KEY,
        "inputName",
    ] {
        app.remove(key);
    }
    if let Some(link) = m.link.as_mut() {
        link.apply(s);
    }
    super::takeover::set_modes(m, TakeoverModes::default());
    m.ui.menus.fader_target = 0;
    m.ui.menus.fader_on = true;
    m.ui.record.threshold_db = mpc_core::record::THRESHOLD_MIN_DB;
    super::record::set_monitor(m, super::record::Monitor::Off);
    super::record::follow_listening(m);
    m.say("factory settings restored; the system's default input is used from the next launch");
}
