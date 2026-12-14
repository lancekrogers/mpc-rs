//! The learning layer, added around the device's controls. Lessons walk a newcomer through
//! the panel one plain sentence at a time on a practice project: each step outlines the
//! controls it needs and is done when the app's state shows the user did it. "What is this?"
//! explains the next control touched instead of using it.

mod check;
pub mod explain;
mod lessons;
mod lessons_more;
pub mod list;
pub mod practice;

use std::collections::BTreeSet;
use std::path::PathBuf;

use check::{Check, Hit, Mark};
pub use lessons::{LESSONS, Lesson, Needs, Step};

use super::EngineModel;
use super::screen::ScreenId;
use crate::panel::model::{Band, Card, ControlId, Learn, PanelAction};
use crate::panel::table::{by_id, pad_binding};

/// Seconds a finished step's "what just happened" shows before the next step begins.
pub const CONFIRM: f64 = 2.4;
/// Seconds of one pulse of the outline.
const PULSE: f64 = 1.2;
/// Controls that are never a wrong press: they only change what the next press does.
const NEUTRAL: [ControlId; 7] = [
    "shift",
    "learn1",
    "learn2",
    "learn3",
    "explain",
    "guide",
    "mainvolume",
];

#[derive(Default)]
pub struct LearnUi {
    pub run: Option<Run>,
    stash: Option<Box<practice::Stash>>,
    /// The first launch offers the lessons in the band.
    pub offer: bool,
    /// "What is this?" waits for a control.
    pub armed: bool,
    pub card: Option<Card>,
    /// The lessons finished, by id; kept in the settings file.
    pub done: BTreeSet<String>,
    /// The folder practice projects go in; None uses the system's temp folder.
    pub practice: Option<PathBuf>,
    /// The lesson list's highlight.
    pub at: usize,
}

impl std::fmt::Debug for LearnUi {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LearnUi")
            .field(
                "lesson",
                &self.run.as_ref().map(|r| (r.lesson, r.at, r.phase)),
            )
            .field("armed", &self.armed)
            .field("done", &self.done)
            .finish()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Phase {
    Doing,
    /// Done; the next step begins at this time.
    Done(f64),
    /// Every step done.
    Finished,
}

pub struct Run {
    pub lesson: usize,
    /// The lesson's steps for this run (with or without an input device).
    pub steps: Vec<usize>,
    pub at: usize,
    pub phase: Phase,
    mark: Mark,
    /// What the last press did when it was not the step's, and how to get back.
    pub note: String,
    hits: Vec<Hit>,
    used: Vec<ControlId>,
    /// Steps for an input device are in use.
    pub input: bool,
    /// False while a step entered by BACK already passes: it waits to fail once, or for a
    /// press of one of its controls.
    ready: bool,
    /// A press that was not the step's, and the page it was made on, for the note.
    pending: Option<ControlId>,
    home: ScreenId,
}

impl Run {
    pub fn lesson(&self) -> &'static Lesson {
        LESSONS[self.lesson]
    }

    pub fn step(&self) -> &'static Step {
        &self.lesson().steps[self.steps[self.at]]
    }
}

/// Settings keys: the lessons done, and whether the first launch offered them.
pub const PROGRESS: &str = "lessonsDone";
pub const OFFERED: &str = "lessonsOffered";

pub fn active(m: &EngineModel) -> bool {
    practice::active(m)
}

fn has_input(m: &EngineModel) -> bool {
    m.sampling.as_ref().is_some_and(|s| s.selected().is_some())
}

fn pick(lesson: &Lesson, input: bool) -> Vec<usize> {
    let want = if input { Needs::Input } else { Needs::NoInput };
    (0..lesson.steps.len())
        .filter(|&i| matches!(lesson.steps[i].needs, Needs::Any) || lesson.steps[i].needs == want)
        .collect()
}

/// Lesson `i` from its first step, on a fresh practice project.
pub fn start(m: &mut EngineModel, i: usize) {
    let Some(lesson) = LESSONS.get(i).copied() else {
        return;
    };
    let ui = &mut m.ui.learn;
    ui.offer = false;
    ui.armed = false;
    ui.card = None;
    ui.run = None;
    if let Err(e) = practice::open(m, lesson.setup) {
        practice::close(m);
        m.say(format!("the lesson could not start: {e}"));
        return;
    }
    let input = has_input(m);
    m.ui.learn.run = Some(Run {
        lesson: i,
        steps: pick(lesson, input),
        at: 0,
        phase: Phase::Doing,
        mark: Mark::take(m),
        note: String::new(),
        hits: Vec::new(),
        used: Vec::new(),
        input,
        ready: true,
        pending: None,
        home: m.screen,
    });
    enter(m, 0, false);
    m.say("practice project open for the lesson; your own project waits, unchanged");
}

fn passes(m: &EngineModel) -> bool {
    let Some(run) = m.ui.learn.run.as_ref() else {
        return false;
    };
    let c = Check {
        m,
        mark: &run.mark,
        hits: &run.hits,
        used: &run.used,
    };
    (run.step().done)(&c)
}

fn enter(m: &mut EngineModel, at: usize, back: bool) {
    let mark = Mark::take(m);
    let screen = m.screen;
    let Some(run) = m.ui.learn.run.as_mut() else {
        return;
    };
    run.at = at.min(run.steps.len().saturating_sub(1));
    run.mark = mark;
    run.phase = Phase::Doing;
    run.note.clear();
    run.hits.clear();
    run.used.clear();
    run.pending = None;
    run.home = screen;
    run.ready = true;
    let pads = run
        .step()
        .controls
        .iter()
        .any(|c| c.starts_with("pad") && c != &"padfx" && c != &"padbank");
    if pads && super::big::shown(m) {
        m.ui.big.hidden = true;
    }
    if back {
        let ok = passes(m);
        if let Some(run) = m.ui.learn.run.as_mut() {
            run.ready = !ok;
        }
    }
}

/// The lesson ends and the user's own project comes back.
pub fn quit(m: &mut EngineModel) {
    let was = m.ui.learn.run.take().is_some();
    practice::close(m);
    if was {
        m.say("lesson closed: your own project is back, as it was");
    }
}

fn next(m: &mut EngineModel) {
    let Some(run) = m.ui.learn.run.as_mut() else {
        return;
    };
    if run.at + 1 < run.steps.len() {
        let at = run.at + 1;
        enter(m, at, false);
    } else {
        run.phase = Phase::Finished;
        let id = run.lesson().id.to_string();
        m.ui.learn.done.insert(id);
    }
}

/// The input could not be used after all: the lesson goes on with a bundled sound.
fn input_failed(m: &EngineModel) -> bool {
    m.screen == ScreenId::Record && m.ui.record.notice.is_some()
}

/// Once a frame: the step's test, the pause after a finished step, the move to the next.
pub fn tick(m: &mut EngineModel) {
    let Some(run) = m.ui.learn.run.as_ref() else {
        return;
    };
    if run.input && run.phase == Phase::Doing && run.step().needs == Needs::Input && input_failed(m)
    {
        let lesson = run.lesson();
        if let Some(run) = m.ui.learn.run.as_mut() {
            run.input = false;
            run.steps = pick(lesson, false);
        }
        m.set_screen(ScreenId::Sample);
        enter(m, 0, false);
        if let Some(run) = m.ui.learn.run.as_mut() {
            run.note =
                "The input could not record, so this lesson uses a sound that comes with the app."
                    .into();
        }
        return;
    }
    let now = m.now;
    match run.phase {
        Phase::Doing => {
            let ok = passes(m);
            let Some(run) = m.ui.learn.run.as_mut() else {
                return;
            };
            if !run.ready {
                run.ready = !ok;
            } else if ok {
                run.phase = Phase::Done(now + CONFIRM);
                run.note.clear();
            }
        }
        Phase::Done(until) if now >= until => next(m),
        _ => {}
    }
}

/// Something on the panel moves: the outline pulses or a step waits to move on.
pub fn busy(m: &EngineModel) -> bool {
    m.ui.learn.run.is_some() || m.ui.learn.armed
}

/// The learning layer's own controls: the band's buttons, "?" and the lessons key.
pub fn press(m: &mut EngineModel, id: ControlId) -> bool {
    match id {
        "explain" => {
            let ui = &mut m.ui.learn;
            if ui.card.take().is_some() {
                ui.armed = false;
            } else {
                ui.armed = !ui.armed;
            }
            let armed = ui.armed;
            m.say(if armed {
                "What is this? Tap any control to see what it does; ? again cancels"
            } else {
                "What is this? off"
            });
        }
        "guide" => list::open(m),
        "learn1" => button(m, 0),
        "learn2" => button(m, 1),
        "learn3" => button(m, 2),
        _ => return false,
    }
    true
}

fn button(m: &mut EngineModel, b: usize) {
    if m.ui.learn.offer {
        m.ui.learn.offer = false;
        match b {
            0 => start(m, 0),
            1 => list::open(m),
            _ => m.say("the lessons are in MENU (Learn) whenever you want them"),
        }
        return;
    }
    let Some(run) = m.ui.learn.run.as_ref() else {
        return;
    };
    let (phase, at, lesson) = (run.phase, run.at, run.lesson);
    match (phase, b) {
        (Phase::Finished, 0) if lesson + 1 < LESSONS.len() => start(m, lesson + 1),
        (Phase::Finished, 1) => {
            quit(m);
            list::open(m);
        }
        (Phase::Finished, _) => quit(m),
        (Phase::Done(_), 0) => enter(m, at, true),
        (_, 0) if at > 0 => enter(m, at - 1, true),
        (_, 0) => {}
        (_, 1) => next(m),
        _ => quit(m),
    }
}

/// Before an action reaches the panel: "What is this?" takes it, an open explanation closes,
/// and a lesson notes what was hit and used.
pub fn before(m: &mut EngineModel, a: &PanelAction) -> bool {
    if let PanelAction::Explain(id) = a {
        m.ui.learn.armed = false;
        m.ui.learn.card = Some(explain::card(id));
        m.say(format!("What is this? {}", explain::name(id)));
        return true;
    }
    let explain = matches!(
        a,
        PanelAction::Press {
            control: "explain",
            ..
        }
    );
    let quiet = matches!(
        a,
        PanelAction::Release { .. } | PanelAction::PadUp { .. } | PanelAction::Pressure { .. }
    );
    if !explain && !quiet {
        m.ui.learn.card = None;
    }
    let id = match a {
        PanelAction::PadDown { pad, .. } => pad_binding(*pad).id,
        PanelAction::Press { control, .. }
        | PanelAction::Turn { control, .. }
        | PanelAction::Set { control, .. }
        | PanelAction::Dead { control, .. } => control,
        PanelAction::Row(_) => "display",
        _ => return false,
    };
    let recording = m.t().recording;
    let abs = match a {
        PanelAction::PadDown { pad, .. } => Some(m.bank * mpc_core::PADS + pad),
        _ => None,
    };
    let Some(run) = m.ui.learn.run.as_mut() else {
        return false;
    };
    if let Some(pad) = abs {
        run.hits.push(Hit { pad, recording });
    }
    run.used.push(id);
    if run.phase != Phase::Doing || NEUTRAL.contains(&id) {
        return false;
    }
    let step = run.step();
    let wanted = step.controls.contains(&id)
        || id == "display" && step.controls.contains(&"encoder")
        || id.starts_with("pad") && step.controls.len() == 16;
    if wanted {
        run.note.clear();
        run.ready = true;
    } else {
        run.pending = Some(id);
    }
    false
}

/// After an action: a press that was not the step's says what it did and how to get back.
pub fn after(m: &mut EngineModel) {
    let Some(run) = m.ui.learn.run.as_mut() else {
        return;
    };
    let Some(id) = run.pending.take() else {
        return;
    };
    let home = run.home;
    let lost = run.note.contains("To get back");
    let note = if lost && m.screen == home {
        "Back where this step began.".to_string()
    } else {
        wrong_note(m, id, home)
    };
    if let Some(run) = m.ui.learn.run.as_mut() {
        run.note = note;
    }
}

fn label(id: &str) -> String {
    match id {
        "display" => "the screen".into(),
        _ => by_id(id).map_or(id.to_uppercase(), |b| {
            crate::panel::controls::cap_label(id, b.label).to_string()
        }),
    }
}

/// How to get back to `home`, the page the step began on.
fn route(home: ScreenId) -> &'static str {
    match home {
        ScreenId::Sample => "SAMPLE",
        ScreenId::Seq => "SEQ",
        ScreenId::PadFx => "PAD FX",
        ScreenId::Chop => "CHOP",
        ScreenId::Record => "SAMPLE REC",
        ScreenId::Browser => "SAMPLE SEL",
        ScreenId::Song => "SHIFT, then PAD 12",
        ScreenId::Project => "SHIFT, then PAD 16",
        ScreenId::TimeCorrect => "SHIFT, then PAD 14",
        ScreenId::FxSelect => "SHIFT, then KNOB FX",
        _ => "SAMPLE",
    }
}

fn wrong_note(m: &EngineModel, id: ControlId, home: ScreenId) -> String {
    let what = label(id);
    let did = m.session.message.trim();
    let did: String = did.chars().take(64).collect();
    let back = if m.mute_mode && id == "mute" {
        "Press MUTE again to leave mute mode.".to_string()
    } else if m.note_repeat && id == "noterepeat" {
        "Press NOTE REPEAT again to turn it off.".into()
    } else if id == "erase" && super::latch::armed(m).is_some() {
        "Press ERASE again to cancel it.".into()
    } else if m.screen == ScreenId::Menu {
        "Press MENU again (or Esc) to close it.".into()
    } else if m.screen != home {
        format!("To get back, press {}.", route(home))
    } else {
        "The outlined control is the one this step needs.".into()
    };
    if did.is_empty() {
        format!("That was {what}. {back}")
    } else {
        format!("That was {what} ({did}). {back}")
    }
}

/// What the panel draws for the learning layer now.
pub fn view(m: &EngineModel) -> Learn {
    let ui = &m.ui.learn;
    let mut l = Learn {
        armed: ui.armed,
        card: ui.card.clone(),
        pulse: ((m.now * std::f64::consts::TAU / PULSE).sin() * 0.5 + 0.5) as f32,
        ..Learn::default()
    };
    if ui.offer {
        l.band = Some(Band {
            title: "New here?".into(),
            text: "Nine short lessons, about two minutes each, show you the controls on a practice project."
                .into(),
            buttons: ["START".into(), "ALL LESSONS".into(), "NOT NOW".into()],
            ..Band::default()
        });
    }
    let Some(run) = &ui.run else {
        return l;
    };
    let lesson = run.lesson();
    let n = run.lesson + 1;
    let total = LESSONS.len();
    let step = run.step();
    let title = |tail: String| format!("Lesson {n} of {total}: {}  ·  {tail}", lesson.name);
    let back = if run.at > 0 || matches!(run.phase, Phase::Done(_)) {
        "BACK"
    } else {
        ""
    };
    l.band = Some(match run.phase {
        Phase::Doing => {
            l.highlight = step.controls.to_vec();
            Band {
                title: title(format!("step {} of {}", run.at + 1, run.steps.len())),
                text: step.say.into(),
                note: run.note.clone(),
                done: false,
                buttons: [back.into(), "SKIP STEP".into(), "QUIT LESSON".into()],
            }
        }
        Phase::Done(_) => Band {
            title: title(format!("step {} of {}", run.at + 1, run.steps.len())),
            text: format!("Done. {}", step.then),
            note: String::new(),
            done: true,
            buttons: [back.into(), "NEXT STEP".into(), "QUIT LESSON".into()],
        },
        Phase::Finished => Band {
            title: title("lesson done".into()),
            text: lesson.end.into(),
            note: String::new(),
            done: true,
            buttons: [
                if n < total { "NEXT LESSON" } else { "" }.into(),
                "ALL LESSONS".into(),
                "DONE".into(),
            ],
        },
    });
    l
}

/// The progress and the first launch's offer, from the settings file.
pub fn restore(m: &mut EngineModel) {
    let done = m
        .machine
        .get(PROGRESS)
        .and_then(|v| v.as_array().cloned())
        .unwrap_or_default();
    m.ui.learn.done = done
        .iter()
        .filter_map(|v| v.as_str().map(str::to_string))
        .collect();
    if m.machine.writes() && m.machine.get(OFFERED).is_none() {
        m.ui.learn.offer = true;
        m.machine.set(OFFERED, Some(true.into()));
    }
}

/// The progress into the settings file.
pub fn keep(m: &mut EngineModel) {
    let done: Vec<serde_json::Value> = m.ui.learn.done.iter().map(|s| s.as_str().into()).collect();
    if !done.is_empty() || m.machine.get(PROGRESS).is_some() {
        m.machine.set(PROGRESS, Some(done.into()));
    }
}
