//! Resample pads (MENU only): some pads of the current sequence onto one pad, optionally
//! through a Knob FX. It runs the device's own steps for the user, as panel actions: MUTE the
//! other pads that play in the sequence, in every bank (PAD BANK to each and back), choose the Knob FX and the pads that feed it, engage it, SHIFT+PAD 11 and the
//! destination pad, then unmute and disengage. Optionally the chosen pads' events in the
//! sequence give way to one event of the new pad (an undoable edit).

use std::collections::BTreeSet;

use mpc_core::fx::knob::knob_fx_names;
use mpc_core::project::NoteEvent;
use mpc_core::timing::ticks_per_bar;
use mpc_core::{BANKS, PADS};

use super::EngineModel;
use super::screen::{Button, Knob, PadUse, Screen, ScreenId};
use crate::panel::model::{Contact, PadLook, PanelAction, PanelModel, Tone};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Step {
    #[default]
    Pads,
    Effect,
    Dest,
}

#[derive(Debug, Default)]
pub struct ResamplePadsUi {
    pub step: Step,
    /// Pads of the current bank to keep sounding, by absolute index.
    pub pads: BTreeSet<usize>,
    /// 0: no effect; i: the Knob FX `knob_fx_names()[i - 1]`.
    pub fx: usize,
    pub replace: bool,
}

pub fn coach(m: &EngineModel) -> &'static str {
    match m.ui.resample_pads.step {
        Step::Pads => "1/3: tap the pads to keep (others muted), B3 NEXT",
        Step::Effect => "2/3: turn the encoder for an effect, B3 NEXT",
        Step::Dest => "3/3: tap the pad to record onto; B2 swaps their events",
    }
}

pub fn fx_label(m: &EngineModel) -> String {
    fx_name(m.ui.resample_pads.fx).to_string()
}

pub fn open(m: &mut EngineModel) {
    m.ui.resample_pads = ResamplePadsUi::default();
    m.set_screen(ScreenId::ResamplePads);
}

fn fx_name(i: usize) -> &'static str {
    if i == 0 {
        "no effect"
    } else {
        knob_fx_names()[i - 1]
    }
}

fn tap(control: &'static str) -> [PanelAction; 2] {
    [
        PanelAction::Press {
            control,
            contact: Contact::Mouse,
            shift: false,
        },
        PanelAction::Release {
            control,
            contact: Contact::Mouse,
        },
    ]
}

fn pad(local: usize, shift: bool) -> [PanelAction; 2] {
    [
        PanelAction::PadDown {
            pad: local,
            velocity: 100,
            contact: Contact::Mouse,
            shift,
        },
        PanelAction::PadUp {
            pad: local,
            contact: Contact::Mouse,
        },
    ]
}

/// Pads of the current sequence, in any bank, that play and are not to be resampled: muted for
/// the take.
fn others(m: &EngineModel, keep: &BTreeSet<usize>) -> Vec<usize> {
    let seq = super::seq::current(m);
    let used: BTreeSet<usize> = m.session.project.sequences[seq]
        .events
        .iter()
        .map(|e| e.pad as usize)
        .collect();
    used.into_iter()
        .filter(|p| !keep.contains(p) && !m.pad(*p).mute)
        .collect()
}

/// The device's presses for this resample, in order: what a person would do by hand.
pub fn script(
    m: &EngineModel,
    keep: &BTreeSet<usize>,
    fx: usize,
    dest_local: usize,
) -> Vec<PanelAction> {
    let mut out: Vec<PanelAction> = tap("sample").to_vec();
    let mute = others(m, keep);
    let home = m.bank;
    let mute_taps = |out: &mut Vec<PanelAction>| {
        if mute.is_empty() {
            return;
        }
        out.extend(tap("mute"));
        let mut bank = home;
        let mut go = |out: &mut Vec<PanelAction>, to: usize| {
            while bank != to {
                out.extend(tap("padbank"));
                bank = (bank + 1) % BANKS;
            }
        };
        for p in &mute {
            go(out, p / PADS);
            out.extend(pad(p % PADS, false));
        }
        go(out, home);
        out.extend(tap("mute"));
    };
    mute_taps(&mut out);
    let engage = fx > 0 && !super::fx::knob_fx_on(m);
    if fx > 0 {
        out.push(PanelAction::Press {
            control: "knobfx",
            contact: Contact::Mouse,
            shift: true,
        });
        out.push(PanelAction::Release {
            control: "knobfx",
            contact: Contact::Mouse,
        });
        let kind = &m.session.fx.knob_fx.kind;
        let now = knob_fx_names().iter().position(|n| n == kind).unwrap_or(0) as i32;
        out.push(PanelAction::Turn {
            control: "encoder",
            steps: fx as i32 - 1 - now,
            shift: false,
        });
        out.extend(tap("encoder"));
        let feeds = &m.session.fx.knob_fx.pads;
        for local in 0..PADS {
            let abs = m.bank * PADS + local;
            if feeds[abs] != keep.contains(&abs) {
                out.extend(pad(local, false));
            }
        }
        out.extend(tap("back"));
        if engage {
            out.extend(tap("knobfx"));
        }
    }
    out.extend(pad(10, true));
    out.extend(pad(dest_local, false));
    if engage {
        out.extend(tap("knobfx"));
    }
    mute_taps(&mut out);
    out
}

/// The chosen pads' events give way to one event of `dest` over the whole sequence.
fn replace_events(m: &mut EngineModel, keep: &BTreeSet<usize>, dest: usize) {
    let seq = super::seq::current(m);
    let label = m.pad_label(dest);
    m.undo_point(format!("SEQ {} events onto pad {label}", seq + 1));
    let p = &mut m.session.project;
    let len = ticks_per_bar(p.time_sig) * p.sequences[seq].bars.max(1);
    let events = &mut p.sequences[seq].events;
    events.retain(|e| !keep.contains(&(e.pad as usize)));
    events.insert(0, NoteEvent::new(0, dest as u8, 127, len));
    m.sequence_changed(seq);
}

fn perform(m: &mut EngineModel, dest_local: usize) {
    let ui = std::mem::take(&mut m.ui.resample_pads);
    let dest = m.bank * PADS + dest_local;
    let actions = script(m, &ui.pads, ui.fx, dest_local);
    m.close_menu();
    for a in actions {
        m.act(a);
    }
    if ui.replace && m.pad(dest).sample.is_some() {
        replace_events(m, &ui.pads, dest);
    }
    let pad = m.pad_label(dest);
    m.say(format!(
        "RESAMPLE PADS: {} pad(s) with {} onto {pad}{}",
        ui.pads.len(),
        fx_name(ui.fx),
        if ui.replace {
            "; their events now play the new pad"
        } else {
            ""
        }
    ));
}

pub struct ResamplePadsScreen;
pub static RESAMPLE_PADS: ResamplePadsScreen = ResamplePadsScreen;

impl Screen for ResamplePadsScreen {
    fn title(&self, m: &EngineModel) -> String {
        let seq = super::seq::current(m) + 1;
        match m.ui.resample_pads.step {
            Step::Pads => format!("RESAMPLE PADS 1/3  SEQ {seq:02}: tap the pads to keep"),
            Step::Effect => "RESAMPLE PADS 2/3  effect: turn the encoder".into(),
            Step::Dest => "RESAMPLE PADS 3/3  tap the pad to record onto".into(),
        }
    }

    fn knob(&self, m: &EngineModel, k: usize, _shift: bool) -> Option<Knob> {
        (k == 0 && m.ui.resample_pads.step == Step::Effect).then(|| {
            let n = knob_fx_names().len();
            Knob::new(
                "EFFECT",
                fx_name(m.ui.resample_pads.fx),
                m.ui.resample_pads.fx as f64 / n as f64,
            )
        })
    }

    fn turn(&self, m: &mut EngineModel, _k: usize, dir: i32, shift: bool) {
        self.turn_encoder(m, dir, shift);
    }

    fn button(&self, m: &EngineModel, b: usize, _shift: bool) -> Option<Button> {
        let ui = &m.ui.resample_pads;
        match (b, ui.step) {
            (0, Step::Pads) => Some(Button::new("CANCEL", false)),
            (0, _) => Some(Button::new("BACK", false)),
            (1, Step::Dest) => Some(Button::new("REPLACE EVENTS", ui.replace)),
            (2, Step::Pads | Step::Effect) => Some(Button::new("NEXT", false)),
            _ => None,
        }
    }

    fn press(&self, m: &mut EngineModel, b: usize, _shift: bool) {
        let ui = &mut m.ui.resample_pads;
        match (b, ui.step) {
            (0, Step::Pads) => {
                m.close_menu();
                m.say("resample pads cancelled");
            }
            (0, Step::Effect) => ui.step = Step::Pads,
            (0, Step::Dest) => ui.step = Step::Effect,
            (1, Step::Dest) => ui.replace = !ui.replace,
            (2, Step::Pads) if ui.pads.is_empty() => m.say("tap at least one pad to keep"),
            (2, Step::Pads) => ui.step = Step::Effect,
            (2, Step::Effect) => ui.step = Step::Dest,
            _ => {}
        }
    }

    fn encoder(&self, m: &EngineModel) -> Option<&'static str> {
        (m.ui.resample_pads.step == Step::Effect).then_some("effect")
    }

    fn turn_encoder(&self, m: &mut EngineModel, dir: i32, _shift: bool) {
        if m.ui.resample_pads.step != Step::Effect {
            return;
        }
        let n = knob_fx_names().len() as i32;
        let at = (m.ui.resample_pads.fx as i32 + dir).clamp(0, n) as usize;
        m.ui.resample_pads.fx = at;
        m.say(format!("effect: {}", fx_name(at)));
    }

    fn push(&self, m: &mut EngineModel, shift: bool) -> bool {
        self.press(m, 2, shift);
        true
    }

    fn pad(&self, m: &mut EngineModel, local: usize, _v: u8) -> PadUse {
        let abs = m.bank * PADS + local;
        match m.ui.resample_pads.step {
            Step::Pads => {
                let pads = &mut m.ui.resample_pads.pads;
                if !pads.remove(&abs) {
                    pads.insert(abs);
                }
                let n = pads.len();
                m.say(format!("{n} pad(s) to keep; NEXT when done"));
            }
            Step::Effect => m.say("turn the encoder or K1 for the effect, then NEXT"),
            Step::Dest => perform(m, local),
        }
        PadUse::Used
    }

    fn pad_look(&self, m: &EngineModel, local: usize) -> Option<PadLook> {
        let abs = m.bank * PADS + local;
        let chosen = m.ui.resample_pads.pads.contains(&abs);
        Some(PadLook {
            name: m.sample_name(abs).unwrap_or("").to_string(),
            color: match (chosen, m.ui.resample_pads.step) {
                (true, _) => Tone::Green,
                (false, Step::Dest) => Tone::Red,
                _ => Tone::Faint,
            },
            lit: chosen || m.ui.resample_pads.step == Step::Dest,
            flash: 0.0,
            selected: chosen,
            muted: false,
            tags: String::new(),
            level: None,
        })
    }
}
