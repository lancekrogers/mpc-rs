//! The Chop screen's slice edge, zoom and chop-type controls and Manual chopping.

use mpc_core::chop::rechop;
use mpc_core::project::ChopType;

use super::Rig;
use crate::panel::engine::screen::ScreenId;
use crate::panel::gfx;
use crate::panel::model::PanelAction;

fn chopping() -> Rig {
    let mut r = Rig::bundled();
    r.hit(0, 100);
    r.tap("chop");
    assert_eq!(r.m.screen, ScreenId::Chop);
    r
}

/// Manual chopping from one slice: Manual is the last type, then ERASE + a pad removes slices.
fn manual_from_one_slice(r: &mut Rig) {
    r.turn("k3", 4);
    assert_eq!(chop_of(r, 0).kind, ChopType::Manual);
    while chop_of(r, 0).points.len() > 1 {
        let last = chop_of(r, 0).points.len() - 1;
        r.press("erase");
        r.hit(last, 100);
        r.release("erase");
    }
    assert_eq!(chop_of(r, 0).points, vec![0.0]);
}

fn turn_shift(r: &mut Rig, control: &'static str, steps: i32) {
    r.act(PanelAction::Turn {
        control,
        steps,
        shift: true,
    });
}

fn chop_of(r: &Rig, pad: usize) -> mpc_core::project::Chop {
    r.m.session.project.pads[pad].chop.clone()
}

fn expected(r: &Rig, kind: ChopType, threshold: f64) -> Vec<f64> {
    let p = r.m.pad(0).clone();
    let audio = r.m.kit.samples[p.sample.unwrap()].clone();
    rechop(&chop_of(r, 0), &audio, p.start, p.end, kind, threshold).points
}

#[test]
fn k2_moves_the_end_of_the_picked_slice_and_the_next_slice_starts_there() {
    let mut r = chopping();
    r.turn("k3", 2);
    assert_eq!(chop_of(&r, 0).kind, ChopType::Regions8);
    r.hit(2, 100);
    assert_eq!(r.m.ui.chop.slice, 2);
    let before = chop_of(&r, 0).points;
    assert_eq!(r.view().dials["k2"].label, "END");
    r.turn("k2", 6);
    let after = chop_of(&r, 0);
    assert!(
        after.points[3] > before[3],
        "{:?} -> {:?}",
        before,
        after.points
    );
    assert_eq!(after.points[2], before[2], "the slice's start stays");
    assert_eq!(after.points.len(), before.len());
    assert_eq!(after.kind, ChopType::Manual, "an edit makes it Manual");
    let shown = &r.view().dials["k2"].display;
    assert_eq!(
        shown,
        &format!("{:.1}%", after.points[3] * 100.0),
        "K2 reads the new end"
    );
    r.turn("k2", -3);
    let back = chop_of(&r, 0).points[3];
    assert!(back < after.points[3] && back > before[3]);
    r.run(0.05);
    r.healthy();
}

#[test]
fn shift_k1_zooms_the_waveform_around_the_start() {
    let mut r = chopping();
    r.turn("k3", 2);
    assert_eq!(r.m.ui.sample.zoom[0], 0.0);
    turn_shift(&mut r, "k1", 10);
    assert_eq!(r.m.ui.sample.zoom[0], 20.0);
    assert_eq!(r.m.ui.sample.focus, 0);
    let Some(gfx::Screen::Sample(s)) = r.view().gfx else {
        panic!("Chop draws the waveform");
    };
    assert_eq!(s.zoom[0], 20.0);
    assert_eq!(s.focus, gfx::Focus::Start);
    assert_eq!(s.slices.len(), 8, "the slices are still drawn");
    r.press("shift");
    let k = r.view().dials["k1"].clone();
    r.now += 1.0;
    r.release("shift");
    assert_eq!(
        (k.label.as_str(), k.display.as_str()),
        ("ZOOM:START", "20%")
    );
    let (a, b) = crate::panel::engine::sample::view_range(&r.m, 0.5);
    assert!(b - a < 0.9 && a >= 0.0 && b <= 1.0, "{a} {b}");
    turn_shift(&mut r, "k1", -20);
    assert_eq!(r.m.ui.sample.zoom[0], 0.0, "back to the whole sample");
    assert_eq!(
        crate::panel::engine::sample::view_range(&r.m, 0.5),
        (0.0, 1.0)
    );
}

#[test]
fn k3_chooses_threshold_chopping() {
    let mut r = chopping();
    r.turn("k3", 2);
    assert_eq!(chop_of(&r, 0).kind, ChopType::Regions8);
    r.turn("k3", -2);
    let c = chop_of(&r, 0);
    assert_eq!(c.kind, ChopType::Threshold);
    assert_eq!(r.view().dials["k3"].label, "TYPE");
    assert_eq!(r.view().dials["k3"].display, "THRESHOLD");
    assert_eq!(c.points, expected(&r, ChopType::Threshold, c.threshold));
    assert!(!c.points.is_empty() && c.points[0] == 0.0);
    assert!(r.status().contains("THRESHOLD"), "{}", r.status());
    r.run(0.5);
    r.hit(0, 110);
    assert!(super::peak(&r.run(0.05)) > 0.0001, "the first slice plays");
    r.healthy();
}

#[test]
fn shift_k3_sets_the_threshold_and_rechops_by_it() {
    let mut r = chopping();
    let first = chop_of(&r, 0);
    turn_shift(&mut r, "k3", 20);
    let c = chop_of(&r, 0);
    assert_eq!(c.threshold, first.threshold + 20.0);
    assert_eq!(c.kind, ChopType::Threshold);
    assert_eq!(c.points, expected(&r, ChopType::Threshold, c.threshold));
    assert!(r.status().contains("threshold"), "{}", r.status());
    r.press("shift");
    let k = r.view().dials["k3"].clone();
    r.now += 1.0;
    r.release("shift");
    assert_eq!(k.label, "THRESHOLD");
    assert_eq!(k.display, format!("{:.0}%", c.threshold));
    turn_shift(&mut r, "k3", 500);
    assert_eq!(chop_of(&r, 0).threshold, 100.0, "0-100 %");
    turn_shift(&mut r, "k3", -500);
    assert_eq!(chop_of(&r, 0).threshold, 0.0);
    assert_eq!(
        chop_of(&r, 0).points,
        expected(&r, ChopType::Threshold, 0.0)
    );
    assert!(r.m.session.project.pads[0].chop.on, "kept in the project");
}

#[test]
fn k3_chooses_manual_chopping_and_keeps_the_slices_it_had() {
    let mut r = chopping();
    r.turn("k3", 2);
    assert_eq!(chop_of(&r, 0).points.len(), 8);
    r.turn("k3", 2);
    let c = chop_of(&r, 0);
    assert_eq!(c.kind, ChopType::Manual);
    assert_eq!(r.view().dials["k3"].display, "MANUAL");
    assert_eq!(c.points.len(), 16, "Regions 16 was on the way");
    r.turn("k3", 5);
    assert_eq!(chop_of(&r, 0).kind, ChopType::Manual, "Manual is the last");
    assert!(r.view().pads[0].lit && r.view().pads[15].lit);
    assert!(r.status().contains("MANUAL"), "{}", r.status());
}

#[test]
fn manual_pad_1_starts_the_sample_and_taps_drop_slice_points() {
    let mut r = chopping();
    manual_from_one_slice(&mut r);
    let frames = r.m.sel_frames() as f64;
    let secs = frames / super::RATE as f64;
    r.hit(0, 100);
    assert!(r.m.ui.chop.marking.is_some(), "PAD 1 starts the clock");
    assert_eq!(chop_of(&r, 0).points, vec![0.0], "and is the first point");
    r.run(secs * 0.25);
    r.hit(5, 100);
    r.run(secs * 0.25);
    r.hit(9, 100);
    let p = chop_of(&r, 0).points;
    assert_eq!(p.len(), 3, "{p:?}");
    assert_eq!(p[0], 0.0);
    assert!((p[1] - 0.25).abs() < 0.05, "a quarter in: {}", p[1]);
    assert!((p[2] - 0.5).abs() < 0.06, "halfway: {}", p[2]);
    assert!(r.status().contains("slice point 3"), "{}", r.status());
    assert!(r.view().pads[0].lit && r.view().pads[1].lit && r.view().pads[2].lit);
    assert!(!r.view().pads[3].lit, "one pad a slice");
    let Some(gfx::Screen::Sample(s)) = r.view().gfx else {
        panic!("Chop draws the waveform");
    };
    assert_eq!(s.slices.len(), 3);
    r.run(secs);
    r.hit(12, 100);
    assert_eq!(
        chop_of(&r, 0).points.len(),
        3,
        "a tap past the end adds nothing"
    );
    assert!(r.status().contains("past the end"), "{}", r.status());
    r.healthy();
}

#[test]
fn manual_pad_1_again_restarts_the_clock_for_new_points() {
    let mut r = chopping();
    manual_from_one_slice(&mut r);
    let secs = r.m.sel_frames() as f64 / super::RATE as f64;
    r.hit(0, 100);
    r.run(secs * 0.4);
    r.hit(4, 100);
    assert_eq!(chop_of(&r, 0).points.len(), 2);
    r.run(secs);
    r.hit(0, 100);
    r.run(secs * 0.1);
    r.hit(2, 100);
    let p = chop_of(&r, 0).points;
    assert_eq!(p.len(), 3, "{p:?}");
    assert!(p[1] < 0.2, "measured from the second PAD 1: {p:?}");
}

#[test]
fn shift_k1_zoom_is_centred_on_the_picked_slice_start() {
    let mut r = chopping();
    r.turn("k3", 2);
    r.hit(5, 100);
    assert_eq!(r.m.ui.chop.slice, 5);
    let start = chop_of(&r, 0).points[5];
    turn_shift(&mut r, "k1", 40);
    let (a, b) = crate::panel::engine::sample::view_range(&r.m, 0.5);
    assert!(
        a <= start && start <= b && ((a + b) / 2.0 - start).abs() < 0.02,
        "the view {a}..{b} is centred on slice 6's start {start}"
    );
}

#[test]
fn shift_k2_zoom_is_centred_on_the_picked_slice_end() {
    let mut r = chopping();
    r.turn("k3", 2);
    r.hit(5, 100);
    let end = crate::panel::engine::chop::picked_bounds(&r.m).1;
    assert!(end < 1.0, "slice 6 ends before the sample does");
    turn_shift(&mut r, "k2", 40);
    assert_eq!(r.m.ui.sample.focus, 1);
    let (a, b) = crate::panel::engine::sample::view_range(&r.m, 0.5);
    assert!(
        b - a < 0.9 && a <= end && end <= b && ((a + b) / 2.0 - end).abs() < 0.02,
        "the view {a}..{b} is centred on slice 6's end {end}"
    );
}
