//! Settings: the computer's side of the device's configuration menus, on one page. The
//! audio input (picked from a list, by id), its channels, an input test with a level, the
//! monitor mode, the output, touch calibration and velocity, the takeover modes and the MIDI
//! ports.
//! Showing the page opens nothing; only TEST opens the input, until it is turned off or the
//! page is left. The output and the MIDI ports are read-only here: they are set at launch.

use mpc_audio::{InputDevice, InputSpec};
use mpc_core::control::TakeoverModes;
use mpc_core::record_source::{GuideSource, InputChannels, OnComputer};

use super::EngineModel;
use super::record;
use super::screen::{Button, Knob, Screen};
use crate::app::Audio;
use crate::capture::INPUT_ID_KEY;
use crate::panel::model::RowKind;

#[derive(Debug, Default)]
pub struct SettingsUi {
    pub at: usize,
    /// The input list is open, at this row.
    pub picking: Option<usize>,
    pub devices: Vec<InputDevice>,
    /// TEST is on: the input is open and its level shows.
    pub testing: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Row {
    Input,
    Channels,
    Test,
    Monitor,
    Gain,
    Output,
    Touch,
    TouchVelocity,
    Params,
    KnobFx,
    Fader,
    MidiIn,
    MidiOut,
    Coach,
    BigLists,
    Preview,
}

const ROWS: [Row; 16] = [
    Row::Input,
    Row::Channels,
    Row::Test,
    Row::Monitor,
    Row::Gain,
    Row::Output,
    Row::Touch,
    Row::TouchVelocity,
    Row::Params,
    Row::KnobFx,
    Row::Fader,
    Row::MidiIn,
    Row::MidiOut,
    Row::Coach,
    Row::BigLists,
    Row::Preview,
];

fn row(m: &EngineModel) -> Row {
    ROWS[m.ui.settings.at.min(ROWS.len() - 1)]
}

pub fn selected(m: &EngineModel) -> usize {
    m.ui.settings.at.min(ROWS.len() - 1)
}

/// Row `i` shows a setting the app cannot change (the output, the MIDI ports).
pub fn read_only(m: &EngineModel, i: usize) -> bool {
    m.ui.settings.picking.is_none()
        && matches!(ROWS.get(i), Some(Row::Output | Row::MidiIn | Row::MidiOut))
}

/// The chosen input's label, or why there is none.
pub fn input_label(m: &EngineModel) -> String {
    match m.sampling.as_ref() {
        None => "no input (sampling is off)".into(),
        Some(s) => s.selected().unwrap_or_else(|| "none chosen".into()),
    }
}

fn refresh(m: &mut EngineModel) {
    let listed = m.sampling.as_ref().map(|s| s.devices());
    match listed {
        Some(Ok(d)) => m.ui.settings.devices = d,
        Some(Err(e)) => {
            m.ui.settings.devices.clear();
            m.say(format!("input devices: {e}"));
        }
        None => m.ui.settings.devices.clear(),
    }
}

/// Channel choices: the first pair and each of the first two channels, or every pair and
/// channel of an open device with more.
fn channel_choices(m: &EngineModel) -> Vec<InputChannels> {
    let n = m
        .sampling
        .as_ref()
        .and_then(|s| s.status().open)
        .map_or(2, |(_, ch)| ch.max(2));
    let mut out: Vec<InputChannels> = (0..n / 2)
        .map(|p| InputChannels::Stereo(2 * p, 2 * p + 1))
        .collect();
    out.extend((0..n).map(InputChannels::Mono));
    out
}

fn level_text(m: &EngineModel) -> String {
    if !m.ui.settings.testing {
        return "OFF (B2 TEST)".into();
    }
    let p = m.ui.record.peak.clamp(0.0, 1.0);
    let db = if p > 0.0 { 20.0 * p.log10() } else { -96.0 };
    let bars = ((db + 60.0) / 6.0).clamp(0.0, 10.0) as usize;
    format!("{}{} {db:.0} dB", "|".repeat(bars), ".".repeat(10 - bars))
}

fn touch_text(m: &EngineModel) -> String {
    use crate::panel::PanelModel;
    let n = m
        .setting(crate::touch::saved::KEY)
        .and_then(|v| {
            v.get("calibrations")
                .and_then(|c| c.as_array())
                .map(Vec::len)
        })
        .unwrap_or(0);
    match n {
        0 => "not calibrated".into(),
        1 => "calibrated (1 screen); push resets".into(),
        n => format!("calibrated ({n} screens); push resets"),
    }
}

fn output_text(m: &EngineModel) -> String {
    match &m.audio {
        Audio::Running { output, .. } => format!(
            "{} ({} Hz, the system's output)",
            output.info.device, output.info.sample_rate
        ),
        Audio::Failed(e) => format!("none: {e}"),
        #[cfg(test)]
        Audio::Null { .. } => "none (test)".into(),
    }
}

fn modes(m: &EngineModel) -> TakeoverModes {
    m.ui.takeover.panel.modes
}

/// The rows as shown: label and value.
pub fn rows(m: &EngineModel) -> Vec<(String, String)> {
    if m.ui.settings.picking.is_some() {
        let current = m
            .sampling
            .as_ref()
            .and_then(|s| s.selected_device().map(|d| d.id));
        return m
            .ui
            .settings
            .devices
            .iter()
            .map(|d| {
                let mark = if current.as_deref() == Some(&d.id) {
                    "current"
                } else {
                    ""
                };
                (d.label.clone(), mark.to_string())
            })
            .collect();
    }
    let t = modes(m);
    ROWS.iter()
        .map(|r| match r {
            Row::Input => ("Audio Input".into(), input_label(m)),
            Row::Channels => (
                "Input Channels".into(),
                m.sampling
                    .as_ref()
                    .map_or("-".into(), |s| s.channels().key()),
            ),
            Row::Test => ("Test Input".into(), level_text(m)),
            Row::Monitor => (
                "Monitor".into(),
                record::monitor_name(m.ui.record.monitor).into(),
            ),
            Row::Gain => (
                "Rec Gain".into(),
                format!("{:+.0} dB", record::rec_gain_db(m)),
            ),
            Row::Output => ("Audio Output".into(), output_text(m)),
            Row::Touch => ("Touch".into(), touch_text(m)),
            Row::TouchVelocity => ("Touch Velocity".into(), touch_velocity_text(m)),
            Row::Params => ("Param Takeover".into(), t.params.label().into()),
            Row::KnobFx => ("Knob FX Takeover".into(), t.knob_fx.label().into()),
            Row::Fader => ("Fader Takeover".into(), t.fader.label().into()),
            Row::MidiIn => ("MIDI In".into(), m.midi.probe_line()),
            Row::MidiOut => (
                "MIDI Out".into(),
                m.link
                    .as_ref()
                    .and_then(|l| l.notes.iter().find(|n| n.starts_with("MIDI out")))
                    .cloned()
                    .unwrap_or_else(|| {
                        if crate::host::DESKTOP {
                            "off (--midi-out <port>)".into()
                        } else {
                            "off (MIDI Port USB sends to other apps)".into()
                        }
                    }),
            ),
            Row::Coach => (
                "Coach Line".into(),
                if m.ui.coach_off { "OFF" } else { "ON" }.into(),
            ),
            Row::BigLists => ("Big Lists".into(), super::big::setting_text(m)),
            Row::Preview => ("Sample Preview".into(), super::preview::setting_text(m)),
        })
        .collect()
}

/// The row the list highlights.
pub fn highlight(m: &EngineModel) -> usize {
    m.ui.settings.picking.unwrap_or_else(|| selected(m))
}

/// Puts `device` in use for the next take, and keeps it in the project (by id, label beside).
pub fn choose(m: &mut EngineModel, device: &InputDevice) {
    let spec = InputSpec::Id {
        id: device.id.clone(),
        label: Some(device.label.clone()),
    };
    let Some(s) = m.sampling.as_mut() else {
        m.say("sampling is off: no input can be chosen");
        return;
    };
    if let Err(e) = s
        .select(&spec)
        .and_then(|_| s.set_source(mpc_audio::Source::Input))
    {
        m.say(format!("input {}: {e}", device.label));
        return;
    }
    m.ui.record.chosen = Some(device.id.clone());
    m.ui.record.source = mpc_audio::Source::Input;
    if let Some(at) = GuideSource::ALL.iter().position(|g| {
        matches!(
            g.on_computer(),
            OnComputer::ChosenInput(InputChannels::Stereo(0, 1))
        )
    }) {
        m.ui.record.guide = at;
    }
    let p = &mut m.session.project;
    p.app
        .get_or_insert_with(Default::default)
        .insert(INPUT_ID_KEY.into(), device.id.clone().into());
    let rec = p
        .rest
        .entry("record")
        .or_insert_with(|| serde_json::json!({}));
    if let Some(o) = rec.as_object_mut() {
        o.insert("source".into(), device.label.clone().into());
    }
    m.session.dirty = true;
    let kept = if m.machine.writes() {
        "kept for the next launch"
    } else if m.session.writable_dir().is_some() {
        "kept in the project"
    } else {
        "for this session (no project folder)"
    };
    m.say(format!("input: {} ({kept})", device.label));
}

fn set_testing(m: &mut EngineModel, on: bool) {
    if on && m.sampling.is_none() {
        m.say("sampling is off: there is no input to test");
        return;
    }
    m.ui.settings.testing = on;
    record::follow_listening(m);
    m.say(if on {
        format!("testing {}: speak or play into it", input_label(m))
    } else {
        "input test off: the input is closed".to_string()
    });
}

fn step_input(m: &mut EngineModel, dir: i32) {
    refresh(m);
    let list = m.ui.settings.devices.clone();
    if list.is_empty() {
        m.say("no input devices are listed");
        return;
    }
    let now = m
        .sampling
        .as_ref()
        .and_then(|s| s.selected_device())
        .and_then(|d| list.iter().position(|x| x.id == d.id));
    let i = match now {
        Some(i) => (i as i32 + dir).clamp(0, list.len() as i32 - 1) as usize,
        None => 0,
    };
    choose(m, &list[i]);
}

fn change(m: &mut EngineModel, dir: i32) {
    step(m, dir, false);
}

/// Steps the highlighted row's value; `round` goes from the last choice back to the first.
fn step(m: &mut EngineModel, dir: i32, round: bool) {
    let mut t = modes(m);
    match row(m) {
        Row::Input => step_input(m, dir),
        Row::Channels => {
            let all = channel_choices(m);
            let now = m.sampling.as_ref().map(|s| s.channels());
            let i = all.iter().position(|c| Some(*c) == now).unwrap_or(0) as i32;
            let next = all[(i + dir).clamp(0, all.len() as i32 - 1) as usize];
            match m.sampling.as_mut().map(|s| s.set_channels(next)) {
                Some(Ok(())) => {
                    record::keep_channels(m, next);
                    m.say(format!("input channels {}", next.key()));
                }
                Some(Err(e)) => m.say(format!("input channels: {e}")),
                None => m.say("sampling is off"),
            }
        }
        Row::Test => set_testing(m, dir > 0),
        Row::Monitor => record::monitor_step(m, dir),
        Row::Gain => record::rec_gain_step(m, dir),
        Row::Output => {
            m.say("Audio Output is read-only: the app plays through the system's default output")
        }
        Row::Touch => reset_touch(m),
        Row::TouchVelocity => touch_velocity_step(m, dir, round),
        Row::Params | Row::KnobFx | Row::Fader => {
            let r = row(m);
            let mode = match r {
                Row::Params => &mut t.params,
                Row::KnobFx => &mut t.knob_fx,
                _ => &mut t.fader,
            };
            *mode = super::midi_config::cycle(*mode, dir, round);
            let label = mode.label();
            super::takeover::set_modes(m, t);
            m.say(format!("takeover: {label}"));
        }
        Row::MidiIn => m.say(super::midi_config::IN_CHOSEN),
        Row::MidiOut => m.say(super::midi_config::OUT_CHOSEN),
        Row::BigLists => super::big::step(m, dir, round),
        Row::Preview => super::preview::step(m, dir, round),
        Row::Coach => {
            m.ui.coach_off = if round { !m.ui.coach_off } else { dir < 0 };
            m.say(if m.ui.coach_off {
                "coach line off"
            } else {
                "coach line on: it says the next step"
            });
        }
    }
}

pub fn touch_velocity_text(m: &EngineModel) -> String {
    use mpc_core::expression::TouchVelocity as T;
    match m.ui.touch_velocity {
        T::Full => "FULL (every touch at full level)".into(),
        T::Position => "POSITION (higher on the pad is louder)".into(),
        T::Pressure if m.ui.touch_fell_back => "PRESSURE (not usable here: by position)".into(),
        T::Pressure => "PRESSURE (where the screen measures it)".into(),
    }
}

fn touch_velocity_step(m: &mut EngineModel, dir: i32, round: bool) {
    use mpc_core::expression::TouchVelocity as T;
    let n = T::ALL.len() as i32;
    let i = T::ALL
        .iter()
        .position(|t| *t == m.ui.touch_velocity)
        .unwrap_or(0) as i32;
    let next = if round {
        (i + 1).rem_euclid(n)
    } else {
        (i + dir).clamp(0, n - 1)
    };
    m.ui.touch_velocity = T::ALL[next as usize];
    m.ui.touch_fell_back = false;
    m.say(format!("touch velocity: {}", touch_velocity_text(m)));
}

/// The newest touch fell back from Pressure to position: said once, when it starts.
pub fn touch_fell_back(m: &mut EngineModel, fell_back: bool) {
    if fell_back && !m.ui.touch_fell_back {
        m.say("Touch Velocity PRESSURE: this screen's touch-down pressure does not follow the hit yet, so pads play by position");
    }
    m.ui.touch_fell_back = fell_back;
}

fn reset_touch(m: &mut EngineModel) {
    use crate::panel::PanelModel;
    m.set_setting(crate::touch::saved::KEY, None);
    m.say("touch calibration forgotten: the next launch calibrates afresh");
}

pub struct SettingsScreen;
pub static SETTINGS: SettingsScreen = SettingsScreen;

impl Screen for SettingsScreen {
    fn rows(&self, m: &EngineModel) -> Option<RowKind> {
        Some(if m.ui.settings.picking.is_some() {
            RowKind::Pick
        } else {
            RowKind::Values
        })
    }

    fn back(&self, m: &mut EngineModel) -> bool {
        m.ui.settings.picking.is_some() && {
            self.press(m, 0, false);
            true
        }
    }

    fn title(&self, m: &EngineModel) -> String {
        if m.ui.settings.picking.is_some() {
            "SETTINGS  AUDIO INPUT".into()
        } else {
            "SETTINGS".into()
        }
    }

    fn enter(&self, m: &mut EngineModel) {
        m.ui.settings.picking = None;
        refresh(m);
    }

    fn leave(&self, m: &mut EngineModel) {
        m.ui.settings.picking = None;
        if m.ui.settings.testing {
            m.ui.settings.testing = false;
            record::follow_listening(m);
        }
    }

    fn knob(&self, m: &EngineModel, k: usize, _shift: bool) -> Option<Knob> {
        if k != 0 || m.ui.settings.picking.is_some() {
            return None;
        }
        let (label, value) = rows(m).swap_remove(selected(m));
        Some(Knob::new(label.to_uppercase(), value, 0.5))
    }

    fn turn(&self, m: &mut EngineModel, _k: usize, dir: i32, _shift: bool) {
        change(m, dir.signum());
    }

    fn button(&self, m: &EngineModel, b: usize, _shift: bool) -> Option<Button> {
        match b {
            0 => Some(Button::new(
                if m.ui.settings.picking.is_some() {
                    "CANCEL"
                } else {
                    "BACK"
                },
                false,
            )),
            1 => Some(Button::new("TEST", m.ui.settings.testing)),
            _ => m.ui.settings.picking.map(|_| Button::new("SELECT", false)),
        }
    }

    fn press(&self, m: &mut EngineModel, b: usize, _shift: bool) {
        match (b, m.ui.settings.picking) {
            (0, Some(_)) => {
                m.ui.settings.picking = None;
                m.say("input unchanged");
            }
            (0, None) => m.close_menu(),
            (1, _) => {
                let on = !m.ui.settings.testing;
                set_testing(m, on);
            }
            (_, Some(_)) => {
                self.push(m, false);
            }
            _ => {}
        }
    }

    fn encoder(&self, _m: &EngineModel) -> Option<&'static str> {
        Some("setting")
    }

    fn turn_encoder(&self, m: &mut EngineModel, dir: i32, _shift: bool) {
        if let Some(at) = m.ui.settings.picking {
            let n = m.ui.settings.devices.len().max(1) as i32;
            m.ui.settings.picking = Some((at as i32 + dir).clamp(0, n - 1) as usize);
            return;
        }
        let n = ROWS.len() as i32;
        m.ui.settings.at = (selected(m) as i32 + dir).clamp(0, n - 1) as usize;
    }

    fn push(&self, m: &mut EngineModel, _shift: bool) -> bool {
        if let Some(at) = m.ui.settings.picking {
            m.ui.settings.picking = None;
            if let Some(d) = m.ui.settings.devices.get(at).cloned() {
                choose(m, &d);
            }
            return true;
        }
        match row(m) {
            Row::Input => {
                refresh(m);
                if m.ui.settings.devices.is_empty() {
                    m.say("no input devices are listed");
                } else {
                    let current = m
                        .sampling
                        .as_ref()
                        .and_then(|s| s.selected_device())
                        .and_then(|d| m.ui.settings.devices.iter().position(|x| x.id == d.id));
                    m.ui.settings.picking = Some(current.unwrap_or(0));
                    m.say("pick an input: tap it or move with the arrows; tap again, push or B3 selects, B1 cancels");
                }
            }
            Row::Test => {
                let on = !m.ui.settings.testing;
                set_testing(m, on);
            }
            _ => step(m, 1, true),
        }
        true
    }

    fn minus_plus(&self, m: &mut EngineModel, dir: i32) -> bool {
        if m.ui.settings.picking.is_some() {
            self.turn_encoder(m, super::screen::list_step(dir), false);
        } else {
            change(m, dir);
        }
        true
    }
}

/// Whether the test keeps the input open.
pub fn testing(m: &EngineModel) -> bool {
    m.ui.settings.testing && m.screen == super::screen::ScreenId::Settings
}
