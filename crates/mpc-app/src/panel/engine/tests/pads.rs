use super::{Rig, peak};
use crate::panel::model::{Light, PanelAction};

#[test]
fn a_pad_plays_its_sample_lights_while_sounding_and_selects_itself() {
    let mut r = Rig::bundled();
    assert!(peak(&r.run(0.05)) < 1e-6, "silent before a hit");
    let c = r.pad_down(1, 127);
    let out = r.run(0.05);
    assert!(peak(&out) > 0.05, "the snare sounds: {}", peak(&out));
    let v = r.view();
    assert!(v.pads[1].flash > 0.0, "lit while sounding");
    assert!(v.pads[1].selected);
    assert_eq!(v.pads[1].name, "snare");
    let t = r.text();
    assert!(t.contains("pad: \"A02\", name: \"snare\""), "{t}");
    r.pad_up(1, c);
    let soft = {
        let mut q = Rig::bundled();
        q.hit(1, 30);
        peak(&q.run(0.05))
    };
    assert!(soft < peak(&out) * 0.5, "velocity reaches the mixer");
    r.healthy();
}

#[test]
fn pad_banks_cycle_jump_by_hold_and_reach_all_128_pads() {
    let mut r = Rig::bundled();
    r.tap("padbank");
    assert_eq!(r.view().bank, 1);
    r.shift_tap("padbank");
    assert_eq!(r.view().bank, 0, "SHIFT+PAD BANK goes back");
    r.press("padbank");
    r.hit(7, 100);
    r.release("padbank");
    assert_eq!(r.view().bank, 7, "hold + pad 8 jumps to H without cycling");
    assert!(r.status().contains("bank H"), "{}", r.status());
    r.hit(15, 100);
    assert_eq!(r.m.sel, 127);
    assert!(
        r.status().contains("H16") && r.status().contains("empty"),
        "{}",
        r.status()
    );
    r.tap("padbank");
    assert_eq!(r.view().bank, 0, "H wraps to A");
}

#[test]
fn hold_sample_and_press_a_pad_selects_without_playing() {
    let mut r = Rig::bundled();
    r.press("sample");
    r.hit(3, 127);
    r.release("sample");
    assert_eq!(r.m.sel, 3);
    assert!(peak(&r.run(0.05)) < 1e-6, "nothing played");
    assert!(r.status().contains("A04 selected"), "{}", r.status());
}

#[test]
fn mute_latches_on_a_tap_and_is_momentary_when_held() {
    let mut r = Rig::bundled();
    r.tap("mute");
    assert_eq!(r.view().light("mute"), Light::Lit);
    r.hit(0, 100);
    assert!(r.m.pad(0).mute);
    assert!(r.view().pads[0].muted);
    assert!(peak(&r.run(0.05)) < 1e-6, "a mute press does not play");
    r.tap("mute");
    assert_eq!(r.view().light("mute"), Light::On);
    r.hit(0, 100);
    assert!(peak(&r.run(0.05)) < 1e-6, "muted pad is silent");
    assert!(r.status().contains("muted"), "{}", r.status());
    r.press("mute");
    r.hit(0, 100);
    r.release("mute");
    assert!(!r.m.pad(0).mute, "held MUTE + pad unmutes");
    assert_eq!(
        r.view().light("mute"),
        Light::On,
        "and lets go of mute mode"
    );
    r.hit(2, 100);
    r.hit(3, 100);
    r.tap("mute");
    r.hit(2, 100);
    r.hit(3, 100);
    r.tap("mute");
    r.shift_tap("mute");
    assert!(!r.m.pad(2).mute && !r.m.pad(3).mute, "UNMUTE ALL");
}

#[test]
fn shift_is_held_or_latched_by_a_tap_and_shift_pad_runs_the_printed_function() {
    let mut r = Rig::bundled();
    r.press("shift");
    assert!(r.view().shift);
    r.act(PanelAction::PadDown {
        pad: 0,
        velocity: 100,
        contact: crate::panel::model::Contact::Mouse,
        shift: false,
    });
    r.act(PanelAction::PadUp {
        pad: 0,
        contact: crate::panel::model::Contact::Mouse,
    });
    r.release("shift");
    assert!(!r.view().shift, "a used hold does not latch");
    assert!(r.status().contains("FULL LEVEL on"), "{}", r.status());
    assert!(peak(&r.run(0.05)) < 1e-6, "SHIFT + pad does not play");
    r.tap("shift");
    assert!(r.view().shift, "a quick tap latches");
    r.hit(0, 100);
    assert!(!r.view().shift, "the next control spends it");
    assert!(r.status().contains("FULL LEVEL off"), "{}", r.status());
    r.tap("shift");
    r.tap("shift");
    assert!(!r.view().shift, "a second tap unlatches");
}

#[test]
fn erase_held_with_a_pad_erases_its_sample_and_undo_brings_it_back() {
    let mut r = Rig::bundled();
    r.press("erase");
    r.hit(1, 100);
    r.release("erase");
    assert!(r.m.kit.pads[1].sample.is_none());
    assert!(r.view().pads[1].name.is_empty());
    r.hit(1, 100);
    assert!(r.status().contains("empty"), "{}", r.status());
    r.shift_tap("minus");
    assert_eq!(r.view().pads[1].name, "snare");
    r.run(0.02);
    r.hit(1, 100);
    assert!(peak(&r.run(0.05)) > 0.05, "plays again after undo");
    r.tap("erase");
    assert!(
        r.m.kit.pads[1].sample.is_some(),
        "a tap of ERASE erases nothing"
    );
    r.healthy();
}

#[test]
fn copy_completes_when_shift_and_erase_are_let_go() {
    let mut r = Rig::bundled();
    r.hit(1, 100);
    r.press("shift");
    r.press("erase");
    r.hit(8, 100);
    r.hit(9, 100);
    r.hit(9, 100);
    assert!(r.view().pads[8].color == crate::panel::model::Tone::Red);
    r.release("shift");
    assert!(r.m.copy.is_some(), "still holding ERASE");
    r.release("erase");
    assert!(r.m.copy.is_none());
    assert_eq!(r.view().pads[8].name, "snare");
    assert_ne!(r.view().pads[9].name, "snare", "picked twice is unpicked");
    r.run(0.02);
    r.hit(8, 120);
    assert!(peak(&r.run(0.05)) > 0.05);
}
