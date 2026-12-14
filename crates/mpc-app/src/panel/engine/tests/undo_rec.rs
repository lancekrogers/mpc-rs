//! UNDO (SHIFT + −) while recording takes away everything recorded since recording began,
//! every pass of it, keeps what was there before, and recording goes on.

use mpc_core::project::{Metronome, NoteEvent};

use super::{Rig, peak};

#[test]
fn undo_while_recording_removes_every_pass_since_recording_began_and_keeps_recording() {
    let mut r = Rig::bundled();
    r.m.session.project.metronome = Metronome::Off;
    let kept = NoteEvent::new(1920, 3, 110, 240);
    r.m.session.project.sequences[0].events.push(kept.clone());
    r.m.sequence_changed(0);
    r.tap("seq");
    r.tap("seqrecord");
    r.tap("play");
    r.run(0.3);
    assert!(r.m.t().recording);
    r.hit(0, 110);
    r.run(2.2);
    r.hit(1, 110);
    r.run(0.4);
    let notes = |r: &Rig| r.m.session.project.sequences[0].events.len();
    assert_eq!(
        notes(&r),
        3,
        "two passes recorded over the one already there"
    );

    r.shift_tap("minus");
    r.run(0.05);
    assert_eq!(
        r.m.session.project.sequences[0].events,
        vec![kept.clone()],
        "{}",
        r.status()
    );
    assert!(r.m.t().recording, "still recording");
    let loop_after = r.run(2.1);
    assert!(
        peak(&loop_after) > 1e-3,
        "what was there before still plays"
    );
    let mut only_kept = Rig::bundled();
    only_kept.m.session.project.metronome = Metronome::Off;
    only_kept.m.session.project.sequences[0]
        .events
        .push(kept.clone());
    only_kept.m.sequence_changed(0);
    only_kept.tap("seq");
    only_kept.tap("play");
    only_kept.run(0.3 + 2.2 + 0.4 + 0.05);
    let alone = only_kept.run(2.1);
    assert_eq!(
        peak(&loop_after),
        peak(&alone),
        "and nothing recorded since recording began"
    );

    r.hit(2, 110);
    r.run(0.3);
    let pads: Vec<u8> = r.m.session.project.sequences[0]
        .events
        .iter()
        .map(|e| e.pad)
        .collect();
    assert_eq!(pads, vec![3, 2], "what comes after is recorded");
    r.tap("stop");
    r.healthy();
}

#[test]
fn undo_and_redo_name_the_edit_and_its_place_and_menu_lists_them() {
    use crate::panel::engine::menu;
    let mut r = Rig::bundled();
    r.tap("erase");
    r.hit(2, 100);
    r.tap("erase");
    r.hit(3, 100);
    r.shift_tap("minus");
    assert_eq!(r.status(), "undid: erase pad A04 (2 of 2)");
    assert!(r.m.kit.pads[3].sample.is_some());
    r.shift_tap("minus");
    assert_eq!(r.status(), "undid: erase pad A03 (1 of 2)");
    r.shift_tap("minus");
    assert_eq!(
        r.status(),
        "nothing to undo - SHIFT + + redoes 1/2: erase pad A03"
    );
    r.shift_tap("plus");
    assert_eq!(r.status(), "redid: erase pad A03 (1 of 2)");
    assert!(r.m.kit.pads[2].sample.is_none());

    let rows = menu::rows(&r.m);
    let row = |what: &str| {
        rows.iter()
            .find(|(l, _)| l.starts_with(&format!("Fix a mistake: {what}")))
            .unwrap()
            .clone()
    };
    assert_eq!(row("Undo").0, "Fix a mistake: Undo: erase pad A03 (1 of 2)");
    assert_eq!(row("Undo").1, "SHIFT + -");
    assert_eq!(row("Redo").0, "Fix a mistake: Redo: erase pad A04 (2 of 2)");
    let i = menu::ENTRIES.iter().position(|e| e.name == "Redo").unwrap();
    r.tap("help");
    menu::run(&mut r.m, i);
    assert_eq!(r.status(), "redid: erase pad A04 (2 of 2)");
    assert!(r.m.kit.pads[3].sample.is_none());
    r.shift_tap("plus");
    assert_eq!(
        r.status(),
        "nothing to redo - SHIFT + - undoes 2/2: erase pad A04"
    );

    let mut fresh = Rig::bundled();
    fresh.shift_tap("minus");
    assert_eq!(fresh.status(), "nothing to undo: no edits yet");
}
