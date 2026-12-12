//! A new user's tasks end to end on one project, walked press by press: record a sample,
//! trim it, record a two-bar sequence in layers, fix a mistake, put an effect on and resample
//! it in, then save, start another project and open this one again.

use super::record_ui::{fake, wait};
use super::walk::{Walk, record_take, wait_for_take};
use super::{Rig, scratch};
use crate::panel::engine::screen::ScreenId;

fn coach(w: &Walk) -> String {
    crate::panel::engine::coach::line(&w.r.m).unwrap_or_default()
}

fn beat(w: &mut Walk, pads: &[usize]) {
    for &p in pads {
        w.hit(p).run(0.25);
    }
}

#[test]
fn a_new_user_makes_a_beat_from_a_recorded_sound_and_opens_it_again() {
    let dir = scratch("wf-new-user").join("my-beat");
    let (sampling, ctl) = fake(48_000, 1);
    let mut r = Rig::project(&dir, true);
    r.m = r.m.with_sampling(sampling);
    let mut w = Walk::new("new-user", r);
    let pad = 12;

    w.step("01-start");
    w.tap("samplerecord")
        .step("01-sample-record")
        .at(ScreenId::Record);
    wait(&mut w.r, |r| {
        r.m.sampling.as_ref().unwrap().status().open.is_some()
    });
    let before = record_take(&mut w, &ctl, pad);
    w.step("01-recording");
    w.tap("samplerecord");
    wait_for_take(&mut w, pad, before);
    w.step("01-take-on-pad").at(ScreenId::Sample);
    assert_eq!(w.r.m.sel, pad);

    w.turn("k1", 4).turn("k2", -4).step("02-trimmed");
    let p = &w.r.m.session.project.pads[pad].params;
    assert!(p.start > 0.0 && p.end < 1.0, "{p:?}");
    w.hit(pad).step("02-hear-it");

    w.tap("seq").step("03-sequence-mode").at(ScreenId::Seq);
    w.turn("k1", 1).step("03-two-bars");
    assert_eq!(w.r.m.session.project.sequences[0].bars, 2);
    w.tap("seqrecord").tap("play").run(0.1).step("03-recording");
    beat(&mut w, &[pad, 0, pad, 0]);
    w.run(1.0).step("03-first-layer");
    w.tap("stop").run(0.05);
    let first = w.r.m.session.project.sequences[0].events.len();
    assert!(first >= 4, "{first}");
    w.tap("seqrecord").tap("play").run(0.1).step("03-overdub");
    beat(&mut w, &[1, 1, 1, 5]);
    w.tap("stop").run(0.05).step("03-second-layer");
    let layered = w.r.m.session.project.sequences[0].events.len();
    assert!(layered > first, "{first} -> {layered}");

    let wrong = |w: &Walk| {
        w.r.m.session.project.sequences[0]
            .events
            .iter()
            .filter(|e| e.pad == 5)
            .count()
    };
    assert_eq!(wrong(&w), 1);
    w.tap("seqrecord").run(0.02);
    w.tap("erase").step("04-erase-armed");
    w.hit(5).step("04-erase-asks");
    w.tap("b3").run(0.02).step("04-erased");
    assert_eq!(wrong(&w), 0);
    w.tap("seqrecord").run(0.02);
    w.shift_tap("minus").step("04-undo");
    assert_eq!(wrong(&w), 1, "undo brings it back");
    w.shift_tap("plus").step("04-redo");
    assert_eq!(wrong(&w), 0, "and redo takes it out again");

    w.tap("sample").hit(pad);
    w.shift_tap("knobfx")
        .step("05-fx-select")
        .at(ScreenId::FxSelect);
    w.turn("encoder", 1).tap("encoder").hit(pad);
    w.step("05-pad-feeds-effect");
    w.tap("sample").tap("knobfx").step("05-effect-on");
    assert!(w.r.m.session.fx.knob_fx.on && w.r.m.session.fx.knob_fx.pads[pad]);
    w.shift_pad(10)
        .step("05-resample-page")
        .at(ScreenId::Resample);
    w.tap("b2").step("05-resample-one-pad");
    w.hit(pad).step("05-source-chosen");
    assert!(
        coach(&w).starts_with("No empty pad in this bank"),
        "{}",
        coach(&w)
    );
    w.tap("b3").step("05-resampled-in");
    assert!(w.r.status().starts_with("RESAMPLE PAD"), "{}", w.r.status());
    assert!(!w.r.m.session.fx.knob_fx.pads[pad], "{}", w.r.status());
    w.tap("knobfx");
    w.tap("sample").hit(pad).step("05-hear-it");

    w.shift_pad(15)
        .step("06-project-page")
        .at(ScreenId::Project);
    assert!(
        coach(&w).starts_with("Push or B3 does SAVE"),
        "{}",
        coach(&w)
    );
    w.row(0).step("06-saved");
    assert!(dir.join("project.json").is_file());
    let saved = w.r.m.session.project.to_json();
    w.row(2).step("06-new-asks");
    assert!(
        coach(&w).starts_with("Start a new project?"),
        "{}",
        coach(&w)
    );
    w.tap("b3").step("06-new-project");
    assert_ne!(w.r.m.session.dir.as_deref(), Some(dir.as_path()));
    w.shift_pad(15).step("06-project-page-again");
    let i =
        w.r.m
            .ui
            .project
            .others
            .iter()
            .position(|d| *d == dir)
            .unwrap();
    w.row(3 + i).step("06-reopened");
    assert_eq!(w.r.m.session.dir.as_deref(), Some(dir.as_path()));
    assert_eq!(w.r.m.session.project.to_json(), saved);
    w.tap("seq").tap("play").run(0.5).step("06-plays");
    w.tap("stop");
    w.finish();
}
