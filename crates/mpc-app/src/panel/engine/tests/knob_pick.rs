//! KNOB FX held and the encoder, arrows or wheel turned picks the effect from any screen; a
//! tap still engages and disengages, and one that engages leaves a few seconds to choose with
//! one finger; SHIFT + KNOB FX still opens FX SELECT.

use mpc_core::fx::knob::knob_fx_names;

use super::Rig;
use crate::panel::engine::fx::knob_fx_on;
use crate::panel::engine::screen::ScreenId;
use crate::panel::model::{PanelAction, RowAction};

fn kind(r: &Rig) -> String {
    r.m.session.fx.knob_fx.kind.clone()
}

fn at(r: &Rig) -> usize {
    knob_fx_names().iter().position(|n| *n == kind(r)).unwrap()
}

#[test]
fn holding_knob_fx_and_turning_picks_the_effect_and_leaves_on_or_off_as_it_was() {
    let mut r = Rig::bundled();
    let names = knob_fx_names();
    let start = at(&r);
    assert!(!knob_fx_on(&r.m));
    r.press("knobfx");
    r.turn("encoder", 2);
    let want = names[(start + 2) % names.len()];
    assert_eq!(kind(&r), want);
    assert!(
        r.status().starts_with(&format!("KNOB FX {want} (")),
        "{}",
        r.status()
    );
    r.release("knobfx");
    assert!(!knob_fx_on(&r.m), "holding to choose did not engage it");
    assert_eq!(r.m.screen, ScreenId::Sample, "no page opened");

    r.tap("knobfx");
    assert!(knob_fx_on(&r.m), "a tap engages");
    r.tap("seq");
    r.press("knobfx");
    r.turn("arrows", 1);
    assert_eq!(
        kind(&r),
        names[(start + 1) % names.len()],
        "Up goes back one"
    );
    r.release("knobfx");
    assert!(knob_fx_on(&r.m), "still on");
    assert_eq!(r.m.screen, ScreenId::Seq);
    r.tap("knobfx");
    assert!(!knob_fx_on(&r.m), "a tap disengages");
}

#[test]
fn a_tap_that_engages_leaves_a_few_seconds_to_choose_with_one_finger() {
    let mut r = Rig::bundled();
    let names = knob_fx_names();
    let start = at(&r);
    r.tap("seq");
    r.tap("knobfx");
    assert!(knob_fx_on(&r.m));
    assert!(
        r.status().contains("turn the encoder or press Up/Down now"),
        "{}",
        r.status()
    );
    r.turn("encoder", 1);
    assert_eq!(kind(&r), names[(start + 1) % names.len()]);
    assert!(knob_fx_on(&r.m), "choosing after a tap keeps it on");
    assert!(!r.status().contains("let go"), "{}", r.status());
    r.run(crate::panel::engine::knob_pick::WINDOW - 1.0);
    r.turn("arrows", -1);
    assert_eq!(
        kind(&r),
        names[(start + 2) % names.len()],
        "each turn keeps it open"
    );
    r.run(crate::panel::engine::knob_pick::WINDOW + 0.5);
    r.turn("encoder", 1);
    assert_eq!(
        kind(&r),
        names[(start + 2) % names.len()],
        "then the encoder is its own again"
    );

    r.tap("knobfx");
    assert!(!knob_fx_on(&r.m));
    r.turn("encoder", 1);
    assert_eq!(
        kind(&r),
        names[(start + 2) % names.len()],
        "a tap that disengages leaves none"
    );
    r.tap("knobfx");
    r.tap("play");
    r.turn("encoder", 1);
    assert_eq!(
        kind(&r),
        names[(start + 2) % names.len()],
        "another control ends it"
    );
    r.tap("stop");
    r.tap("knobfx");
    r.tap("knobfx");
    assert!(knob_fx_on(&r.m));
    r.shift_tap("knobfx");
    assert_eq!(r.m.screen, ScreenId::FxSelect);
    r.turn("encoder", 1);
    assert_eq!(
        kind(&r),
        names[(start + 2) % names.len()],
        "on FX SELECT the encoder moves the list, as before"
    );
}

#[test]
fn the_wheel_over_knob_fx_and_list_moves_while_held_step_it_too() {
    let mut r = Rig::bundled();
    let names = knob_fx_names();
    let start = at(&r);
    r.turn("knobfx", 1);
    assert_eq!(kind(&r), names[(start + names.len() - 1) % names.len()]);
    assert!(!knob_fx_on(&r.m), "the wheel alone does not engage it");
    r.tap("inputpick");
    assert_eq!(r.m.screen, ScreenId::Settings);
    r.press("knobfx");
    r.act(PanelAction::Row(RowAction::Move(1)));
    assert_eq!(kind(&r), names[start]);
    r.release("knobfx");
    r.act(PanelAction::Row(RowAction::Move(1)));
    assert_eq!(kind(&r), names[start], "let go, the list moves again");
}

#[test]
fn shift_knob_fx_still_opens_fx_select_and_its_encoder_moves_the_list() {
    let mut r = Rig::bundled();
    let before = kind(&r);
    r.shift_tap("knobfx");
    assert_eq!(r.m.screen, ScreenId::FxSelect);
    let highlight = r.m.ui.fx.at;
    r.turn("encoder", 1);
    assert_eq!(
        kind(&r),
        before,
        "the list moves, the effect waits for a push"
    );
    assert_ne!(r.m.ui.fx.at, highlight);
}
