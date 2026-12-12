//! UNDO (SHIFT + −) while recording takes away everything recorded since recording began,
//! every pass of it, and recording goes on.

use mpc_core::project::Metronome;

use super::{Rig, peak};

#[test]
fn undo_while_recording_removes_every_pass_since_recording_began_and_keeps_recording() {
    let mut r = Rig::bundled();
    r.m.session.project.metronome = Metronome::Off;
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
    assert_eq!(notes(&r), 2, "two passes recorded");

    r.shift_tap("minus");
    r.run(0.05);
    assert_eq!(notes(&r), 0, "{}", r.status());
    assert!(r.m.t().recording, "still recording");
    let loop_after = r.run(2.1);
    assert!(peak(&loop_after) < 1e-4, "the engine plays none of it");

    r.hit(2, 110);
    r.run(0.3);
    let pads: Vec<u8> = r.m.session.project.sequences[0]
        .events
        .iter()
        .map(|e| e.pad)
        .collect();
    assert_eq!(pads, vec![2], "what comes after is recorded");
    r.tap("stop");
    r.healthy();
}
