//! COPY with or without the pad's events, tapped and held, and its undo.

use mpc_core::project::NoteEvent;

use super::Rig;
use crate::panel::engine::latch::{Armed, armed};

fn with_events() -> Rig {
    let mut r = Rig::bundled();
    let seq = &mut r.m.session.project.sequences[0];
    seq.insert(NoteEvent::new(0, 0, 100, 240));
    let mut sliced = NoteEvent::new(960, 0, 90, 120);
    sliced.slice = Some(1);
    seq.insert(sliced);
    seq.insert(NoteEvent::new(480, 2, 70, 240));
    r.m.session.project.pads[0].chop.on = true;
    r.m.session.project.pads[0].chop.points = vec![0.0, 0.5];
    r.m.sequence_changed(0);
    r
}

fn of_pad(r: &Rig, pad: u8) -> Vec<(u32, u8, u32, Option<u8>)> {
    r.m.session.project.sequences[0]
        .events
        .iter()
        .filter(|e| e.pad == pad)
        .map(|e| (e.tick, e.vel, e.dur, e.slice))
        .collect()
}

#[test]
fn a_tapped_copy_with_events_takes_the_pads_notes_and_undo_restores_every_byte() {
    let mut r = with_events();
    let before = r.m.session.project.to_json();
    r.shift_tap("erase");
    assert_eq!(armed(&r.m), Some(Armed::Copy(None)));
    assert_eq!(
        (r.tab(0), r.tab(1)),
        ("SAMPLE ONLY".into(), "+ EVENTS".into())
    );
    r.tap("b2");
    assert_eq!(armed(&r.m), Some(Armed::Copy(None)), "B2 keeps COPY armed");
    assert!(r.status().contains("events in SEQ 1"), "{}", r.status());
    r.hit(0, 100);
    let coach = crate::panel::engine::coach::line(&r.m).unwrap();
    assert!(coach.contains("with events"), "{coach}");
    r.hit(2, 100);
    assert_eq!(armed(&r.m), None);
    assert_eq!(of_pad(&r, 2), of_pad(&r, 0), "pad 3's own event gave way");
    assert_eq!(of_pad(&r, 2).len(), 2);
    assert_eq!(
        r.m.session.project.pads[2].sample,
        r.m.session.project.pads[0].sample
    );
    assert!(
        r.status().contains("with its 2 events in SEQ 1"),
        "{}",
        r.status()
    );

    r.shift_tap("minus");
    assert_eq!(r.status(), "undid: copy pad A01 with events (1 of 1)");
    assert_eq!(r.m.session.project.to_json(), before, "byte for byte");
    assert_eq!(
        r.m.kit.pads[2].sample,
        Rig::bundled().m.kit.pads[2].sample,
        "the kit plays the old sample again"
    );
}

#[test]
fn a_copy_is_the_sample_only_unless_b2_is_chosen() {
    let mut r = with_events();
    r.shift_tap("erase");
    r.tap("b2");
    r.tap("b1");
    r.hit(0, 100);
    r.hit(2, 100);
    assert_eq!(
        of_pad(&r, 2),
        vec![(480, 70, 240, None)],
        "events untouched"
    );
    assert_eq!(
        r.m.session.project.pads[2].sample,
        r.m.session.project.pads[0].sample
    );

    r.shift_tap("erase");
    r.hit(0, 100);
    r.hit(3, 100);
    assert!(of_pad(&r, 3).is_empty(), "a new copy starts at sample only");
}

#[test]
fn a_held_copy_takes_b2_with_shift_and_erase_down() {
    let mut r = with_events();
    r.hit(0, 100);
    r.press("shift");
    r.press("erase");
    assert_eq!(r.tab(1), "+ EVENTS");
    r.tap("b2");
    r.hit(4, 100);
    r.hit(5, 100);
    r.release("erase");
    r.release("shift");
    assert_eq!(of_pad(&r, 4), of_pad(&r, 0));
    assert_eq!(of_pad(&r, 5), of_pad(&r, 0));
    assert_eq!(
        r.status(),
        "copied pad A01 to 2 pads with its 2 events in SEQ 1 (SHIFT + - undoes)"
    );
}
