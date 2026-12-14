use super::{Rig, peak};

use crate::panel::model::{Light, TransportState};

#[test]
fn seq_rec_arms_play_counts_in_records_and_stop_keeps_the_take() {
    let mut r = Rig::bundled();
    r.m.session.project.count_in = true;
    r.m.configure();
    r.tap("seqrecord");
    r.run(0.02);
    assert_eq!(r.view().transport.state, TransportState::Armed);
    assert_eq!(r.view().light("seqrecord"), Light::Blink, "armed blinks");
    r.hit(0, 100);
    assert!(
        r.status().contains("armed but not playing"),
        "{}",
        r.status()
    );
    r.tap("play");
    r.run(0.6);
    let v = r.view();
    assert_eq!(
        v.transport.state,
        TransportState::CountIn { beat: 2, of: 4 }
    );
    assert_eq!(v.light("seqrecord"), Light::Blink, "count-in blinks");
    r.hit(0, 100);
    assert!(r.status().contains("count-in 2/4"), "{}", r.status());
    r.run(1.5);
    assert_eq!(r.view().transport.state, TransportState::Recording);
    assert_eq!(
        r.view().light("seqrecord"),
        Light::Lit,
        "recording is steady"
    );
    r.hit(2, 110);
    r.run(0.3);
    assert!(
        r.view().transport.position.starts_with("001.0"),
        "{}",
        r.view().transport.position
    );
    r.tap("stop");
    r.run(0.05);
    assert_eq!(r.view().transport.state, TransportState::Stopped);
    assert!(r.status().contains("notes kept"), "{}", r.status());
    let ev = &r.m.session.project.sequences[0].events;
    assert_eq!(ev.len(), 1, "{ev:?}");
    assert_eq!(ev[0].pad, 2);
    r.healthy();
}

#[test]
fn the_status_says_recording_whenever_the_panel_does() {
    let mut r = Rig::bundled();
    r.m.session.project.count_in = true;
    r.m.configure();
    r.tap("seqrecord");
    r.tap("play");
    r.run(2.3);
    assert_eq!(r.view().transport.state, TransportState::Recording);
    assert!(r.status().starts_with("RECORDING SEQ 1"), "{}", r.status());
    r.tap("seqrecord");
    r.run(0.1);
    assert_eq!(r.view().transport.state, TransportState::Playing);
    assert!(!r.status().contains("RECORDING"), "{}", r.status());
    r.tap("seqrecord");
    r.run(0.1);
    assert_eq!(r.view().transport.state, TransportState::Recording);
    assert!(r.status().starts_with("RECORDING SEQ 1"), "{}", r.status());
}

#[test]
fn double_stop_silences_everything() {
    let mut r = Rig::bundled();
    r.m.session.project.pads[0].params.looping = true;
    r.m.kit.pads[0].looping = true;
    r.m.flush();
    r.run(0.02);
    r.hit(0, 127);
    r.run(0.1);
    r.tap("stop");
    r.now += 0.1;
    r.tap("stop");
    r.run(0.1);
    assert!(peak(&r.run(0.05)) < 1e-4, "all sound off");
    assert!(r.status().contains("all sound off"), "{}", r.status());
}

#[test]
fn tap_tempo_metronome_count_in_and_hold_tap_encoder() {
    let mut r = Rig::bundled();
    for i in 0..4 {
        r.now = 10.0 + i as f64 * 0.5;
        r.tap("taptempo");
    }
    assert_eq!(r.m.session.project.bpm, 120.0);
    r.now = 20.0;
    for i in 0..3 {
        r.now = 20.0 + i as f64 * 0.6;
        r.tap("taptempo");
    }
    assert_eq!(r.m.session.project.bpm, 100.0);
    r.run(0.02);
    assert!(
        r.view().transport.bpm.starts_with("100.0"),
        "{}",
        r.view().transport.bpm
    );
    r.now = 30.0;
    r.press("taptempo");
    r.turn("encoder", 5);
    r.release("taptempo");
    assert_eq!(r.m.session.project.bpm, 105.0);
    r.shift_tap("taptempo");
    assert_eq!(
        r.m.session.project.metronome,
        mpc_core::project::Metronome::On
    );
    r.press("shift");
    r.hit(3, 100);
    r.release("shift");
    assert!(r.m.session.project.count_in);
    assert!(r.view().transport.bpm.contains("1234"));
}

#[test]
fn play_continue_and_undo_redo_of_a_take() {
    let mut r = Rig::bundled();
    r.tap("seqrecord");
    r.tap("play");
    r.run(0.1);
    r.hit(1, 100);
    r.run(0.3);
    r.tap("stop");
    r.run(0.05);
    assert_eq!(r.m.session.project.sequences[0].events.len(), 1);
    r.shift_tap("minus");
    assert!(
        r.m.session.project.sequences[0].events.is_empty(),
        "undo the take"
    );
    r.shift_tap("plus");
    assert_eq!(r.m.session.project.sequences[0].events.len(), 1, "redo");
    r.tap("play");
    r.run(0.25);
    r.tap("stop");
    r.run(0.02);
    let at = r.view().transport.position;
    r.shift_tap("play");
    r.run(0.02);
    assert_eq!(r.view().transport.state, TransportState::Playing);
    assert_ne!(
        r.view().transport.position,
        "001.01.000",
        "continue from {at}"
    );
    r.healthy();
}

#[test]
fn note_repeat_latches_holds_and_b_buttons_pick_divisions() {
    let mut r = Rig::bundled();
    r.tap("noterepeat");
    assert!(r.m.note_repeat);
    assert_eq!(r.tab(1), "1/16");
    r.tap("b3");
    assert_eq!(r.m.division, mpc_core::timing::Division::Q32);
    r.press("shift");
    assert_eq!(r.tab(0), "1/8T");
    r.tap("b1");
    r.release("shift");
    assert_eq!(r.m.division, mpc_core::timing::Division::Q8T);
    r.tap("seqrecord");
    r.tap("play");
    r.run(0.05);
    let c = r.pad_down(4, 100);
    r.run(1.0);
    r.pad_up(4, c);
    r.tap("stop");
    r.run(0.05);
    let n = r.m.session.project.sequences[0].events.len();
    assert!(
        (5..=7).contains(&n),
        "1/8T repeats while held, recorded: {n}"
    );
    r.tap("noterepeat");
    assert!(!r.m.note_repeat);
    r.press("noterepeat");
    r.now += 1.0;
    r.release("noterepeat");
    assert!(!r.m.note_repeat, "a long hold is momentary");
}
