use mpc_core::fx::knob::knob_fx_names;
use mpc_core::project::NoteEvent;

use super::{Rig, scratch};
use crate::panel::engine::menu::{self, ENTRIES, Via};
use crate::panel::engine::screen::ScreenId;

const FX: &str = "Vintage Emulator";

fn beat(name: &str) -> Rig {
    let mut r = Rig::project(&scratch(name), true);
    let q = &mut r.m.session.project.sequences[0];
    for (tick, pad) in [(0, 0), (960, 1), (1920, 0), (2880, 2)] {
        q.events.push(NoteEvent::new(tick, pad, 110, 240));
    }
    r.m.sequence_changed(0);
    r.run(0.02);
    r
}

fn fx_index() -> usize {
    knob_fx_names().iter().position(|n| *n == FX).unwrap()
}

/// The device's way, press by press: mute pad 3, choose the Knob FX and that pads 1 and 2
/// feed it, engage it, SHIFT + PAD 11, tap pad 13, then disengage and unmute.
fn by_hand(r: &mut Rig) {
    r.tap("sample");
    r.tap("mute");
    r.hit(2, 100);
    r.tap("mute");
    assert!(r.m.session.project.pads[2].params.mute);
    r.shift_tap("knobfx");
    assert_eq!(r.m.screen, ScreenId::FxSelect);
    r.turn("encoder", fx_index() as i32);
    r.tap("encoder");
    assert_eq!(r.m.session.fx.knob_fx.kind, FX);
    r.hit(0, 100);
    r.hit(1, 100);
    r.tap("back");
    r.tap("knobfx");
    assert!(r.m.session.fx.knob_fx.on);
    r.shift_pad(10);
    assert_eq!(r.m.screen, ScreenId::Resample);
    r.hit(12, 100);
    r.tap("knobfx");
    r.tap("mute");
    r.hit(2, 100);
    r.tap("mute");
}

fn by_menu(r: &mut Rig, replace: bool) {
    by_menu_with(r, replace, fx_index() as i32 + 1);
}

/// `fx` is the encoder turn on step 2: 0 is no effect.
fn by_menu_with(r: &mut Rig, replace: bool, fx: i32) {
    r.tap("help");
    let i = ENTRIES
        .iter()
        .position(|e| e.via == Via::ResamplePads)
        .unwrap();
    menu::run(&mut r.m, i);
    assert_eq!(r.m.screen, ScreenId::ResamplePads);
    r.hit(0, 100);
    r.hit(1, 100);
    r.tap("b3");
    r.turn("encoder", fx);
    r.tap("b3");
    if replace {
        r.tap("b2");
    }
    r.hit(12, 100);
}

fn take(r: &Rig) -> Vec<f32> {
    let i = r.m.kit.pads[12].sample.expect("a sample on A13");
    r.m.kit.samples[i].l.to_vec()
}

#[test]
fn the_guided_resample_does_exactly_what_the_buttons_do() {
    let mut hand = beat("rs-hand");
    by_hand(&mut hand);
    let mut guided = beat("rs-guided");
    by_menu(&mut guided, false);

    assert_eq!(take(&hand), take(&guided), "the same sound on A13");
    let (h, g) = (&hand.m.session, &guided.m.session);
    assert_eq!(h.project.sequences, g.project.sequences, "events untouched");
    assert_eq!(h.fx, g.fx, "the same Knob FX state after");
    for p in 0..16 {
        assert_eq!(
            h.project.pads[p].params.mute, g.project.pads[p].params.mute,
            "pad {p} mute put back"
        );
    }
    assert!(!g.project.pads[2].params.mute);
    assert!(!g.fx.knob_fx.on, "the effect is disengaged again");
    assert_eq!(g.fx.knob_fx.kind, FX);

    let mut dry = beat("rs-dry");
    by_menu_with(&mut dry, false, 0);
    assert_ne!(take(&dry), take(&guided), "the Knob FX is in the take");
    let mut plain = beat("rs-plain");
    plain.shift_pad(10);
    plain.hit(12, 100);
    assert_ne!(
        take(&plain),
        take(&guided),
        "pad 3 and the effect made a difference"
    );
}

#[test]
fn the_guided_resample_can_replace_the_pads_events_with_the_new_pad_and_undo_it() {
    let mut r = beat("rs-replace");
    by_menu(&mut r, true);
    let ev = &r.m.session.project.sequences[0].events;
    let pads: Vec<u8> = ev.iter().map(|e| e.pad).collect();
    assert!(pads.contains(&12) && pads.contains(&2), "{pads:?}");
    assert!(!pads.contains(&0) && !pads.contains(&1), "{pads:?}");
    assert!(
        r.status().contains("their events now play the new pad"),
        "{}",
        r.status()
    );
    r.shift_tap("minus");
    let pads: Vec<u8> = r.m.session.project.sequences[0]
        .events
        .iter()
        .map(|e| e.pad)
        .collect();
    assert!(
        !pads.contains(&12),
        "undo brings the original events back: {pads:?}"
    );
}

#[test]
fn the_guided_resample_steps_back_and_cancels_without_changing_anything() {
    let mut r = beat("rs-cancel");
    let before = r.m.session.project.clone();
    by_menu_until_dest(&mut r);
    r.tap("b1");
    r.tap("b1");
    r.tap("b1");
    assert_eq!(r.m.screen, ScreenId::Sample);
    assert_eq!(r.m.session.project.sequences, before.sequences);
    assert!(r.m.kit.pads[12].sample.is_none() || before.pads[12] == r.m.session.project.pads[12]);
}

fn by_menu_until_dest(r: &mut Rig) {
    r.tap("help");
    let i = ENTRIES
        .iter()
        .position(|e| e.via == Via::ResamplePads)
        .unwrap();
    menu::run(&mut r.m, i);
    r.hit(0, 100);
    r.tap("b3");
    r.tap("b3");
}

/// The beat with pad B01 playing pad 2's sound on every beat as well.
fn beat_with_bank_b(name: &str) -> Rig {
    let mut r = beat(name);
    r.m.session.project.pads[16] = r.m.session.project.pads[1].clone();
    r.m.kit.pads[16] = r.m.kit.pads[1].clone();
    let q = &mut r.m.session.project.sequences[0];
    for tick in [0, 960, 1920, 2880] {
        q.events.push(NoteEvent::new(tick, 16, 110, 240));
    }
    r.m.sequence_changed(0);
    r.m.flush();
    r.run(0.02);
    r
}

#[test]
fn the_guided_resample_mutes_playing_pads_in_every_bank_and_comes_back_to_the_bank() {
    let mut plain = beat("rs-bank-plain");
    by_menu_with(&mut plain, false, 0);
    let mut banked = beat_with_bank_b("rs-bank-b");
    by_menu_with(&mut banked, false, 0);
    assert_eq!(
        take(&plain),
        take(&banked),
        "B01 was muted for the take like A03"
    );
    assert!(
        !banked.m.session.project.pads[16].params.mute,
        "and unmuted"
    );
    assert!(!banked.m.session.project.pads[2].params.mute);
    assert_eq!(banked.m.bank, 0, "the bank is A again");
    assert!(!banked.m.mute_mode, "MUTE is off again");

    let mut loud = beat_with_bank_b("rs-bank-on");
    loud.shift_pad(10);
    loud.hit(12, 100);
    let mut quiet = beat("rs-bank-off");
    quiet.shift_pad(10);
    quiet.hit(12, 100);
    assert_ne!(take(&loud), take(&quiet), "B01 is heard when not muted");
}
