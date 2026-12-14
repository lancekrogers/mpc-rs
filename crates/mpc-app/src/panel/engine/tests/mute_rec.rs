//! MUTE taps while SEQ RECORD runs are recorded into the sequence and replayed; ERASE + MUTE
//! erases them; a sequence without them plays as before.

use mpc_core::project::{AutoParam, Metronome, NoteEvent};

use super::{Rig, peak};
use crate::panel::engine::screen::ScreenId;

const BEAT: u32 = 960;

fn four_on_the_floor() -> Rig {
    let mut r = Rig::bundled();
    r.m.session.project.metronome = Metronome::Off;
    for b in 0..4 {
        r.m.session.project.sequences[0]
            .events
            .push(NoteEvent::new(b * BEAT, 0, 120, 240));
    }
    r.m.sequence_changed(0);
    r.run(0.02);
    r
}

/// One pass from the top, stopped first: the audio of each beat's first 0.12 s.
fn beats(r: &mut Rig) -> Vec<f32> {
    r.tap("stop");
    r.run(0.05);
    r.tap("play");
    let pass = r.run(2.0);
    (0..4)
        .map(|b| {
            let at = (b as f64 * 0.5 * super::RATE as f64) as usize * 2;
            peak(&pass[at..at + (0.12 * super::RATE as f64) as usize * 2])
        })
        .collect()
}

fn mutes(r: &Rig) -> Vec<(u8, f64)> {
    r.m.session.project.sequences[0]
        .automation
        .iter()
        .filter(|a| a.param == AutoParam::Mute)
        .map(|a| (a.pad, a.value))
        .collect()
}

fn record_a_mute(r: &mut Rig) {
    r.tap("seq");
    r.tap("seqrecord");
    r.tap("play");
    r.run(0.6);
    assert!(r.m.t().recording);
    assert_eq!(r.m.screen, ScreenId::Seq);
    r.tap("mute");
    r.hit(0, 100);
    assert!(
        r.status().contains("muted - recorded into SEQ 1"),
        "{}",
        r.status()
    );
    r.run(0.6);
    r.hit(0, 100);
    r.tap("mute");
    r.run(0.9);
    r.tap("seqrecord");
}

#[test]
fn mute_taps_while_recording_are_replayed_and_lit() {
    let mut r = four_on_the_floor();
    let before = beats(&mut r);
    assert!(before.iter().all(|&p| p > 0.05), "{before:?}");

    record_a_mute(&mut r);
    assert_eq!(mutes(&r), vec![(0, 1.0), (0, 0.0)]);
    assert!(!r.m.session.project.pads[0].params.mute, "unmuted again");

    let after = beats(&mut r);
    assert!(
        after[0] > 0.05 && after[1] > 0.05 && after[3] > 0.05,
        "{after:?}"
    );
    assert!(
        after[2] < 1e-3,
        "beat 3 falls inside the recorded mute: {after:?}"
    );

    r.tap("stop");
    r.run(0.05);
    r.tap("sample");
    r.tap("play");
    r.run(1.0);
    assert!(r.view().pads[0].muted, "the replayed mute shows on the pad");
    r.tap("stop");
    r.run(0.05);
    assert!(!r.view().pads[0].muted, "STOP puts the pad back as it was");
    r.healthy();
}

#[test]
fn erase_and_mute_erases_the_recorded_mutes_and_undo_brings_them_back() {
    let mut r = four_on_the_floor();
    record_a_mute(&mut r);
    r.tap("stop");
    r.run(0.05);
    let recorded = r.m.session.project.to_json();
    r.press("erase");
    r.tap("mute");
    r.release("erase");
    assert!(!r.m.mute_mode, "MUTE was taken by ERASE");
    assert_eq!(
        crate::panel::engine::coach::line(&r.m).unwrap(),
        "Erase the recorded mutes? B3 Do It, B1 Cancel"
    );
    match r.view().gfx {
        Some(crate::panel::gfx::Screen::Popup { popup, .. }) => {
            assert_eq!(
                (popup.title.as_str(), popup.value.as_str()),
                ("Erase Mutes", "SEQ 01?")
            );
        }
        other => panic!("the display asks: {other:?}"),
    }
    r.tap("b3");
    assert!(mutes(&r).is_empty());
    let after = beats(&mut r);
    assert!(after.iter().all(|&p| p > 0.05), "{after:?}");
    r.tap("stop");
    r.shift_tap("minus");
    assert_eq!(r.status(), "undid: erase mute automation in SEQ 1 (2 of 2)");
    assert_eq!(r.m.session.project.to_json(), recorded);

    r.tap("erase");
    r.tap("mute");
    assert_eq!(
        crate::panel::engine::coach::line(&r.m).unwrap(),
        "Erase the recorded mutes? B3 Do It, B1 Cancel",
        "a tapped ERASE then MUTE asks too"
    );
    r.tap("b1");
    assert_eq!(mutes(&r).len(), 2);
}

#[test]
fn a_tap_on_a_pad_a_replayed_mute_holds_unmutes_it() {
    let mut r = four_on_the_floor();
    record_a_mute(&mut r);
    r.tap("stop");
    r.run(0.05);
    r.tap("sample");
    r.tap("mute");
    r.tap("play");
    r.run(0.8);
    assert!(r.view().pads[0].muted, "the replayed mute holds A01");
    assert!(!r.m.kit.pads[0].mute, "the app's own flag is off");
    r.hit(0, 100);
    assert!(r.status().starts_with("pad A01 unmuted"), "{}", r.status());
    r.run(0.05);
    assert!(!r.view().pads[0].muted, "{}", r.status());
    r.healthy();
}

#[test]
fn recorded_mutes_are_saved_and_read_back() {
    let mut r = four_on_the_floor();
    record_a_mute(&mut r);
    let json = r.m.session.project.to_json();
    assert!(json.contains("\"param\":\"mute\""), "{json}");
    let back = mpc_core::project::Project::from_json(&json).unwrap();
    assert_eq!(
        back.sequences[0].automation,
        r.m.session.project.sequences[0].automation
    );
}
