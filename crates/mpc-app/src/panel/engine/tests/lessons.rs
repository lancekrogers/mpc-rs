//! Every lesson walked end to end at the window by a newcomer who does what the band says,
//! with wrong presses on the way, at 1280x800 and 800x480. Afterwards the user's own project
//! and settings are as they were.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use egui::{Key, Modifiers};

use super::learner::Learner;
use super::{Rig, scratch};
use crate::machine::Machine;
use crate::panel::engine::learn::{LESSONS, OFFERED, PROGRESS};
use crate::panel::engine::screen::ScreenId;
use crate::panel::model::PanelModel;

type Script = fn(&mut Learner);

pub const SCRIPTS: [Script; 9] = [
    pads,
    first_beat,
    fix_it,
    sampling,
    trim_chop,
    pad_settings,
    effects,
    song,
    save_export,
];

fn pads(l: &mut Learner) {
    l.step_heard(|l| l.tap("pad1"));
    l.wrong(|l| l.tap("seq"), "To get back, press SAMPLE.");
    l.tap("sample");
    l.step_heard(|l| l.play(&["pad2", "pad3", "pad4"], 0.9));
    l.step_heard(|l| l.tap("play"));
    l.step(|l| l.play(&["pad1", "pad6", "pad3", "pad9"], 1.2));
    l.step(|l| l.tap("stop"));
    l.step(|l| l.tap("padbank"));
    l.step_heard(|l| l.tap("pad1"));
    l.step(|l| l.shift_tap("padbank"));
}

fn first_beat(l: &mut Learner) {
    l.step(|l| l.tap("seq"));
    l.wrong(|l| l.wheel("k2", 1), "That was K2");
    l.step(|l| l.wheel("k1", 1));
    l.step(|l| l.tap("seqrecord"));
    l.step(|l| l.tap("play"));
    l.step_heard(|l| l.play(&["pad1", "pad2", "pad1", "pad2", "pad1"], 2.0));
    l.step(|l| l.tap("seqrecord"));
    l.step(|l| l.tap("stop"));
}

fn fix_it(l: &mut Learner) {
    l.step_heard(|l| l.tap("play"));
    l.step(|l| l.tap("seqrecord"));
    l.step(|l| l.play(&["pad4", "pad4", "pad4"], 1.0));
    l.step(|l| l.tap("seqrecord"));
    l.step(|l| l.shift_tap("minus"));
    l.step(|l| {
        l.tap("erase");
        l.hold("pad3", 2.6);
    });
    l.step(|l| {
        l.tap("shift");
        l.tap("pad14");
    });
    l.wrong(|l| l.tap("b1"), "To get back, press SHIFT, then PAD 14.");
    l.shift_tap("pad14");
    l.step(|l| l.tap("b2"));
    l.step_heard(|l| l.tap("b3"));
    l.step(|l| l.tap("stop"));
}

fn sampling(l: &mut Learner) {
    if l.m().ui.learn.run.as_ref().unwrap().input {
        l.step(|l| l.tap("samplerecord"));
        l.step(|l| {
            l.tap("pad13");
            l.sing(0.5);
            l.wait(0.4);
        });
        l.step(|l| {
            l.wait(0.5);
            l.tap("pad13");
            l.sing(0.0);
        });
    } else {
        l.step(|l| l.tap("pad13"));
        l.step(|l| l.tap("sampleselect"));
        l.step(|l| l.wheel("encoder", 1));
        l.step(|l| l.tap("encoder"));
    }
    l.step_heard(|l| {
        l.tap("sample");
        l.tap("pad13");
    });
}

fn trim_chop(l: &mut Learner) {
    l.step_heard(|l| l.tap("pad13"));
    l.step(|l| l.wheel("k1", 3));
    l.step(|l| l.wheel("k2", -3));
    l.step_heard(|l| l.tap("pad13"));
    l.step(|l| l.tap("chop"));
    l.step(|l| l.wheel("k3", 2));
    l.step_heard(|l| l.play(&["pad1", "pad2", "pad3", "pad4"], 1.2));
    l.step(|l| l.tap("sample"));
}

fn pad_settings(l: &mut Learner) {
    l.step_heard(|l| l.tap("pad1"));
    l.step(|l| l.tap("b2"));
    l.step_heard(|l| {
        l.wheel("k1", 3);
        l.tap("pad1");
    });
    l.wrong(
        |l| l.tap("b3"),
        "The outlined control is the one this step needs.",
    );
    l.step(|l| {
        l.tap("b1");
        l.tap("b1");
    });
    l.step(|l| l.wheel("k1", -3));
    l.step(|l| {
        l.tap("b2");
        l.tap("b2");
    });
    l.step(|l| l.wheel("k2", 1));
    l.step(|l| l.shift_tap("chop"));
    l.step_heard(|l| l.hold("pad1", 0.4));
}

fn effects(l: &mut Learner) {
    l.step_heard(|l| l.tap("play"));
    l.step(|l| l.tap("padfx"));
    l.step(|l| l.hold("pad3", 0.5));
    l.step(|l| {
        l.tap("pad3");
        l.tap("b1");
    });
    l.step(|l| l.tap("b1"));
    l.step(|l| l.shift_tap("knobfx"));
    l.step(|l| {
        l.tap("pad1");
        l.tap("pad2");
    });
    l.step(|l| l.tap("knobfx"));
    l.step(|l| l.wheel("k1", 4));
    l.step(|l| {
        l.tap("knobfx");
        l.tap("stop");
    });
}

fn song(l: &mut Learner) {
    l.step(|l| l.shift_tap("pad12"));
    l.step(|l| {
        l.tap("pad1");
        l.tap("b3");
    });
    l.step(|l| {
        l.tap("pad2");
        l.tap("b3");
    });
    l.step_heard(|l| l.tap("play"));
    l.step(|l| l.tap("stop"));
}

fn save_export(l: &mut Learner) {
    l.step(|l| l.shift_tap("pad16"));
    l.step(|l| l.tap("b3"));
    l.step(|l| {
        if l.touch {
            l.row(2);
        } else {
            l.wheel("encoder", -2);
        }
        l.tap("b3");
    });
    l.step(|l| l.tap("b3"));
    l.step(|l| l.shift_tap("pad16"));
    l.step(|l| {
        let at = l
            .m()
            .ui
            .project
            .others
            .iter()
            .position(|d| d.ends_with("Practice"));
        l.row(3 + at.expect("the practice project is listed"));
        l.tap("b3");
    });
    l.step(|l| l.shift_tap("pad12"));
    l.step(|l| {
        l.tap("b1");
        l.tap("b2");
    });
    l.step(|l| {
        l.tap("b3");
        let mut left = 400;
        while l.m().ui.song.exported.is_none() && left > 0 {
            std::thread::sleep(std::time::Duration::from_millis(5));
            l.idle(1);
            left -= 1;
        }
    });
}

/// Every file under `dir` and its bytes.
fn files(dir: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut out = BTreeMap::new();
    let mut todo = vec![dir.to_path_buf()];
    while let Some(d) = todo.pop() {
        for e in std::fs::read_dir(&d).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                todo.push(p);
            } else {
                out.insert(
                    p.strip_prefix(dir).unwrap().to_path_buf(),
                    std::fs::read(&p).unwrap(),
                );
            }
        }
    }
    out
}

/// The settings file without the lessons' own keys.
fn settings(file: &Path) -> serde_json::Value {
    let mut v: serde_json::Value =
        serde_json::from_slice(&std::fs::read(file).unwrap_or_default()).unwrap_or_default();
    if let Some(o) = v.as_object_mut() {
        o.remove(PROGRESS);
        o.remove(OFFERED);
    }
    v
}

/// The state of the user's screens a lesson could change.
fn screens(m: &crate::panel::engine::EngineModel) -> String {
    format!(
        "{:?} {:?} {:?} {:?} {:?} {:?} {:?}",
        m.ui.record.target,
        m.ui.sample.page,
        m.ui.song.exported,
        m.ui.seq.tc_all,
        m.ui.fx.latched,
        m.ui.project.confirm_new,
        m.mute_mode
    )
}

/// The user's project, on disk and saved, with settings beside it.
fn user(name: &str) -> (Rig, PathBuf, PathBuf, PathBuf) {
    let root = scratch(name);
    let dir = root.join("My Beat");
    let mut r = Rig::project(&dir, true);
    r.m.session.save().unwrap();
    let file = root.join("settings.json");
    std::fs::write(&file, "{\"coach\": true, \"monitor\": \"auto\"}").unwrap();
    r.m = r.m.with_machine(Machine::load(&file, true));
    r.tap("seq");
    r.tap("sample");
    r.tap("b1");
    r.tap("b1");
    (r, dir, file, root.join("practice"))
}

fn walk(size: [f32; 2], lessons: &[usize], touch: bool, name: &str) -> Learner {
    let (r, dir, file, practice) = user(name);
    let before = files(&dir);
    let mut l = Learner::new(r, size, practice);
    let first = l.band();
    assert_eq!(
        first.title, "New here?",
        "the first launch offers the lessons"
    );
    l.tap("learn3");
    assert!(l.m().view().learn.band.is_none());
    l.touch = touch;
    l.wait(0.7);
    let shown = settings(&file);
    let before_screens = screens(l.m());
    for &i in lessons {
        let screen = l.m().screen;
        l.open(i);
        let n = l.m().ui.learn.run.as_ref().unwrap().steps.len();
        let seen = l.steps_seen;
        SCRIPTS[i](&mut l);
        assert_eq!(l.steps_seen - seen, n, "lesson {} has {n} steps", i + 1);
        l.finish(i);
        assert_eq!(l.m().session.dir.as_deref(), Some(dir.as_path()));
        assert_eq!(
            l.m().screen,
            screen,
            "lesson {} left the user where they were",
            i + 1
        );
        l.wait(0.6);
        assert_eq!(
            screens(l.m()),
            before_screens,
            "lesson {} left its screens",
            i + 1
        );
    }
    l.write_lines();
    l.m_mut().closing();
    assert_eq!(files(&dir), before, "the user's project is as it was");
    assert_eq!(
        settings(&file),
        shown,
        "the user's settings are as they were"
    );
    let kept: serde_json::Value = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
    for &i in lessons {
        assert!(
            kept[PROGRESS]
                .as_array()
                .unwrap()
                .iter()
                .any(|v| v == LESSONS[i].id),
            "lesson {} is kept as done",
            i + 1
        );
    }
    l
}

#[test]
fn every_lesson_walks_through_at_the_hardware_size() {
    let l = walk(
        [1280.0, 800.0],
        &[0, 1, 2, 3, 4, 5, 6, 7, 8],
        false,
        "learn-wide",
    );
    assert!(l.wrong_notes.len() >= 3, "{:?}", l.wrong_notes);
}

#[test]
fn every_lesson_walks_through_on_the_small_screen_by_touch() {
    walk(
        [800.0, 480.0],
        &[0, 1, 2, 3, 4, 5, 6, 7, 8],
        true,
        "learn-small",
    );
}

#[test]
fn the_sound_lesson_records_from_an_input_when_there_is_one() {
    let (mut r, dir, _file, practice) = user("learn-input");
    let before = files(&dir);
    let (input, ctl) = super::record_ui::fake(48_000, 1);
    r.m = r.m.with_sampling(input);
    let mut l = Learner::new(r, [1280.0, 800.0], practice);
    l.input = Some((ctl, 0.0));
    l.tap("learn3");
    let before_screens = screens(l.m());
    l.open(3);
    assert!(l.m().ui.learn.run.as_ref().unwrap().input);
    let n = l.m().ui.learn.run.as_ref().unwrap().steps.len();
    sampling(&mut l);
    assert_eq!(l.steps_seen, n);
    l.finish(3);
    assert_eq!(screens(l.m()), before_screens);
    l.m_mut().closing();
    assert_eq!(files(&dir), before);
}

#[test]
fn back_skip_and_quit_work_and_quit_restores_the_project_mid_lesson() {
    let (r, dir, _file, practice) = user("learn-quit");
    let before = files(&dir);
    let mut l = Learner::new(r, [1280.0, 800.0], practice);
    l.tap("learn3");
    l.key(Key::G, Modifiers::CTRL);
    assert_eq!(l.m().screen, ScreenId::Lessons);
    l.row(1);
    l.step(|l| l.tap("seq"));
    assert_eq!(l.run().unwrap().1, 1);
    l.tap("learn1");
    assert_eq!(l.run().unwrap().1, 0, "BACK goes a step back");
    l.idle(3);
    assert_eq!(
        l.run().unwrap().1,
        0,
        "a step entered by BACK waits to be done again"
    );
    l.step(|l| l.tap("seq"));
    assert_eq!(l.run().unwrap().1, 1, "pressing its control again does it");
    l.tap("learn2");
    assert_eq!(l.run().unwrap().1, 2, "SKIP STEP skips");
    l.tap("seqrecord");
    l.tap("play");
    l.play(&["pad1", "pad2"], 0.6);
    l.tap("learn3");
    assert!(l.run().is_none());
    assert_eq!(l.m().session.dir.as_deref(), Some(dir.as_path()));
    assert!(!l.m().t().playing && !l.m().t().recording);
    l.m_mut().closing();
    assert_eq!(files(&dir), before);
}

#[test]
fn what_is_this_explains_the_next_control_instead_of_using_it() {
    let (r, _dir, _file, practice) = user("learn-explain");
    let mut l = Learner::new(r, [800.0, 480.0], practice);
    l.shot("offer");
    l.tap("learn3");
    l.tap("explain");
    assert!(l.m().view().learn.armed);
    l.tap("play");
    assert!(!l.m().t().playing, "PLAY was explained, not pressed");
    let card = l.m().view().learn.card.expect("a card shows");
    assert_eq!(card.title, "PLAY");
    assert!(card.lines[1].contains("CONTINUE"), "{card:?}");
    assert!(card.lines[2].contains("Record a first beat"), "{card:?}");
    l.shot("explain");
    l.tap("display");
    assert!(l.m().view().learn.card.is_none());
    l.key(Key::Backslash, Modifiers::NONE);
    l.tap("pad5");
    let card = l.m().view().learn.card.expect("a card shows");
    assert!(card.lines[1].contains("After SHIFT"), "{card:?}");
    l.tap("pad5");
    assert!(l.m().view().learn.card.is_none());
    l.tap("explain");
    l.key(Key::Escape, Modifiers::NONE);
    let v = l.m().view();
    assert!(
        !v.learn.armed && v.learn.card.is_none(),
        "a key with no control cancels"
    );
}
