//! What the panel takes from MIDI input, on its own thread: aftertouch as pad pressure,
//! mapped CCs as K1-K3 and the fader through their takeover, and the master's tempo while
//! following MIDI clock. Pads themselves play straight from the driver thread.

use mpc_core::PADS;
use mpc_core::control::{CcMap, Control};
use mpc_core::expression::{
    ContactKey, ExpressionEngine, MIDI_DEVICE, PressureUpdate, VelocitySource, aftertouch,
};
use mpc_core::midi::{Held, MidiEvent, MidiMap, PadEvent, Parser};
use mpc_core::project::BpmMode;

use super::EngineModel;
use super::screen::{self, ScreenId};
use super::takeover::{self, From};
use crate::midi_link::FromMidi;

#[derive(Default)]
pub struct MidiInUi {
    pub map: MidiMap,
    pub cc: CcMap,
    parser: Parser,
    held: Held,
    expr: ExpressionEngine,
}

impl std::fmt::Debug for MidiInUi {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MidiInUi").finish_non_exhaustive()
    }
}

fn key(pad: u8) -> ContactKey {
    ContactKey {
        device: MIDI_DEVICE,
        id: u64::from(pad),
    }
}

/// Every tick: what arrived since the last.
pub fn tick(m: &mut EngineModel) {
    let mut pressure = Vec::new();
    let now = m.now;
    m.ui.midi_in.expr.tick(now, |u| pressure.push(u));
    if let Some(l) = &m.link {
        l.poll();
    }
    while let Some(msg) = m.link.as_mut().and_then(|l| l.next()) {
        match msg {
            FromMidi::Tempo(bpm) => follow_tempo(m, bpm),
            FromMidi::Bytes(bytes) => {
                let mut events = Vec::new();
                m.ui.midi_in.parser.feed(&bytes, |e| events.push(e));
                for e in events {
                    event(m, &e, &mut pressure);
                }
            }
        }
    }
    for u in pressure {
        super::pad_fx::pressure(m, u.pad % PADS, u.pressure);
    }
}

fn event(m: &mut EngineModel, e: &MidiEvent, pressure: &mut Vec<PressureUpdate>) {
    let now = m.now;
    let ui = &mut m.ui.midi_in;
    let fx = m.screen == ScreenId::PadFx;
    match ui.map.apply(&mut ui.held, e) {
        Some(PadEvent::Hit { pad, velocity }) => {
            let p = ui
                .expr
                .press(key(pad), pad as usize, velocity, VelocitySource::Midi, now);
            if fx {
                super::pad_fx::pressure(m, pad as usize % PADS, p.pressure);
                screen::get(ScreenId::PadFx).pad(m, pad as usize % PADS, velocity);
            }
            return;
        }
        Some(PadEvent::Release { pad }) => {
            ui.expr.up(key(pad));
            if fx {
                screen::get(ScreenId::PadFx).pad_up(m, pad as usize);
            }
            return;
        }
        None => {}
    }
    let (map, held, expr) = (&ui.map, &ui.held, &mut ui.expr);
    aftertouch(map, held, e, |pad, p| {
        if let Some(u) = expr.pressure(key(pad), p, now) {
            pressure.push(u);
        }
    });
    if let Some((c, to)) = m.ui.midi_in.cc.control(e) {
        match c {
            Control::Fader if m.screen == ScreenId::StepEdit => m.fader_steps(to),
            Control::Fader => takeover::move_fader(m, From::Midi, to),
            Control::K1 | Control::K2 | Control::K3 => {
                let k = match c {
                    Control::K1 => 0,
                    Control::K2 => 1,
                    _ => 2,
                };
                if !takeover::move_knob(m, From::Midi, k, to) {
                    m.say(format!("K{} does nothing on {}", k + 1, m.title()));
                }
            }
        }
    }
}

/// The master's tempo: global tempo mode while following, so the warp renders match.
fn follow_tempo(m: &mut EngineModel, bpm: f64) {
    if m.session.project.bpm_mode != BpmMode::Gbl {
        m.session.project.bpm_mode = BpmMode::Gbl;
        m.say("following MIDI clock: tempo mode set to global");
    }
    if (m.session.project.bpm - bpm).abs() >= 0.05 {
        m.set_bpm(bpm);
    }
}
