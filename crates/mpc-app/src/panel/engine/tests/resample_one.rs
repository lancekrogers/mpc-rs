//! RESAMPLE > B2 PAD: one pad with its effects and tail onto another pad, compared with the
//! same pad played alone through the same effects in a live engine.

use mpc_audio::Command;
use mpc_core::fx::FxCommand;

use super::{Rig, scratch};
use crate::panel::engine::screen::ScreenId;

/// The Pad FX index of `name`, as `ui.fx.latched` keys it.
fn pad_fx(name: &str) -> usize {
    mpc_core::fx::pad_specs::pad_fx_specs()
        .iter()
        .position(|s| s.name == name)
        .unwrap()
}

fn setup(name: &str, knob_fx: bool) -> Rig {
    let mut r = Rig::project(&scratch(name), true);
    mpc_core::sample_edit::erase_sample(&mut r.m.session.project, 15);
    r.m.kit.pads[15].sample = None;
    r.m.session.project.main_volume = 1.0;
    r.m.send([Command::MainVolume(1.0)]);
    if knob_fx {
        r.m.send([
            Command::Fx(FxCommand::KnobFxPad {
                pad: 0,
                on: Some(true),
            }),
            Command::Fx(FxCommand::KnobFxOn(true)),
        ]);
    }
    r.run(1024.0 / super::RATE as f64);
    r
}

fn empty_pad(r: &Rig) -> usize {
    (1..16)
        .find(|&p| r.m.kit.pads[p].sample.is_none())
        .expect("an empty pad in bank A")
}

/// What pad 0 sounds like played alone, as the live engine plays it.
fn live(name: &str, knob_fx: bool, latched: Option<usize>, frames: usize) -> Vec<f32> {
    let mut r = setup(name, knob_fx);
    latch(&mut r, latched);
    r.hit(0, 127);
    let out = r.run(frames as f64 / super::RATE as f64 + 0.05);
    out[..frames * 2].to_vec()
}

fn resampled(r: &Rig, pad: usize) -> (Vec<f32>, Vec<f32>) {
    let s = &r.m.kit.samples[r.m.kit.pads[pad].sample.unwrap()];
    (s.l.clone(), s.r.clone())
}

fn matches_live(name: &str, knob_fx: bool) -> usize {
    matches_live_with(name, knob_fx, None)
}

/// With `latched`, that Pad FX is latched at full amount, live and in the panel.
fn latch(r: &mut Rig, latched: Option<usize>) {
    if let Some(i) = latched {
        r.m.ui.fx.latched.insert(i, 1.0);
        r.m.send([Command::Fx(FxCommand::PadFxLatchPad {
            pad: i,
            pressure: 1.0,
        })]);
        r.run(mpc_core::bounce::SETTLE_FRAMES as f64 / super::RATE as f64);
    }
}

fn matches_live_with(name: &str, knob_fx: bool, latched: Option<usize>) -> usize {
    let mut r = setup(name, knob_fx);
    latch(&mut r, latched);
    let dest = empty_pad(&r);
    r.shift_pad(10);
    assert_eq!(r.m.screen, ScreenId::Resample);
    assert_eq!(r.tab(1), "PAD");
    r.tap("b2");
    r.hit(0, 100);
    assert_eq!(r.tab(2), "REPLACE A01");
    r.hit(dest, 100);
    assert_ne!(r.m.screen, ScreenId::Resample, "{}", r.status());
    assert!(
        r.status().starts_with("RESAMPLE PAD A01 -> "),
        "{}",
        r.status()
    );
    let (l, rr) = resampled(&r, dest);
    let want = live(&format!("{name}-live"), knob_fx, latched, l.len());
    let worst = (0..l.len())
        .map(|i| {
            (l[i] - want[2 * i])
                .abs()
                .max((rr[i] - want[2 * i + 1]).abs())
        })
        .fold(0f32, f32::max);
    let first = (0..l.len()).find(|&i| (l[i] - want[2 * i]).abs() > 1e-6);
    assert!(
        worst < 1e-6,
        "largest difference {worst}, first at {first:?}: onset {:?} {:?} vs {:?} / live peak {}",
        want.iter().position(|v| *v != 0.0),
        &l[..8],
        &want[..16],
        want.iter().fold(0f32, |a, b| a.max(b.abs()))
    );
    assert!(
        want[2 * l.len()..].iter().all(|v| v.abs() < 2e-5),
        "the live hit is silent after the resample ends"
    );
    let p = &r.m.session.project.pads[dest].params;
    assert_eq!(p.volume_db, 0.0, "a new pad's settings");
    l.len()
}

#[test]
fn one_pad_resampled_dry_matches_it_played_alone() {
    matches_live("resample-one-dry", false);
}

#[test]
fn one_pad_resampled_through_the_knob_fx_matches_it_played_alone_with_the_tail() {
    let dry = matches_live("resample-one-dry2", false);
    let wet = matches_live("resample-one-wet", true);
    assert!(wet > dry, "the effect's tail is kept: {wet} > {dry} frames");
}

#[test]
fn one_pad_resampled_with_a_latched_pad_fx_matches_it_played_alone() {
    let dry = setup("resample-one-lp-dry", false);
    let dry_len = {
        let mut r = dry;
        r.shift_pad(10);
        r.tap("b2");
        r.hit(0, 100);
        r.hit(15, 100);
        resampled(&r, 15)
    };
    matches_live_with("resample-one-lp", false, Some(pad_fx("LP Filter")));
    let mut r = setup("resample-one-lp-check", false);
    latch(&mut r, Some(pad_fx("LP Filter")));
    r.shift_pad(10);
    r.tap("b2");
    r.hit(0, 100);
    r.hit(15, 100);
    assert_ne!(
        resampled(&r, 15),
        dry_len,
        "the latched LP Filter is in the take"
    );
}

#[test]
fn replacing_the_original_takes_it_off_the_knob_fx_and_undo_puts_it_back() {
    let mut r = setup("resample-one-replace", true);
    let before = r.m.session.project.pads[0].clone();
    r.shift_pad(10);
    r.tap("b2");
    r.hit(0, 100);
    r.tap("b3");
    assert!(
        r.status().contains("replaced the original"),
        "{}",
        r.status()
    );
    assert!(
        r.status().contains("no longer feeds the Knob FX"),
        "{}",
        r.status()
    );
    assert!(!r.m.session.fx.knob_fx.pads[0]);
    assert_ne!(r.m.session.project.pads[0].sample, before.sample);
    r.shift_tap("minus");
    assert_eq!(r.status(), "undid: resample pad A01 onto pad A01 (1 of 1)");
    assert_eq!(r.m.session.project.pads[0], before);
    assert!(
        r.m.session.fx.knob_fx.pads[0],
        "and it feeds the Knob FX again"
    );
    r.shift_tap("plus");
    assert!(!r.m.session.fx.knob_fx.pads[0], "redo takes it off again");
}

#[test]
fn a_pad_with_a_sample_is_resampled_over_only_on_a_second_tap() {
    let mut r = setup("resample-one-over", false);
    r.shift_pad(10);
    r.tap("b2");
    r.hit(0, 100);
    let kept = r.m.session.project.pads[3].clone();
    r.hit(3, 100);
    assert!(
        r.status().contains("tap it again to replace it"),
        "{}",
        r.status()
    );
    assert_eq!(r.m.session.project.pads[3], kept);
    assert_eq!(r.m.screen, ScreenId::Resample);
    r.hit(3, 100);
    assert!(
        r.status().starts_with("RESAMPLE PAD A01 -> A04"),
        "{}",
        r.status()
    );
}

#[test]
fn b1_steps_back_and_an_empty_source_is_refused() {
    let mut r = setup("resample-one-back", false);
    let empty = empty_pad(&r);
    r.shift_pad(10);
    r.tap("b2");
    r.hit(empty, 100);
    assert!(r.status().contains("is empty"), "{}", r.status());
    r.hit(0, 100);
    r.tap("b1");
    r.tap("b1");
    assert_eq!(r.tab(0), "CANCEL", "back at the sequence resample");
    r.tap("b1");
    assert_ne!(r.m.screen, ScreenId::Resample);
}

#[test]
fn undo_of_other_steps_leaves_the_live_knob_fx_routing_alone() {
    let mut r = setup("resample-one-routing", true);
    r.m.undo_point("an earlier edit");
    r.m.send([Command::Fx(FxCommand::KnobFxPad {
        pad: 3,
        on: Some(true),
    })]);
    r.m.session.fx.store_in(&mut r.m.session.project);
    assert!(r.m.session.fx.knob_fx.pads[3]);
    r.shift_tap("minus");
    assert_eq!(r.status(), "undid: an earlier edit (1 of 1)");
    assert!(
        r.m.session.fx.knob_fx.pads[3],
        "routed after the snapshot, kept"
    );

    r.shift_pad(10);
    r.tap("b2");
    r.hit(0, 100);
    r.tap("b3");
    assert!(!r.m.session.fx.knob_fx.pads[0]);
    r.shift_tap("minus");
    assert!(
        r.m.session.fx.knob_fx.pads[0],
        "the resample's undo routes it back"
    );
    r.shift_tap("minus");
    assert!(r.m.session.fx.knob_fx.pads[0] && r.m.session.fx.knob_fx.pads[3]);
}
