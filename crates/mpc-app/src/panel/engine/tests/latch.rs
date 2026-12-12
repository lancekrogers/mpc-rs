//! ERASE and COPY by taps: the model, then the input layer (mouse, window touch, the
//! touchscreen read directly, keys). The holds are covered where they always were.

use egui::{Event, Key, Modifiers, PointerButton, Pos2, TouchPhase};

use super::seq::record_pads;
use super::sheets::Hands;
use super::{Rig, peak};
use crate::panel::PanelModel;
use crate::panel::engine::latch::{Armed, TIMEOUT, armed};
use crate::panel::engine::screen::ScreenId;
use crate::panel::model::{Light, PanelAction};

fn project_bytes(r: &Rig) -> String {
    r.m.session.project.to_json()
}

#[test]
fn a_tapped_erase_takes_one_pad_and_disarms() {
    let mut r = Rig::bundled();
    let before = project_bytes(&r);
    r.tap("erase");
    assert_eq!(armed(&r.m), Some(Armed::Erase));
    assert_eq!(r.view().light("erase"), Light::Blink);
    let coach = crate::panel::engine::coach::line(&r.m).unwrap();
    assert!(
        coach.starts_with("ERASE armed - tap a pad to erase its sample"),
        "{coach}"
    );
    assert!(r.m.kit.pads[2].sample.is_some());
    r.hit(2, 100);
    assert!(r.m.kit.pads[2].sample.is_none(), "erased");
    assert_eq!(armed(&r.m), None, "one pad only");
    let notice = crate::panel::engine::coach::line(&r.m).unwrap();
    assert!(
        notice.contains("A03 erased") && notice.contains("undo"),
        "{notice}"
    );
    r.run(0.02);
    r.hit(1, 100);
    assert!(r.m.kit.pads[1].sample.is_some(), "the next tap plays");
    assert!(peak(&r.run(0.05)) > 0.05);
    r.tap("coach");
    assert!(r.m.kit.pads[2].sample.is_some(), "the notice undoes it");
    assert_eq!(project_bytes(&r), before, "byte for byte");
    r.healthy();
}

#[test]
fn a_tapped_erase_in_sequence_mode_empties_that_sequence_and_undo_restores_it() {
    let mut r = Rig::bundled();
    record_pads(&mut r, &[(0, 0.13), (2, 1.02)]);
    let before = project_bytes(&r);
    r.tap("seq");
    r.tap("erase");
    let coach = crate::panel::engine::coach::line(&r.m).unwrap();
    assert!(coach.contains("erase that sequence"), "{coach}");
    r.hit(0, 100);
    assert!(r.m.session.project.sequences[0].events.is_empty());
    let notice = crate::panel::engine::coach::line(&r.m).unwrap();
    assert!(notice.starts_with("SEQ 1 erased - tap here"), "{notice}");
    r.tap("coach");
    assert_eq!(r.m.session.project.sequences[0].events.len(), 2);
    assert_eq!(project_bytes(&r), before, "byte for byte");
}

#[test]
fn a_tapped_erase_with_a_held_pad_removes_its_notes_as_the_playhead_passes() {
    let mut r = Rig::bundled();
    record_pads(&mut r, &[(0, 0.13), (2, 1.02)]);
    let before = project_bytes(&r);
    r.tap("play");
    r.run(0.05);
    r.tap("erase");
    let c = r.pad_down(0, 100);
    assert_eq!(armed(&r.m), None);
    r.run(2.1);
    r.pad_up(0, c);
    r.tap("stop");
    r.run(0.05);
    let pads: Vec<u8> = r.m.session.project.sequences[0]
        .events
        .iter()
        .map(|e| e.pad)
        .collect();
    assert_eq!(pads, vec![2], "pad 1's note went, pad 3's stayed");
    r.shift_tap("minus");
    assert_eq!(project_bytes(&r), before, "undo brings it back exactly");
}

#[test]
fn held_erase_with_a_held_pad_removes_its_notes_as_the_playhead_passes() {
    let mut r = Rig::bundled();
    record_pads(&mut r, &[(0, 0.13), (2, 1.02)]);
    let before = project_bytes(&r);
    r.tap("play");
    r.run(0.05);
    r.press("erase");
    let c = r.pad_down(0, 100);
    r.run(2.1);
    r.pad_up(0, c);
    r.release("erase");
    assert_eq!(armed(&r.m), None, "a hold arms nothing");
    r.tap("stop");
    r.run(0.05);
    let pads: Vec<u8> = r.m.session.project.sequences[0]
        .events
        .iter()
        .map(|e| e.pad)
        .collect();
    assert_eq!(pads, vec![2]);
    r.shift_tap("minus");
    assert_eq!(project_bytes(&r), before);
}

#[test]
fn a_tapped_erase_in_step_edit_asks_for_the_pads_events_and_undo_restores_them() {
    let mut r = Rig::bundled();
    record_pads(&mut r, &[(0, 0.13), (2, 1.02)]);
    let before = project_bytes(&r);
    r.shift_tap("seq");
    assert_eq!(r.m.screen, ScreenId::StepEdit);
    r.tap("erase");
    r.hit(2, 100);
    assert_eq!(r.m.ui.step.erase_pad, Some(2), "it asks, as the hold does");
    r.tap("b3");
    let pads: Vec<u8> = r.m.session.project.sequences[0]
        .events
        .iter()
        .map(|e| e.pad)
        .collect();
    assert_eq!(pads, vec![0]);
    r.shift_tap("minus");
    assert_eq!(project_bytes(&r), before);
}

#[test]
fn a_second_erase_back_another_control_or_the_timeout_cancel() {
    let mut r = Rig::bundled();
    r.tap("erase");
    r.tap("erase");
    assert_eq!(armed(&r.m), None, "a second tap");
    assert!(r.status().contains("ERASE cancelled"), "{}", r.status());
    r.hit(2, 100);
    assert!(r.m.kit.pads[2].sample.is_some());

    r.tap("erase");
    r.tap("back");
    assert_eq!(armed(&r.m), None, "Esc is BACK");
    assert_eq!(r.m.screen, ScreenId::Sample, "and only cancels");

    r.tap("erase");
    r.tap("seq");
    assert_eq!(armed(&r.m), None);
    assert_eq!(r.m.screen, ScreenId::Seq, "the other control still acts");
    r.tap("sample");

    r.tap("erase");
    r.now += TIMEOUT + 0.5;
    r.m.tick(r.now);
    assert_eq!(armed(&r.m), None, "timed out");
    assert!(r.status().contains("no pad was tapped"), "{}", r.status());
    r.hit(2, 100);
    assert!(r.m.kit.pads[2].sample.is_some());
}

#[test]
fn a_pad_held_before_erase_was_tapped_does_not_fire_it() {
    let mut r = Rig::bundled();
    let c = r.pad_down(2, 100);
    r.tap("erase");
    r.pad_up(2, c);
    assert!(r.m.kit.pads[2].sample.is_some());
    assert_eq!(
        armed(&r.m),
        Some(Armed::Erase),
        "still waiting for a new tap"
    );
    r.hit(3, 100);
    assert!(r.m.kit.pads[3].sample.is_none());
}

#[test]
fn held_erase_with_a_pad_is_not_a_tap_and_arms_nothing() {
    let mut r = Rig::bundled();
    r.press("erase");
    r.hit(2, 100);
    r.release("erase");
    assert!(r.m.kit.pads[2].sample.is_none());
    assert_eq!(armed(&r.m), None);
    r.press("erase");
    r.now += 0.5;
    r.release("erase");
    assert_eq!(armed(&r.m), None, "a long press is a hold");
}

#[test]
fn a_tapped_copy_takes_a_source_then_a_destination() {
    let mut r = Rig::bundled();
    let before = project_bytes(&r);
    r.shift_tap("erase");
    assert_eq!(armed(&r.m), Some(Armed::Copy(None)));
    r.hit(1, 100);
    assert_eq!(armed(&r.m), Some(Armed::Copy(Some(1))));
    assert!(r.status().contains("COPY pad A02"), "{}", r.status());
    r.hit(1, 100);
    assert_eq!(armed(&r.m), Some(Armed::Copy(Some(1))), "not onto itself");
    r.hit(9, 100);
    assert_eq!(armed(&r.m), None);
    assert_eq!(r.view().pads[9].name, "snare");
    r.run(0.02);
    r.hit(9, 120);
    assert!(peak(&r.run(0.05)) > 0.05, "the copy plays");
    r.shift_tap("minus");
    assert_eq!(project_bytes(&r), before);

    record_pads(&mut r, &[(0, 0.13)]);
    r.tap("seq");
    r.press("shift");
    r.tap("erase");
    r.release("shift");
    r.hit(0, 100);
    r.hit(4, 100);
    assert_eq!(
        r.m.session.project.sequences[4].events,
        r.m.session.project.sequences[0].events
    );
}

fn tapped_then_pad(h: &mut Hands, how: &str) {
    let erase = h.layout.get("erase").unwrap().rect.center();
    let pad = h.layout.pad_rect(2).center();
    match how {
        "mouse" => {
            click(h, erase);
            click(h, pad);
        }
        "touch" => {
            h.tap(erase);
            h.tap(pad);
        }
        "direct" => {
            h.direct_tap(erase);
            h.direct_tap(pad);
        }
        _ => {
            key(h, Key::Backspace);
            key(h, Key::C);
        }
    }
}

fn feed(h: &mut Hands, events: &[Event]) {
    let v = h.view();
    for a in h.input.handle(events, &h.layout, &v) {
        if !matches!(a, PanelAction::Pressure { .. }) {
            h.r.act(a);
        }
    }
}

fn click(h: &mut Hands, pos: Pos2) {
    let button = |pressed| Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    feed(h, &[Event::PointerMoved(pos), button(true)]);
    feed(h, &[button(false)]);
}

fn key(h: &mut Hands, k: Key) {
    let ev = |pressed| Event::Key {
        key: k,
        physical_key: None,
        pressed,
        repeat: false,
        modifiers: Modifiers::NONE,
    };
    feed(h, &[ev(true)]);
    feed(h, &[ev(false)]);
}

#[test]
fn every_input_taps_erase_then_a_pad() {
    for how in ["mouse", "touch", "direct", "keys"] {
        let mut h = Hands::with(Rig::bundled(), [1280.0, 800.0]);
        assert!(h.r.m.kit.pads[2].sample.is_some());
        tapped_then_pad(&mut h, how);
        assert!(h.r.m.kit.pads[2].sample.is_none(), "{how}");
        assert_eq!(armed(&h.r.m), None, "{how}");
    }
}

#[test]
fn a_window_touch_already_on_a_pad_does_not_fire_a_tapped_erase() {
    let mut h = Hands::with(Rig::bundled(), [1280.0, 800.0]);
    let pad = h.layout.pad_rect(2).center();
    let held = Event::Touch {
        device_id: egui::TouchDeviceId(1),
        id: egui::TouchId(77),
        phase: TouchPhase::Start,
        pos: pad,
        force: None,
    };
    feed(&mut h, &[held]);
    let erase = h.layout.get("erase").unwrap().rect.center();
    h.direct_tap(erase);
    assert_eq!(armed(&h.r.m), Some(Armed::Erase));
    let lift = Event::Touch {
        device_id: egui::TouchDeviceId(1),
        id: egui::TouchId(77),
        phase: TouchPhase::End,
        pos: pad,
        force: None,
    };
    feed(&mut h, &[lift]);
    assert!(h.r.m.kit.pads[2].sample.is_some());
}

#[test]
fn the_menu_entries_for_erase_and_copy_arm_them() {
    use crate::panel::engine::menu::{ENTRIES, run};
    let mut r = Rig::bundled();
    let at = |name: &str| {
        ENTRIES
            .iter()
            .position(|e| e.name.starts_with(name))
            .unwrap()
    };
    r.tap("help");
    run(&mut r.m, at("Erase"));
    assert_eq!(armed(&r.m), Some(Armed::Erase));
    r.hit(2, 100);
    assert!(r.m.kit.pads[2].sample.is_none());
    r.tap("help");
    run(&mut r.m, at("Copy"));
    assert_eq!(armed(&r.m), Some(Armed::Copy(None)));
}
