//! The pad parameter pages, the SHIFT+button pad toggles and 16 Levels, driven as a hand does.

use mpc_core::{DecayFrom, FilterType, Warp, WarpMode};

use super::{Rig, peak};
use crate::panel::gfx;
use crate::panel::model::PanelAction;

fn turn_shift(r: &mut Rig, control: &'static str, steps: i32) {
    r.act(PanelAction::Turn {
        control,
        steps,
        shift: true,
    });
}

/// K`k` as the display shows it while SHIFT is held a while.
fn shifted_dial(r: &mut Rig, id: &str) -> crate::panel::model::DialLook {
    r.press("shift");
    let d = r.view().dials[id].clone();
    r.now += 1.0;
    r.release("shift");
    d
}

fn sample_screen(r: &Rig) -> gfx::SampleScreen {
    match r.view().gfx {
        Some(gfx::Screen::Sample(s)) => s,
        other => panic!("Sample Mode draws the waveform, got {other:?}"),
    }
}

/// The interleaved stereo render of one hit of `pad`, after a settling pause.
fn render_hit(r: &mut Rig, pad: usize, velocity: u8) -> Vec<f32> {
    r.run(2.0);
    r.hit(pad, velocity);
    r.run(0.5)
}

fn channel(x: &[f32], side: usize) -> Vec<f32> {
    x.iter().skip(side).step_by(2).copied().collect()
}

fn energy(x: &[f32]) -> f32 {
    x.iter().map(|v| v * v).sum()
}

fn roughness(x: &[f32]) -> f32 {
    x.windows(2).map(|w| (w[1] - w[0]) * (w[1] - w[0])).sum()
}

#[test]
fn shift_k2_on_mix_sets_the_kit_volume_and_scales_the_output() {
    let mut r = Rig::bundled();
    r.hit(0, 127);
    r.tap("b1");
    let full = peak(&render_hit(&mut r, 0, 127));
    assert_eq!(r.m.session.project.kit_volume_db, 0.0);
    turn_shift(&mut r, "k2", -6);
    assert_eq!(r.m.session.project.kit_volume_db, -6.0);
    assert!(r.m.session.dirty);
    let k = shifted_dial(&mut r, "k2");
    assert_eq!(k.label, "KIT VOL");
    assert_eq!(k.display, "-6.00dB");
    let quiet = peak(&render_hit(&mut r, 0, 127));
    let ratio = quiet / full;
    assert!(
        (0.45..0.56).contains(&ratio),
        "-6 dB is about half: {ratio}"
    );
    assert_eq!(
        r.m.pad(0).volume_db,
        0.0,
        "the pad's own Volume is not touched"
    );
    r.run(0.1);
    r.healthy();
}

#[test]
fn k3_on_mix_pans_the_pad_between_the_outputs() {
    let mut r = Rig::bundled();
    r.hit(0, 127);
    r.tap("b1");
    r.turn("k3", -50);
    assert_eq!(r.m.pad(0).pan, -50.0);
    assert_eq!(r.view().dials["k3"].display, "50L");
    let left = render_hit(&mut r, 0, 127);
    assert!(
        peak(&channel(&left, 0)) > 0.1 && peak(&channel(&left, 1)) < 1e-4,
        "hard left"
    );
    r.turn("k3", 100);
    assert_eq!(r.m.pad(0).pan, 50.0);
    assert_eq!(r.view().dials["k3"].display, "50R");
    let right = render_hit(&mut r, 0, 127);
    assert!(peak(&channel(&right, 0)) < 1e-4 && peak(&channel(&right, 1)) > 0.1);
    r.turn("k3", -50);
    assert_eq!(r.view().dials["k3"].display, "C");
    let centre = render_hit(&mut r, 0, 127);
    let (l, rr) = (peak(&channel(&centre, 0)), peak(&channel(&centre, 1)));
    assert!((l - rr).abs() < 1e-4 && l > 0.05, "{l} {rr}");
    assert_eq!(r.m.session.project.pads[0].params.pan, 0.0, "saved");
}

#[test]
fn amp_env_knobs_set_attack_decay_and_velocity_sensitivity() {
    let mut r = Rig::bundled();
    r.hit(0, 127);
    r.tap("b1");
    r.tap("b1");
    assert_eq!(r.tab(0), "AMP ENV");
    let plain = render_hit(&mut r, 0, 127);
    r.turn("k1", 100);
    assert_eq!(r.m.pad(0).amp_attack, 100.0);
    assert_eq!(r.view().dials["k1"].label, "ATTACK");
    r.turn("k2", -3);
    assert_eq!(r.m.pad(0).amp_decay, 0.0, "clamped at the bottom");
    r.turn("k2", 40);
    assert_eq!(r.m.pad(0).amp_decay, 40.0);
    assert_eq!(r.view().dials["k2"].label, "DECAY");
    r.turn("k3", -77);
    assert_eq!(r.m.pad(0).vel_sens, 50.0);
    assert_eq!(r.view().dials["k3"].label, "VEL SENS");
    assert!(
        matches!(sample_screen(&r).overlay, gfx::Overlay::Envelope { .. }),
        "the envelope is drawn over the waveform"
    );
    let early = |x: &[f32]| peak(&x[..400]);
    let shaped = render_hit(&mut r, 0, 127);
    assert!(
        early(&shaped) < early(&plain) * 0.5,
        "a long attack softens the start: {} vs {}",
        early(&shaped),
        early(&plain)
    );
    let saved = &r.m.session.project.pads[0].params;
    assert_eq!((saved.amp_attack, saved.amp_decay), (100.0, 40.0));
}

#[test]
fn a_note_on_pad_calls_decay_release_on_both_envelopes() {
    let mut r = Rig::bundled();
    r.hit(0, 100);
    r.tap("b1");
    r.tap("b1");
    assert_eq!(r.view().dials["k2"].label, "DECAY");
    r.shift_tap("chop");
    assert!(r.m.pad(0).note_on);
    assert_eq!(r.view().dials["k2"].label, "RELEASE");
    r.tap("b3");
    r.tap("b3");
    assert_eq!(r.tab(2), "FILT ENV");
    assert_eq!(r.view().dials["k2"].label, "RELEASE");
}

#[test]
fn shift_k2_on_amp_env_picks_where_the_decay_runs_from() {
    let mut r = Rig::bundled();
    r.hit(0, 100);
    r.tap("b1");
    r.tap("b1");
    assert_eq!(r.m.pad(0).amp_decay_from, DecayFrom::End);
    turn_shift(&mut r, "k2", -1);
    assert_eq!(r.m.pad(0).amp_decay_from, DecayFrom::Start);
    let k = shifted_dial(&mut r, "k2");
    assert_eq!(
        (k.label.as_str(), k.display.as_str()),
        ("DECAY FROM", "START")
    );
    assert!(matches!(
        sample_screen(&r).overlay,
        gfx::Overlay::Envelope {
            from_start: true,
            ..
        }
    ));
    turn_shift(&mut r, "k2", 1);
    assert_eq!(r.m.pad(0).amp_decay_from, DecayFrom::End);
    assert_eq!(
        r.m.session.project.pads[0].params.amp_decay_from,
        DecayFrom::End
    );
    assert_eq!(
        r.m.pad(0).fenv_decay_from,
        DecayFrom::End,
        "the filter envelope keeps its own"
    );
}

#[test]
fn filter_envelope_knobs_set_attack_decay_depth_and_decay_from() {
    let mut r = Rig::bundled();
    r.hit(0, 100);
    r.tap("b3");
    assert_eq!(r.tab(2), "FILTER");
    r.tap("b3");
    assert_eq!(r.tab(2), "FILT ENV");
    r.turn("k1", 30);
    assert_eq!(r.m.pad(0).fenv_attack, 30.0);
    r.turn("k2", 45);
    assert_eq!(r.m.pad(0).fenv_decay, 45.0);
    r.turn("k3", 64);
    assert_eq!(r.m.pad(0).fenv_depth, 64.0);
    assert_eq!(r.view().dials["k3"].label, "DEPTH");
    turn_shift(&mut r, "k2", -1);
    assert_eq!(r.m.pad(0).fenv_decay_from, DecayFrom::Start);
    assert_eq!(
        r.m.pad(0).amp_decay_from,
        DecayFrom::End,
        "the amp envelope keeps its own"
    );
    let saved = &r.m.session.project.pads[0].params;
    assert_eq!(
        (saved.fenv_attack, saved.fenv_decay, saved.fenv_depth),
        (30.0, 45.0, 64.0)
    );
    assert_eq!(saved.fenv_decay_from, DecayFrom::Start);
}

#[test]
fn shift_k3_on_tune_steps_the_number_of_beats() {
    let mut r = Rig::bundled();
    r.hit(0, 100);
    r.tap("b2");
    assert_eq!(r.tab(1), "TUNE");
    let first = r.m.pad(0).beats;
    turn_shift(&mut r, "k3", 1);
    let next = r.m.pad(0).beats;
    assert!(next > first, "{first} -> {next}");
    turn_shift(&mut r, "k3", 1);
    assert!(r.m.pad(0).beats > next);
    turn_shift(&mut r, "k3", -2);
    assert_eq!(r.m.pad(0).beats, first);
    for _ in 0..200 {
        turn_shift(&mut r, "k3", 1);
    }
    assert_eq!(r.m.pad(0).beats, 128.0, "tops out at 128");
    let k = shifted_dial(&mut r, "k3");
    assert_eq!((k.label.as_str(), k.display.as_str()), ("# BEATS", "128"));
    assert_eq!(r.m.session.project.pads[0].params.beats, 128.0, "saved");
}

#[test]
fn play_page_sets_polyphony_mute_group_and_offset() {
    let mut r = Rig::bundled();
    r.hit(0, 100);
    r.tap("b2");
    r.tap("b2");
    assert_eq!(r.tab(1), "PLAY");
    assert!(!r.m.pad(0).mono);
    assert_eq!(r.view().dials["k1"].display, "POLY");
    r.turn("k1", -1);
    assert!(r.m.pad(0).mono);
    assert_eq!(r.view().dials["k1"].display, "MONO");
    r.turn("k1", 1);
    assert!(!r.m.pad(0).mono);
    assert_eq!(r.view().dials["k2"].display, "OFF");
    r.turn("k2", 3);
    assert_eq!(r.m.pad(0).mute_group, 3);
    assert_eq!(r.view().dials["k2"].display, "3");
    r.turn("k2", 40);
    assert_eq!(r.m.pad(0).mute_group, 16, "16 groups");
    r.turn("k3", 25);
    assert_eq!(r.m.pad(0).offset, 0.25);
    assert_eq!(r.view().dials["k3"].display, "25%");
    let saved = &r.m.session.project.pads[0].params;
    assert_eq!((saved.mute_group, saved.offset), (16, 0.25));

    r.turn("k1", -1);
    r.turn("k2", -16);
    r.turn("k3", -25);
    r.run(0.3);
    r.hit(0, 100);
    let a = peak(&r.run(0.05));
    r.run(0.3);
    r.hit(0, 100);
    let b = peak(&r.run(0.05));
    assert!(a > 0.05 && b > 0.05, "back to the defaults it plays");
}

#[test]
fn pads_in_one_mute_group_cut_each_other_off() {
    let mut r = Rig::bundled();
    r.hit(0, 100);
    r.tap("b2");
    r.tap("b2");
    r.turn("k2", 1);
    r.press("sample");
    r.hit(1, 100);
    r.release("sample");
    r.turn("k2", 1);
    assert_eq!((r.m.pad(0).mute_group, r.m.pad(1).mute_group), (1, 1));
    let sounding = |r: &Rig, pad: usize| r.m.controller().unwrap().status().sounding(pad);
    r.run(2.0);
    r.hit(0, 100);
    r.run(0.05);
    assert!(sounding(&r, 0));
    r.hit(1, 100);
    r.run(0.2);
    assert!(sounding(&r, 1) && !sounding(&r, 0), "the newer hit wins");
    r.turn("k2", -1);
    r.run(2.0);
    r.hit(0, 100);
    r.hit(1, 100);
    r.run(0.1);
    assert!(sounding(&r, 0) && sounding(&r, 1), "no group, no cut");
}

#[test]
fn offset_delays_the_start_of_the_pad() {
    let mut r = Rig::bundled();
    r.hit(0, 127);
    r.tap("b2");
    r.tap("b2");
    r.turn("k3", 100);
    assert_eq!(r.m.pad(0).offset, 1.0);
    r.run(2.0);
    r.hit(0, 127);
    let out = r.run(0.6);
    let first = out.iter().position(|v| v.abs() > 1e-4).unwrap_or(out.len());
    let seconds = first as f64 / 2.0 / super::RATE as f64;
    assert!(
        seconds > 0.2,
        "a whole beat at 120 BPM before it sounds: {seconds}"
    );
}

#[test]
fn shift_k2_on_play_links_a_pad_that_sounds_with_it() {
    let mut r = Rig::bundled();
    r.hit(0, 100);
    r.tap("b2");
    r.tap("b2");
    let sounding = |r: &Rig, pad: usize| r.m.controller().unwrap().status().sounding(pad);
    r.run(2.0);
    r.hit(0, 127);
    r.run(0.05);
    assert!(sounding(&r, 0) && !sounding(&r, 1), "alone");
    assert_eq!(r.m.pad(0).pad_link, 0);
    assert_eq!(r.view().dials["k2"].label, "MUTE GRP");
    turn_shift(&mut r, "k2", 2);
    assert_eq!(r.m.pad(0).pad_link, 2);
    let k = shifted_dial(&mut r, "k2");
    assert_eq!((k.label.as_str(), k.display.as_str()), ("PAD LINK", "2"));
    assert_eq!(r.m.session.project.pads[0].params.pad_link, 2);
    r.run(2.0);
    r.hit(0, 127);
    r.run(0.05);
    assert!(sounding(&r, 0) && sounding(&r, 1), "pad 2 plays with pad 1");
    assert!(!sounding(&r, 2), "and nothing else");
    r.run(2.0);
    r.hit(1, 127);
    r.run(0.05);
    assert!(sounding(&r, 1) && !sounding(&r, 0), "the link is one way");
    r.press("sample");
    r.hit(0, 100);
    r.release("sample");
    turn_shift(&mut r, "k2", -5);
    assert_eq!(r.m.pad(0).pad_link, 0, "OFF");
    r.run(0.1);
    r.healthy();
}

#[test]
fn shift_b2_normalizes_the_pad_to_a_new_full_scale_sample() {
    let mut r = Rig::bundled();
    r.hit(2, 100);
    let before = r.m.kit.pads[2].sample.unwrap();
    let old_peak = r.m.kit.samples[before]
        .l
        .iter()
        .fold(0.0f32, |m, v| m.max(v.abs()));
    assert!(old_peak < 0.8, "this pad is not at full scale");
    r.press("shift");
    assert_eq!(r.tab(1), "NORMALIZE");
    r.now += 1.0;
    r.release("shift");
    r.shift_tap("b2");
    assert!(r.status().contains("NORMALIZE"), "{}", r.status());
    let after = r.m.kit.pads[2].sample.unwrap();
    assert_ne!(before, after, "a copy goes onto the pad");
    let new_peak = r.m.kit.samples[after]
        .l
        .iter()
        .fold(0.0f32, |m, v| m.max(v.abs()));
    assert!(new_peak > 0.99, "{new_peak}");
    assert!(
        r.m.kit.sample_names[after].ends_with("-norm"),
        "{}",
        r.m.kit.sample_names[after]
    );
    assert!(
        r.m.kit.samples[before]
            .l
            .iter()
            .all(|v| v.abs() <= old_peak)
    );
    r.run(0.1);
    r.hit(2, 127);
    assert!(peak(&r.run(0.1)) > 0.05);
    r.healthy();
}

#[test]
fn a_muted_pads_waveform_is_drawn_muted() {
    let mut r = Rig::bundled();
    r.hit(0, 100);
    assert!(!sample_screen(&r).muted);
    r.tap("mute");
    r.hit(0, 100);
    assert!(r.m.pad(0).mute);
    let s = sample_screen(&r);
    assert!(s.muted && s.wave.is_some(), "still drawn, in the muted ink");
    r.tap("mute");
    r.press("mute");
    r.hit(0, 100);
    r.release("mute");
    assert!(!r.m.pad(0).mute);
    assert!(!sample_screen(&r).muted);
    r.tap("mute");
    r.hit(1, 100);
    assert!(
        !sample_screen(&r).muted,
        "the muted pad is not the selected one"
    );
}

#[test]
fn the_mix_page_shows_volume_and_pan_beside_the_waveform() {
    let mut r = Rig::bundled();
    r.hit(0, 100);
    r.tap("b1");
    assert_eq!(r.tab(0), "MIX");
    let start = sample_screen(&r);
    assert!((start.level - 1.0).abs() < 0.1, "0 dB: {}", start.level);
    assert_eq!(start.pan, 0.0);
    r.turn("k1", -20);
    let quieter = sample_screen(&r);
    assert!(quieter.level < start.level - 0.1, "{}", quieter.level);
    r.turn("k3", -25);
    assert_eq!(sample_screen(&r).pan, -0.5);
    r.turn("k3", 50);
    assert_eq!(sample_screen(&r).pan, 0.5);
    assert!(sample_screen(&r).wave.is_some());
}

#[test]
fn shift_chop_makes_a_pad_note_on_so_it_stops_when_released() {
    let mut r = Rig::bundled();
    let held_for = |r: &mut Rig, hold: f64| {
        r.run(2.0);
        let c = r.pad_down(0, 127);
        let during = energy(&r.run(hold));
        r.pad_up(0, c);
        (during, energy(&r.run(0.3)))
    };
    r.hit(0, 100);
    assert!(!r.m.pad(0).note_on);
    assert!(!sample_screen(&r).icons.note_on);
    let (_, one_shot) = held_for(&mut r, 0.02);
    r.shift_tap("chop");
    assert!(r.m.pad(0).note_on);
    assert!(sample_screen(&r).icons.note_on, "the pad icon shows it");
    assert!(r.status().contains("NOTE ON"), "{}", r.status());
    assert!(r.m.session.project.pads[0].params.note_on, "saved");
    let (_, released) = held_for(&mut r, 0.02);
    assert!(
        released < one_shot * 0.1,
        "letting go ends the voice: {released} vs {one_shot}"
    );
    let (held, after) = held_for(&mut r, 0.2);
    assert!(held > 1.0 && after < held * 0.1, "{held} {after}");
    r.shift_tap("chop");
    assert!(!r.m.pad(0).note_on);
    assert!(r.status().contains("one shot"), "{}", r.status());
    r.run(0.1);
    r.healthy();
}

#[test]
fn shift_loop_reverses_the_pad() {
    let mut r = Rig::bundled();
    r.hit(0, 100);
    let forward = render_hit(&mut r, 0, 127);
    assert!(!sample_screen(&r).icons.reverse);
    r.shift_tap("loop");
    assert!(r.m.pad(0).reverse);
    assert!(sample_screen(&r).icons.reverse);
    assert!(r.status().contains("reverse on"), "{}", r.status());
    assert!(r.m.session.project.pads[0].params.reverse, "saved");
    let backward = render_hit(&mut r, 0, 127);
    let head = |x: &[f32]| peak(&x[..600]);
    assert!(
        head(&backward) < head(&forward) * 0.5,
        "the transient no longer comes first: {} vs {}",
        head(&backward),
        head(&forward)
    );
    assert!(peak(&backward) > 0.05, "it still sounds");
    r.shift_tap("loop");
    assert!(!r.m.pad(0).reverse);
    assert!(!sample_screen(&r).icons.reverse);
    assert!(r.m.session.project.pads[0].params.looping == r.m.pad(0).looping);
}

#[test]
fn pitch_warp_greys_semi_and_fine_and_ignores_them() {
    let mut r = Rig::bundled();
    r.hit(0, 100);
    r.tap("b2");
    assert_eq!(r.view().dials["k1"].display, "0");
    r.turn("k1", 2);
    assert_eq!(r.m.pad(0).semi, 2.0);
    r.turn("k3", 1);
    assert_ne!(r.m.pad(0).warp, Warp::Off);
    r.shift_pad(14);
    assert_eq!(r.m.pad(0).warp_mode, WarpMode::Pitch);
    assert_eq!(r.view().dials["k1"].display, "--");
    assert_eq!(r.view().dials["k2"].display, "--");
    r.turn("k1", 5);
    r.turn("k2", 5);
    assert_eq!(r.m.pad(0).semi, 2.0, "Semi is ignored");
    assert_eq!(r.m.pad(0).fine, 0.0, "Fine is ignored");
    r.shift_pad(14);
    assert_eq!(r.m.pad(0).warp_mode, WarpMode::Stretch);
    assert_eq!(r.view().dials["k1"].display, "+2");
    r.turn("k1", 1);
    assert_eq!(r.m.pad(0).semi, 3.0, "available again");
}

#[test]
fn shift_pad_15_toggles_the_warp_mode_of_the_selected_pad() {
    let mut r = Rig::bundled();
    r.hit(1, 100);
    r.run(2.0);
    assert_eq!(r.m.pad(1).warp_mode, WarpMode::Stretch);
    r.shift_pad(14);
    assert_eq!(r.m.pad(1).warp_mode, WarpMode::Pitch);
    assert!(r.status().contains("Pitch"), "{}", r.status());
    assert_eq!(
        r.m.pad(0).warp_mode,
        WarpMode::Stretch,
        "only the selected pad"
    );
    assert_eq!(
        r.m.session.project.pads[1].params.warp_mode,
        WarpMode::Pitch,
        "saved"
    );
    r.shift_pad(14);
    assert_eq!(r.m.pad(1).warp_mode, WarpMode::Stretch);
    assert!(r.status().contains("Time Stretch"), "{}", r.status());
    assert!(peak(&r.run(0.05)) < 1e-6, "SHIFT + pad does not play");
}

fn sixteen(r: &Rig) -> (bool, String, u64) {
    let v = &r.m.session.project.rest["sixteenLevels"];
    (
        v["on"].as_bool().unwrap(),
        v["type"].as_str().unwrap().to_string(),
        v["pad"].as_u64().unwrap(),
    )
}

#[test]
fn shift_16_levels_cycles_velocity_filter_and_tune() {
    let mut r = Rig::bundled();
    r.hit(2, 100);
    r.tap("16levels");
    assert_eq!(sixteen(&r), (true, "velocity".into(), 2));
    r.shift_tap("16levels");
    assert_eq!(sixteen(&r).1, "filter");
    assert!(r.status().contains("filter"), "{}", r.status());
    r.shift_tap("16levels");
    assert_eq!(sixteen(&r).1, "tune");
    r.shift_tap("16levels");
    assert_eq!(sixteen(&r).1, "velocity", "wraps round");
    assert!(sixteen(&r).0, "cycling does not switch it off");
    assert!(r.m.session.dirty);
}

#[test]
fn the_filter_ramp_opens_from_pad_1_to_the_cutoff_and_on_to_pad_16() {
    let mut r = Rig::bundled();
    r.hit(1, 100);
    r.tap("b3");
    r.turn("k1", -67);
    assert_eq!(r.m.pad(1).cutoff, 60.0);
    r.tap("sample");
    let plain = render_hit(&mut r, 1, 100);
    r.tap("16levels");
    r.shift_tap("16levels");
    assert_eq!(sixteen(&r).1, "filter");
    let closed = render_hit(&mut r, 0, 100);
    let low = render_hit(&mut r, 3, 100);
    let at_cutoff = render_hit(&mut r, 7, 100);
    let next = render_hit(&mut r, 8, 100);
    let open = render_hit(&mut r, 15, 100);
    let (c, l, a, n, o) = (
        roughness(&closed),
        roughness(&low),
        roughness(&at_cutoff),
        roughness(&next),
        roughness(&open),
    );
    assert!(
        c < l && l < a,
        "pads 1-8 open up to the Cutoff: {c} {l} {a}"
    );
    assert!(
        (a - n).abs() < a * 0.01,
        "pad 8 and 9 both sit at it: {a} {n}"
    );
    assert!(o > a * 1.5, "pads 9-16 open on to the maximum: {a} {o}");
    assert!(o > roughness(&plain) * 0.7, "pad 16 is open: {o}");
    assert_eq!(r.m.pad(1).cutoff, 60.0, "the pad's own Cutoff is kept");
    assert_eq!(r.m.pad(1).filter_type, FilterType::Off);
}

#[test]
fn the_tune_ramp_keeps_the_original_pitch_on_pad_4() {
    let mut r = Rig::bundled();
    r.hit(1, 100);
    let plain = render_hit(&mut r, 1, 100);
    r.tap("16levels");
    r.shift_tap("16levels");
    r.shift_tap("16levels");
    assert_eq!(sixteen(&r).1, "tune");
    let four = render_hit(&mut r, 3, 100);
    let onset = |x: &[f32]| x.iter().position(|v| v.abs() > 1e-4).unwrap();
    let (a, b) = (onset(&plain), onset(&four));
    let worst = plain[a..a + 8000]
        .iter()
        .zip(&four[b..b + 8000])
        .fold(0.0f32, |m, (x, y)| m.max((x - y).abs()));
    assert!(worst < 1e-3, "pad 4 plays the sample as it is: {worst}");
    let one = render_hit(&mut r, 0, 100);
    let eight = render_hit(&mut r, 7, 100);
    assert!(
        one.iter().zip(&plain).any(|(a, b)| (a - b).abs() > 0.01),
        "pad 1 is three semitones down"
    );
    assert!(
        eight.iter().zip(&plain).any(|(a, b)| (a - b).abs() > 0.01),
        "pad 8 is four semitones up"
    );
    let end = |x: &[f32]| x.iter().rposition(|v| v.abs() > 1e-3).unwrap_or(0);
    assert!(end(&one) > end(&plain) && end(&eight) < end(&plain));
    r.run(0.1);
    r.healthy();
}
