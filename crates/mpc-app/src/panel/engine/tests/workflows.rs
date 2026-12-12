//! The guide's recording workflows, a first-time user's tasks and a new user's beat, walked
//! press by press.

use mpc_core::record::RecState;

use super::record_ui::{fake, feed, wait};
use super::walk::{Walk, record_take, studio, wait_for_take};
use super::{Rig, scratch};
use crate::panel::engine::screen::ScreenId;
use crate::panel::model::{Light, TransportState};

fn state(w: &Walk) -> TransportState {
    w.r.view().transport.state
}

fn beat(w: &mut Walk, pads: &[usize]) {
    for &p in pads {
        w.hit(p).run(0.2);
    }
}

#[test]
fn quickstart() {
    let root = super::scratch("wf-quick");
    let open = crate::startup::Open::Default;
    let (r, ctl) = super::persist::start(&root, &open, false, &super::persist::LISTING);
    let mut w = Walk::new("quickstart", r);
    w.step("first-launch").at(ScreenId::Sample);
    assert!(
        !w.r.m.session.project.sequences[0].events.is_empty(),
        "demo sequences"
    );
    w.hit(0).hit(1).step("play-pads");
    w.tap("play");
    assert!(super::peak(&w.r.run(0.5)) > 0.01, "PLAY plays SEQ 1");
    w.step("play-in-sample-mode");
    w.tap("stop").run(0.05);
    w.tap("sampleselect")
        .step("sample-select")
        .at(ScreenId::Browser);
    w.turn("encoder", 1).step("browse");
    w.tap("encoder").step("load-onto-pad");
    w.tap("b1").step("back-to-sample");
    w.tap("seq").step("sequence-mode").at(ScreenId::Seq);
    w.tap("play");
    assert!(super::peak(&w.r.run(0.4)) > 0.01, "SEQ 1 plays");
    w.step("play-sequence");
    w.hit(1).run(0.05).step("queue-seq-2");
    assert_eq!(w.r.m.t().queued, Some(1));
    let a = w.r.view().pads[1].flash;
    w.run(0.3);
    let t = w.r.m.t();
    assert_ne!(
        a,
        w.r.view().pads[1].flash,
        "the queued pad blinks: now {} seq {} queued {:?}",
        w.r.m.now,
        t.sequence,
        t.queued
    );
    w.run(4.0).step("seq-2-playing");
    assert_eq!(w.r.m.t().sequence, 1);
    w.tap("stop").run(0.05).step("stop");
    w.hit(8).run(0.02).step("empty-seq-9");
    w.r.press("b1");
    w.turn("encoder", 4).step("bpm-window");
    w.r.release("b1");
    w.tap("b3").step("rec-quantize");
    let bars = w.r.m.session.project.sequences[8].bars;
    w.turn("k1", 1).step("length");
    assert!(
        w.r.m.session.project.sequences[8].bars > bars,
        "SEQ 9's length"
    );
    w.tap("seqrecord").run(0.02).step("rec-armed");
    assert_eq!(state(&w), TransportState::Armed);
    assert_eq!(w.r.view().light("seqrecord"), Light::Blink);
    w.tap("play").run(0.1).step("play-records");
    w.run(2.0);
    beat(&mut w, &[0, 2, 1]);
    w.step("recording");
    w.tap("seqrecord").run(0.05).step("rec-off-still-playing");
    assert!(w.r.m.t().playing && !w.r.m.t().recording);
    w.tap("stop").run(0.05).step("take-kept");
    assert!(!w.r.m.session.project.sequences[8].events.is_empty());
    w.shift_pad(15).step("project-page").at(ScreenId::Project);
    w.turn("encoder", 2).tap("encoder").step("new-project-asks");
    w.tap("b3").run(0.2).step("new-project");
    w.tap("samplerecord")
        .step("sample-record")
        .at(ScreenId::Record);
    let before = record_take(&mut w, &ctl, 12);
    w.step("recording-take");
    w.hit(12);
    wait_for_take(&mut w, 12, before);
    w.step("take-on-pad");
    w.tap("sample").hit(12).step("hear-take");
    w.turn("k1", 8).step("edit-start");
    w.finish();
}

#[test]
fn recording_sequences() {
    let (r, _ctl) = studio("wf-seqrec");
    let mut w = Walk::new("recording-sequences", r);
    w.tap("seq").step("sequence-mode");
    w.turn("k1", 1).step("two-bars");
    w.shift_pad(3).step("count-in");
    w.shift_tap("taptempo").step("metronome");
    w.shift_pad(9).step("rec-quantize");
    w.tap("seqrecord").run(0.02).step("armed");
    w.tap("play").run(0.3).step("counting-in");
    assert!(matches!(state(&w), TransportState::CountIn { .. }));
    w.run(2.0);
    beat(&mut w, &[0, 0, 2]);
    w.step("recording");
    w.tap("seqrecord").run(0.05).step("record-off-playing");
    w.tap("seqrecord").run(0.05).step("overdub");
    beat(&mut w, &[1, 1]);
    w.step("overdub-notes");
    w.tap("stop").run(0.05).step("stopped");
    let n = w.r.m.session.project.sequences[0].events.len();
    assert!(n >= 4, "{n}");
    w.shift_tap("minus").step("undo");
    assert!(w.r.m.session.project.sequences[0].events.len() < n);
    w.tap("sample").tap("play").run(0.1);
    w.r.press("erase");
    w.r.hit(0, 100);
    w.run(4.2);
    w.r.release("erase");
    w.step("erase-while-playing");
    w.tap("stop").run(0.05);
    w.tap("seqrecord").run(0.02);
    w.hold("erase", &[2]).step("erase-asks");
    w.tap("b3").step("erased-events");
    w.shift_tap("minus").step("undo-erase");
    w.finish();
}

#[test]
fn sample_record() {
    let (r, ctl) = studio("wf-sample");
    let mut w = Walk::new("sample-record", r);
    w.tap("samplerecord")
        .step("sample-record")
        .at(ScreenId::Record);
    w.shift_tap("sample")
        .step("input-config")
        .at(ScreenId::InputConfig);
    w.tap("back").step("back");
    w.turn("k3", 66).step("threshold");
    let before = w.r.m.kit.pads[12].sample;
    w.hit(12).run(0.05).step("armed");
    assert_eq!(w.r.m.sampling.as_ref().unwrap().state(), RecState::Armed);
    feed(&ctl, 24_000, 0.5);
    super::record_ui::wait(&mut w.r, |r| {
        r.m.sampling.as_ref().unwrap().state() == RecState::Recording
    });
    w.step("recording");
    w.tap("samplerecord");
    wait_for_take(&mut w, 12, before);
    assert_eq!(w.r.m.screen, ScreenId::Sample);
    assert_eq!(w.r.m.sel, 12, "the new sample is selected");
    w.step("take-on-pad");
    w.tap("sample").hit(12).step("hear");
    w.finish();
}

#[test]
fn resample_and_save() {
    let (r, _ctl) = studio("wf-resample");
    let mut w = Walk::new("resample-save", r);
    w.tap("seqrecord").tap("play").run(0.3);
    beat(&mut w, &[0, 1, 2]);
    w.run(1.5).tap("stop").run(0.05).step("a-sequence");
    w.shift_pad(10).step("resample-page").at(ScreenId::Resample);
    w.hit(12).step("resampled");
    assert!(w.r.m.kit.pads[12].sample.is_some(), "{}", w.r.status());
    w.tap("sample").hit(12).step("select-pad");
    w.shift_tap("sampleselect")
        .step("save-sample-name")
        .at(ScreenId::Name);
    w.tap("b3").step("sample-saved");
    let dir = w.r.m.session.dir.clone().unwrap();
    assert!(
        std::fs::read_dir(dir.join("samples")).unwrap().any(|e| e
            .unwrap()
            .file_name()
            .to_string_lossy()
            .ends_with(".wav")),
    );
    w.shift_pad(15).step("project-page").at(ScreenId::Project);
    w.row(0).step("project-saved");
    assert!(dir.join("project.json").is_file());
    w.finish();
}

#[test]
fn chop_and_layer_chops_into_one_sequence() {
    let (r, _ctl) = studio("wf-chop");
    let mut w = Walk::new("chop-layers", r);
    w.hit(0).tap("chop").step("chop").at(ScreenId::Chop);
    w.turn("k3", 2).step("eight-regions");
    w.tap("seqrecord").tap("play").run(2.1).step("recording");
    beat(&mut w, &[0, 1]);
    w.run(1.6).step("first-layer");
    beat(&mut w, &[2, 3]);
    w.run(1.6).step("second-layer");
    w.tap("stop").run(0.05).step("stopped");
    let ev = &w.r.m.session.project.sequences[0].events;
    assert!(ev.len() >= 4, "{ev:?}");
    w.finish();
}

#[test]
fn erase_copy_and_undo() {
    let (r, _ctl) = studio("wf-erase");
    let mut w = Walk::new("erase-copy-undo", r);
    w.r.press("erase");
    w.step("erase-held");
    w.r.hit(3, 100);
    w.r.release("erase");
    w.step("pad-erased-notice");
    assert!(w.r.m.kit.pads[3].sample.is_none());
    w.tap("coach").step("undone-by-notice");
    assert!(w.r.m.kit.pads[3].sample.is_some());
    w.hit(0);
    w.r.press("shift");
    w.r.press("erase");
    w.step("copy-held");
    w.r.hit(5, 100);
    w.r.release("erase");
    w.r.release("shift");
    w.step("copied");
    w.shift_tap("minus").step("copy-undone");
    w.tap("seqrecord").tap("play").run(2.1);
    beat(&mut w, &[0, 1]);
    w.tap("stop").run(0.05).step("seq-recorded");
    w.tap("seqrecord").run(0.02);
    w.hold("erase", &[1]).step("seq-erase-asks");
    w.tap("b3").step("seq-erased");
    w.shift_tap("minus").step("seq-undone");
    w.finish();
}

#[test]
fn erase_and_copy_by_taps() {
    let (r, _ctl) = studio("wf-erase-taps");
    let mut w = Walk::new("erase-copy-taps", r);
    w.tap("erase").step("erase-armed");
    assert_eq!(w.r.view().light("erase"), Light::Blink);
    w.hit(3).step("erased-by-tap");
    assert!(w.r.m.kit.pads[3].sample.is_none());
    w.tap("coach").step("undone-by-notice");
    w.shift_tap("erase").step("copy-armed");
    w.hit(0).step("copy-from-chosen");
    w.hit(5).step("copied-by-taps");
    assert_eq!(w.r.m.kit.pads[5].sample, w.r.m.kit.pads[0].sample);
    w.finish();
}

#[test]
fn apply_an_effect() {
    let (mut s, kit) = crate::session::Session::bundled().unwrap();
    s.project.bpm = 120.0;
    let mut w = Walk::new("apply-an-effect", super::Rig::with(s, kit, true));
    w.tap("padfx").step("pad-fx-stopped").at(ScreenId::PadFx);
    w.tap("play").run(0.5).step("playing");
    w.r.act(crate::panel::model::PanelAction::Pressure {
        pad: 2,
        pressure: 0.5,
    });
    let c = w.r.pad_down(2, 100);
    w.presses_add(1);
    w.run(0.1).step("holding-flanger");
    w.tap("b1");
    w.r.pad_up(2, c);
    w.run(0.1).step("flanger-latched");
    w.hit(9).tap("b1").run(0.1).step("lofi-latched");
    assert_eq!(w.r.m.ui.fx.latched.len(), 2);
    w.hit(2).tap("b1").run(0.1).step("flanger-unlatched");
    assert_eq!(w.r.m.ui.fx.latched.keys().collect::<Vec<_>>(), vec![&9]);
    w.shift_tap("knobfx")
        .step("fx-select")
        .at(ScreenId::FxSelect);
    w.hit(0).hit(1).step("knob-fx-pads-chosen");
    w.tap("sample").tap("knobfx").step("knob-fx-on");
    assert!(w.r.m.session.fx.knob_fx.on);
    w.finish();
}

fn vintage() -> i32 {
    let names = mpc_core::fx::knob::knob_fx_names();
    names.iter().position(|n| *n == "Vintage Emulator").unwrap() as i32
}

#[test]
fn resample_pads_by_hand_and_guided() {
    let (r, _ctl) = studio("wf-rspads");
    let mut w = Walk::new("resample-pads", r);
    w.tap("seqrecord").tap("play").run(2.1);
    beat(&mut w, &[0, 1, 2]);
    w.tap("stop").run(0.05).step("a-beat");
    w.tap("mute").hit(2).step("mute-others");
    w.tap("mute");
    w.shift_tap("knobfx")
        .step("fx-select")
        .at(ScreenId::FxSelect);
    w.turn("encoder", vintage())
        .tap("encoder")
        .step("vintage-emulator");
    assert_eq!(w.r.m.session.fx.knob_fx.kind, "Vintage Emulator");
    w.hit(0).hit(1).step("feeding-pads");
    w.tap("back").tap("knobfx").step("engaged");
    w.shift_pad(10).step("resample-page");
    w.hit(12).step("resampled");
    w.tap("knobfx")
        .tap("mute")
        .hit(2)
        .tap("mute")
        .step("put-back");
    let by_hand = w.total;
    w.menu("Resample pads")
        .step("guided-pads")
        .at(ScreenId::ResamplePads);
    w.hit(0).hit(1).tap("b3").step("guided-effect");
    w.turn("encoder", vintage() + 1)
        .tap("b3")
        .step("guided-destination");
    w.tap("b2").step("replace-events");
    w.hit(13).step("guided-done");
    let guided = w.finish() - by_hand;
    assert!(guided < by_hand, "guided {guided} vs by hand {by_hand}");
}

#[test]
fn first_time_user_tasks() {
    let (r, ctl) = studio("wf-first");
    let mut w = Walk::new("first-time", r);
    w.hit(3)
        .tap("sampleselect")
        .turn("encoder", 2)
        .tap("encoder");
    w.step("load-a-sample");
    w.tap("b1").step("back");
    w.turn("k1", 6).turn("k2", -6).step("trim");
    w.tap("b1").turn("k1", -4).step("pad-volume");
    w.tap("b2").turn("k1", 2).step("pad-pitch");
    w.shift_tap("knobfx")
        .step("fx-select")
        .at(ScreenId::FxSelect);
    w.turn("encoder", vintage()).tap("encoder").hit(3);
    w.step("effect-on-pad-4");
    w.tap("sample").tap("knobfx").step("effect-engaged");
    assert!(w.r.m.session.fx.knob_fx.on && w.r.m.session.fx.knob_fx.pads[3]);
    w.tap("knobfx");
    w.tap("seq").turn("k1", 1).step("two-bars");
    w.tap("seqrecord").tap("play").run(2.1);
    beat(&mut w, &[0, 2, 0, 5, 1]);
    w.run(3.0).tap("stop").run(0.05).step("two-bar-beat");
    let wrong = |w: &Walk| {
        let ev = &w.r.m.session.project.sequences[0].events;
        ev.iter().filter(|e| e.pad == 5).count()
    };
    assert_eq!(wrong(&w), 1, "one wrong note on pad 6");
    w.tap("sample").tap("play").run(0.05);
    w.presses_add(2);
    w.r.press("erase");
    let c = w.r.pad_down(5, 100);
    w.run(4.1);
    w.r.pad_up(5, c);
    w.r.release("erase");
    w.tap("stop").run(0.05).step("fix-wrong-note");
    assert_eq!(
        wrong(&w),
        0,
        "ERASE + the pad held through the loop removes it"
    );
    assert!(w.r.m.session.project.sequences[0].events.len() >= 4);
    w.tap("seq");
    w.hit(1).step("second-sequence");
    w.tap("seqrecord").tap("play").run(2.1);
    beat(&mut w, &[1, 1]);
    w.tap("stop").run(0.05).step("second-recorded");
    w.tap("help").step("menu-open").at(ScreenId::Menu);
    w.tap("help");
    w.menu("Song").step("song").at(ScreenId::Song);
    w.hit(0).tap("b3").hit(1).tap("b3").step("chained");
    w.tap("b1").tap("b2").step("export-name");
    w.tap("b3");
    w.r.finish_export();
    w.step("exported");
    w.tap("sample");
    w.shift_pad(15).row(0).step("saved");
    let _ = ctl;
    w.finish();
}

/// The six tasks a new user starts with, on one project: record a sample, trim it, record a
/// two-bar sequence in layers, fix a mistake, put an effect on and resample it in, then save,
/// start another project and open this one again.
fn coach_of(w: &Walk) -> String {
    crate::panel::engine::coach::line(&w.r.m).unwrap_or_default()
}

fn new_user_beat(w: &mut Walk, pads: &[usize]) {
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
    new_user_beat(&mut w, &[pad, 0, pad, 0]);
    w.run(1.0).step("03-first-layer");
    w.tap("stop").run(0.05);
    let first = w.r.m.session.project.sequences[0].events.len();
    assert!(first >= 4, "{first}");
    w.tap("seqrecord").tap("play").run(0.1).step("03-overdub");
    new_user_beat(&mut w, &[1, 1, 1, 5]);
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
        coach_of(&w).starts_with("No empty pad in this bank"),
        "{}",
        coach_of(&w)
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
        coach_of(&w).starts_with("Push or B3 does SAVE"),
        "{}",
        coach_of(&w)
    );
    w.row(0).step("06-saved");
    assert!(dir.join("project.json").is_file());
    let saved = w.r.m.session.project.to_json();
    w.row(2).step("06-new-asks");
    assert!(
        coach_of(&w).starts_with("Start a new project?"),
        "{}",
        coach_of(&w)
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
