//! Step Edit (SHIFT+SEQ): the ENCODER steps through the sequence at Q, -/+ or a pad pick an
//! event on the step, the fader nudges its timing, K3 sets its velocity, B3 erases it. K1
//! length, K2 Q, SHIFT+K2 time signature and B1 held for BPM work as in Sequence Mode. ERASE +
//! pad erases the pad's events after B3 Do It (B1 cancels).

use mpc_audio::Command;
use mpc_core::PADS;
use mpc_core::seqtools::{events_at_step, nudge, remove_event, set_velocity, step_count};
use mpc_core::timing::ticks_per_bar;

use super::EngineModel;
use super::screen::{Button, Knob, PadUse, Screen};
use super::seq::{SEQ, current};
use crate::panel::data::{Grid, ScreenData};
use crate::panel::model::{Line, Span, Tone};

/// Ticks one fader detent moves an event.
const NUDGE: i64 = 10;

#[derive(Debug, Default)]
pub struct StepUi {
    pub step: u32,
    /// Which of the step's events is picked.
    pub pick: usize,
    /// ERASE + pad waiting for B3.
    pub erase_pad: Option<u8>,
}

fn events(m: &EngineModel) -> Vec<usize> {
    let p = &m.session.project;
    events_at_step(&p.sequences[current(m)], m.ui.step.step, p.q)
}

fn picked(m: &EngineModel) -> Option<usize> {
    let ev = events(m);
    ev.get(m.ui.step.pick.min(ev.len().saturating_sub(1)))
        .copied()
}

fn steps(m: &EngineModel) -> u32 {
    let p = &m.session.project;
    step_count(&p.sequences[current(m)], p.q, p.time_sig)
}

fn edit(
    m: &mut EngineModel,
    f: impl FnOnce(&mpc_core::project::Sequence) -> mpc_core::project::Sequence,
) {
    let i = current(m);
    let next = f(&m.session.project.sequences[i]);
    if next == m.session.project.sequences[i] {
        return;
    }
    m.undo_point();
    m.session.project.sequences[i] = next;
    m.sequence_changed(i);
}

fn locate(m: &mut EngineModel) {
    let tick = (m.ui.step.step * m.session.project.q.ticks()) as f64;
    m.send([Command::Locate {
        tick: Some(tick),
        delta: None,
    }]);
}

fn describe(m: &EngineModel, index: usize) -> String {
    let p = &m.session.project;
    let e = &p.sequences[current(m)].events[index];
    let base = m.ui.step.step * p.q.ticks();
    format!(
        "{} {:<10} vel {:>3}  {:+}",
        m.pad_label(e.pad as usize),
        m.sample_name(e.pad as usize).unwrap_or(""),
        e.vel,
        e.tick as i64 - base as i64
    )
}

/// ERASE held + pad in Step Edit: asks before the pad's events go.
pub fn erase_pad_events(m: &mut EngineModel, pad: usize) {
    m.ui.step.erase_pad = Some(pad as u8);
    m.say(format!(
        "erase every {} event in SEQ {}? B3 Do It, B1 Cancel",
        m.pad_label(pad),
        current(m) + 1
    ));
}

pub struct StepScreen;
pub static STEP_EDIT: StepScreen = StepScreen;

impl Screen for StepScreen {
    fn title(&self, m: &EngineModel) -> String {
        format!(
            "STEP EDIT  SEQ {:02}  STEP {:03}/{:03}",
            current(m) + 1,
            m.ui.step.step + 1,
            steps(m)
        )
    }

    fn body(&self, m: &EngineModel, out: &mut Vec<Line>) {
        if let Some(pad) = m.ui.step.erase_pad {
            out.push(Line::default());
            out.push(Line::plain(format!(
                "  erase every {} event?",
                m.pad_label(pad as usize)
            )));
            out.push(Line::plain("  B3 Do It   B1 Cancel"));
            return;
        }
        let p = &m.session.project;
        let tick = m.ui.step.step * p.q.ticks();
        let tpb = ticks_per_bar(p.time_sig);
        let beat = tpb / p.time_sig[0].max(1);
        out.push(Line(vec![
            Span::new(
                format!(
                    "{:03}.{:02}.{:03}  Q {}",
                    tick / tpb + 1,
                    tick % tpb / beat.max(1) + 1,
                    tick % beat.max(1),
                    p.q.name()
                ),
                Tone::Cyan,
            )
            .bold(),
        ]));
        let ev = events(m);
        if ev.is_empty() {
            out.push(Line(vec![Span::new(
                "  no events on this step",
                Tone::Faint,
            )]));
        }
        let pick = picked(m);
        for &i in ev.iter().take(7) {
            let span = Span::new(super::view::fit(&describe(m, i), 40), Tone::Text);
            out.push(Line(vec![if Some(i) == pick {
                span.on(Tone::Cyan)
            } else {
                span
            }]));
        }
        out.push(Line(vec![Span::new(
            "fader nudges, K3 velocity, B3 erases the event",
            Tone::Faint,
        )]));
    }

    fn knob(&self, m: &EngineModel, k: usize, shift: bool) -> Option<Knob> {
        match (k, shift) {
            (2, false) => {
                let i = picked(m)?;
                let v = m.session.project.sequences[current(m)].events[i].vel;
                Some(Knob::new("VELOCITY", v.to_string(), v as f64 / 127.0))
            }
            (2, true) => None,
            _ => SEQ.knob(m, k, shift),
        }
    }

    fn turn(&self, m: &mut EngineModel, k: usize, dir: i32, shift: bool) {
        if k != 2 {
            SEQ.turn(m, k, dir, shift);
            return;
        }
        let Some(i) = picked(m) else {
            m.say("no event on this step");
            return;
        };
        let vel = m.session.project.sequences[current(m)].events[i].vel as i64 + dir as i64;
        edit(m, |s| set_velocity(s, i, vel));
        m.say(format!("velocity {}", vel.clamp(1, 127)));
    }

    fn button(&self, m: &EngineModel, b: usize, shift: bool) -> Option<Button> {
        if m.ui.step.erase_pad.is_some() {
            return match b {
                0 => Some(Button::new("CANCEL", false)),
                2 => Some(Button::new("DO IT", true)),
                _ => None,
            };
        }
        match b {
            0 => SEQ.button(m, 0, shift),
            2 => Some(Button::new("ERASE EVENT", false)),
            _ => None,
        }
    }

    fn press(&self, m: &mut EngineModel, b: usize, shift: bool) {
        if let Some(pad) = m.ui.step.erase_pad {
            m.ui.step.erase_pad = None;
            if b == 2 {
                edit(m, |s| mpc_core::seqedit::erase_pad(s, pad));
                m.say(format!("{} events erased", m.pad_label(pad as usize)));
            } else {
                m.say("erase cancelled");
            }
            return;
        }
        match b {
            0 => SEQ.press(m, 0, shift),
            _ => match picked(m) {
                Some(i) => {
                    let what = describe(m, i);
                    edit(m, |s| remove_event(s, i));
                    m.say(format!("erased {what}"));
                }
                None => m.say("no event on this step"),
            },
        }
    }

    fn release(&self, m: &mut EngineModel, b: usize) {
        SEQ.release(m, b);
    }

    fn encoder(&self, m: &EngineModel) -> Option<&'static str> {
        Some(if m.ui.seq.bpm_window { "BPM" } else { "step" })
    }

    fn turn_encoder(&self, m: &mut EngineModel, dir: i32, shift: bool) {
        if m.ui.seq.bpm_window {
            SEQ.turn_encoder(m, dir, shift);
            return;
        }
        let n = steps(m) as i64;
        m.ui.step.step = (m.ui.step.step as i64 + dir as i64).rem_euclid(n) as u32;
        m.ui.step.pick = 0;
        locate(m);
    }

    fn push(&self, m: &mut EngineModel, shift: bool) -> bool {
        SEQ.push(m, shift)
    }

    fn minus_plus(&self, m: &mut EngineModel, dir: i32) -> bool {
        let n = events(m).len();
        if n == 0 {
            m.say("no events on this step");
        } else {
            m.ui.step.pick = (m.ui.step.pick as i32 + dir).clamp(0, n as i32 - 1) as usize;
        }
        true
    }

    fn pad(&self, m: &mut EngineModel, local: usize, _v: u8) -> PadUse {
        let pad = (m.bank * PADS + local) as u8;
        let seq = &m.session.project.sequences[current(m)];
        if let Some(at) = events(m).iter().position(|&i| seq.events[i].pad == pad) {
            m.ui.step.pick = at;
        }
        PadUse::Play
    }

    fn fader(&self, m: &mut EngineModel, dir: i32) -> bool {
        let Some(i) = picked(m) else {
            m.say("no event on this step");
            return true;
        };
        let sig = m.session.project.time_sig;
        let seq = m.session.project.sequences[current(m)].clone();
        let (next, at) = nudge(&seq, i, dir as i64 * NUDGE, sig);
        let tick = next.events[at].tick;
        edit(m, |_| next);
        let q = m.session.project.q.ticks();
        m.ui.step.step = tick / q;
        m.ui.step.pick = events(m).iter().position(|&x| x == at).unwrap_or(0);
        m.say(format!("event at tick {tick}"));
        true
    }

    fn data(&self, m: &EngineModel) -> ScreenData {
        let mut grid = super::seq::lanes(m, current(m), steps(m).min(64) as usize, 16);
        grid.cursor = Some(m.ui.step.step as usize);
        ScreenData {
            page: format!("STEP {}", m.ui.step.step + 1),
            grid: Some(Grid { ..grid }),
            ..ScreenData::default()
        }
    }

    fn enter(&self, m: &mut EngineModel) {
        m.ui.step = StepUi::default();
        locate(m);
    }

    fn leave(&self, m: &mut EngineModel) {
        SEQ.leave(m);
    }
}
