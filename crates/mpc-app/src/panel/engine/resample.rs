//! RESAMPLE (SHIFT + PAD 11): a tapped pad gets one pass of the current sequence, as the
//! guide says. B2 PAD resamples one pad instead: tap the pad, then an empty pad to put it on
//! (or B3 / the same pad again to replace the original). The take is one full-velocity hit of
//! the pad with its effects and their tail, as `mpc_core::bounce` renders it.

use mpc_audio::Command;
use mpc_core::PADS;
use mpc_core::fx::FxCommand;

use super::EngineModel;
use super::screen::{Button, PadUse, Screen};
use crate::panel::model::{PadLook, Tone};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Step {
    /// The guide's resample of the sequence.
    #[default]
    Sequence,
    /// One pad: waiting for the pad to resample.
    Source,
    /// One pad: waiting for where to put it.
    Dest(usize),
}

#[derive(Debug, Default)]
pub struct ResampleUi {
    pub step: Step,
    /// An occupied pad tapped once on the Dest step; a second tap resamples over it.
    pub over: Option<usize>,
}

pub fn coach(m: &EngineModel) -> String {
    let seq = super::seq::current(m) + 1;
    match m.ui.resample.step {
        Step::Sequence => {
            format!("Tap the pad to put SEQ {seq} on; B2 resamples one pad; B1 cancels")
        }
        Step::Source => "Tap the pad to resample with its effects; B1 goes back".into(),
        Step::Dest(src) if !bank_has_room(m) => format!(
            "No empty pad in this bank: PAD BANK for another, tap a pad twice to replace it, or B3 replaces {}",
            m.pad_label(src)
        ),
        Step::Dest(src) => format!(
            "Tap an empty (green) pad for {}, or B3 to replace it; B1 goes back",
            m.pad_label(src)
        ),
    }
}

fn bank_has_room(m: &EngineModel) -> bool {
    (0..PADS).any(|i| m.kit.pads[m.bank * PADS + i].sample.is_none())
}

/// The display's rows for the page.
pub fn rows(m: &EngineModel) -> Vec<String> {
    let first = match m.ui.resample.step {
        Step::Sequence => format!("Seq {:02} onto a tapped pad", super::seq::current(m) + 1),
        Step::Source => "One pad, with its effects and tail".into(),
        Step::Dest(src) => format!("Pad {} onto a tapped pad", m.pad_label(src)),
    };
    let second = if m.session.writable_dir().is_some() {
        "written to samples/"
    } else {
        "needs a project folder"
    };
    vec![first, second.into()]
}

/// Effects the engine has on that the project does not keep: latched Pad FX.
fn live_fx(m: &EngineModel) -> Vec<FxCommand> {
    m.ui.fx
        .latched
        .iter()
        .map(|(&pad, &pressure)| FxCommand::PadFxLatchPad { pad, pressure })
        .collect()
}

fn resample_pad(m: &mut EngineModel, src: usize, dest: usize) {
    let (from, to) = (m.pad_label(src), m.pad_label(dest));
    let replaced = m.kit.pads[dest].sample.is_some();
    let knob = &m.session.fx.knob_fx;
    let effect = (knob.on && !knob.bypass && knob.pads[src]).then(|| knob.kind.clone());
    m.session.fx.store_in(&mut m.session.project);
    m.undo_point(format!(
        "{}{from} onto pad {to}",
        crate::transport::RESAMPLE_PAD_STEP
    ));
    let fx = live_fx(m);
    let result = crate::capture::resample_pad(&mut m.session, &mut m.kit, src, dest, &fx);
    m.kit_from_project();
    m.flush();
    match result {
        Ok(seconds) => {
            let mut note = format!("RESAMPLE PAD {from} -> {to} · {seconds:.2}s");
            if let Some(kind) = effect {
                note.push_str(&format!(" with {kind}"));
            }
            if m.session.fx.knob_fx.pads[dest] {
                m.send([Command::Fx(FxCommand::KnobFxPad {
                    pad: dest,
                    on: Some(false),
                })]);
                m.session.fx.store_in(&mut m.session.project);
                note.push_str(&format!("; {to} no longer feeds the Knob FX"));
            }
            note.push_str(if src == dest {
                " (replaced the original; SHIFT + - undoes)"
            } else if replaced {
                " (replaced what was there; SHIFT + - undoes)"
            } else {
                " (SHIFT + - undoes)"
            });
            m.ui.resample.step = Step::Sequence;
            m.sel = dest;
            m.close_menu();
            m.say(note);
        }
        Err(e) => m.say(e),
    }
}

pub struct ResampleScreen;
pub static RESAMPLE: ResampleScreen = ResampleScreen;

impl Screen for ResampleScreen {
    fn title(&self, m: &EngineModel) -> String {
        match m.ui.resample.step {
            Step::Sequence => format!("RESAMPLE  SEQ {:02}", super::seq::current(m) + 1),
            Step::Source => "RESAMPLE PAD  tap the pad".into(),
            Step::Dest(src) => format!("RESAMPLE PAD {}  tap where to", m.pad_label(src)),
        }
    }

    fn button(&self, m: &EngineModel, b: usize, _shift: bool) -> Option<Button> {
        let step = m.ui.resample.step;
        match (b, step) {
            (0, Step::Sequence) => Some(Button::new("CANCEL", false)),
            (0, _) => Some(Button::new("BACK", false)),
            (1, _) => Some(Button::new("PAD", step != Step::Sequence)),
            (2, Step::Dest(src)) => {
                Some(Button::new(format!("REPLACE {}", m.pad_label(src)), false))
            }
            _ => None,
        }
    }

    fn press(&self, m: &mut EngineModel, b: usize, _shift: bool) {
        let ui = &mut m.ui.resample;
        match (b, ui.step) {
            (0, Step::Sequence) => {
                m.close_menu();
                m.say("resample cancelled");
            }
            (0, Step::Source) | (1, Step::Source | Step::Dest(_)) => {
                ui.step = Step::Sequence;
                m.say("resample the sequence: tap a pad");
            }
            (0, Step::Dest(_)) | (1, Step::Sequence) => {
                ui.step = Step::Source;
                m.say("resample one pad: tap it");
            }
            (2, Step::Dest(src)) => resample_pad(m, src, src),
            _ => {}
        }
    }

    fn pad(&self, m: &mut EngineModel, local: usize, _v: u8) -> PadUse {
        let pad = m.bank * PADS + local;
        match m.ui.resample.step {
            Step::Sequence => {
                let index = super::seq::current(m);
                let label = m.pad_label(pad);
                m.undo_point(format!("resample SEQ {} onto pad {label}", index + 1));
                let result = crate::capture::resample(&mut m.session, &mut m.kit, index, pad);
                m.flush();
                match result {
                    Ok(note) => {
                        m.sel = pad;
                        m.close_menu();
                        m.say(note);
                    }
                    Err(e) => m.say(e),
                }
            }
            Step::Source if m.kit.pads[pad].sample.is_none() => {
                m.say(format!(
                    "pad {} is empty: tap a pad with a sample",
                    m.pad_label(pad)
                ));
            }
            Step::Dest(src)
                if pad != src
                    && m.kit.pads[pad].sample.is_some()
                    && m.ui.resample.over != Some(pad) =>
            {
                m.ui.resample.over = Some(pad);
                m.say(format!(
                    "pad {} has a sample: tap it again to replace it, or tap an empty (green) pad",
                    m.pad_label(pad)
                ));
            }
            Step::Source => {
                m.ui.resample.over = None;
                m.ui.resample.step = Step::Dest(pad);
                m.say(format!(
                    "pad {}: tap an empty pad to put it on, or B3 to replace it",
                    m.pad_label(pad)
                ));
            }
            Step::Dest(src) => {
                m.ui.resample.over = None;
                resample_pad(m, src, pad)
            }
        }
        PadUse::Used
    }

    fn pad_look(&self, m: &EngineModel, local: usize) -> Option<PadLook> {
        let pad = m.bank * PADS + local;
        let has = m.kit.pads[pad].sample.is_some();
        let (color, lit, selected) = match m.ui.resample.step {
            Step::Sequence => return None,
            Step::Source => (Tone::Blue, has, false),
            Step::Dest(src) if src == pad => (Tone::Yellow, true, true),
            Step::Dest(_) if has => (Tone::Faint, false, false),
            Step::Dest(_) => (Tone::Green, true, false),
        };
        Some(PadLook {
            name: m.sample_name(pad).unwrap_or("").to_string(),
            color,
            lit,
            flash: 0.0,
            selected,
            muted: false,
            tags: String::new(),
            level: None,
        })
    }

    fn enter(&self, m: &mut EngineModel) {
        m.ui.resample.step = Step::Sequence;
    }
}
