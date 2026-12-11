//! MIDI Configuration (SHIFT+PAD 8): one row per setting. The ENCODER picks a row, -/+ or
//! K1 changes it, B1 goes back.

use mpc_core::control::{TakeoverMode, TakeoverModes};

use super::EngineModel;
use super::screen::{Button, Knob, Screen};

#[derive(Debug, Default)]
pub struct MidiConfigUi {
    pub at: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Row {
    Port,
    Params,
    KnobFx,
    Fader,
}

const ROWS: [Row; 4] = [Row::Port, Row::Params, Row::KnobFx, Row::Fader];

fn modes(m: &EngineModel) -> TakeoverModes {
    m.ui.takeover.panel.modes
}

fn cycle(mode: TakeoverMode, dir: i32) -> TakeoverMode {
    let all = TakeoverMode::ALL;
    let i = all.iter().position(|&x| x == mode).unwrap_or(0) as i32;
    all[(i + dir).clamp(0, all.len() as i32 - 1) as usize]
}

/// The rows as shown: label and value.
pub fn rows(m: &EngineModel) -> Vec<(String, String)> {
    let t = modes(m);
    ROWS.iter()
        .map(|r| match r {
            Row::Port => ("MIDI In".into(), m.midi.probe_line()),
            Row::Params => ("Param Takeover".into(), t.params.label().into()),
            Row::KnobFx => ("Knob FX Takeover".into(), t.knob_fx.label().into()),
            Row::Fader => ("Fader Takeover".into(), t.fader.label().into()),
        })
        .collect()
}

pub fn selected(m: &EngineModel) -> usize {
    m.ui.midi_config.at.min(ROWS.len() - 1)
}

fn change(m: &mut EngineModel, dir: i32) {
    let mut t = modes(m);
    let (name, mode) = match ROWS[selected(m)] {
        Row::Port => {
            m.say("the MIDI input is chosen at launch (--midi <port>)");
            return;
        }
        Row::Params => {
            t.params = cycle(t.params, dir);
            ("Param Takeover", t.params)
        }
        Row::KnobFx => {
            t.knob_fx = cycle(t.knob_fx, dir);
            ("Knob FX Takeover", t.knob_fx)
        }
        Row::Fader => {
            t.fader = cycle(t.fader, dir);
            ("Fader Takeover", t.fader)
        }
    };
    super::takeover::set_modes(m, t);
    m.say(format!("{name}: {}", mode.label()));
}

pub struct MidiConfigScreen;
pub static MIDI_CONFIG: MidiConfigScreen = MidiConfigScreen;

impl Screen for MidiConfigScreen {
    fn title(&self, _m: &EngineModel) -> String {
        "MIDI CONFIG".into()
    }

    fn knob(&self, m: &EngineModel, k: usize, _shift: bool) -> Option<Knob> {
        let t = modes(m);
        let mode = match ROWS[selected(m)] {
            Row::Port => return None,
            Row::Params => t.params,
            Row::KnobFx => t.knob_fx,
            Row::Fader => t.fader,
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
        change(m, dir.signum());
    }

    fn button(&self, _m: &EngineModel, b: usize, _shift: bool) -> Option<Button> {
        (b == 0).then(|| Button::new("BACK", false))
    }

    fn press(&self, m: &mut EngineModel, _b: usize, _shift: bool) {
        m.close_menu();
    }

    fn encoder(&self, _m: &EngineModel) -> Option<&'static str> {
        Some("setting")
    }

    fn turn_encoder(&self, m: &mut EngineModel, dir: i32, _shift: bool) {
        let n = ROWS.len() as i32;
        m.ui.midi_config.at = (selected(m) as i32 + dir).clamp(0, n - 1) as usize;
    }

    fn minus_plus(&self, m: &mut EngineModel, dir: i32) -> bool {
        change(m, dir);
        true
    }
}
