//! Rec Length SEQ: a take is exactly one pass of the current sequence; while it plays the
//! take waits for the end of the loop.

use super::record_ui::{fake, feed, wait};
use super::{Rig, scratch};
use crate::panel::engine::rec_length;
use crate::panel::engine::screen::ScreenId;

fn studio(name: &str) -> (Rig, mpc_audio::fake::FakeControl) {
    let (sampling, ctl) = fake(44_100, 1);
    let mut r = Rig::project(&scratch(name), false);
    r.m = r.m.with_sampling(sampling);
    r.tap("samplerecord");
    wait(&mut r, |r| {
        r.m.sampling.as_ref().unwrap().status().open.is_some()
    });
    (r, ctl)
}

#[test]
fn k2_seq_records_exactly_one_pass_of_the_sequence_and_is_kept_in_the_project() {
    let (mut r, ctl) = studio("rec-length-seq");
    assert_eq!(r.view().dials["k2"].display, "FREE");
    r.turn("k2", 1);
    assert_eq!(r.view().dials["k2"].display, "SEQ 2.00s");
    assert_eq!(r.m.session.project.rest["record"]["length"], "seq");
    r.tap("sample");
    r.shift_tap("sample");
    assert_eq!(r.m.screen, ScreenId::InputConfig);
    assert_eq!(
        r.view().dials["k2"].display,
        "SEQ 2.00s",
        "one setting for both"
    );
    r.tap("samplerecord");
    let before = r.m.kit.pads[5].sample;
    r.hit(5, 100);
    feed(&ctl, 44_100 * 3, 0.4);
    wait(&mut r, |r| r.m.kit.pads[5].sample != before);
    let s = &r.m.kit.samples[r.m.kit.pads[5].sample.unwrap()];
    assert_eq!(s.l.len(), 88_200, "one bar at 120 BPM");
    assert!(!r.m.t().playing, "the sequence was not started");

    r.turn("k2", -1);
    assert_eq!(r.m.session.project.rest["record"]["length"], "free");
}

#[test]
fn playing_a_seq_take_waits_for_the_end_of_the_loop() {
    let (mut r, ctl) = studio("rec-length-wait");
    r.turn("k2", 1);
    r.tap("play");
    r.run(0.5);
    r.hit(6, 100);
    assert_eq!(rec_length::waiting(&r.m), Some(6));
    let coach = crate::panel::engine::coach::line(&r.m).unwrap();
    assert!(coach.starts_with("Waiting for the loop's end"), "{coach}");
    let tapped = r.now;
    while rec_length::waiting(&r.m).is_some() && r.now - tapped < 3.0 {
        feed(&ctl, 512, 0.3);
        r.run(512.0 / 44_100.0);
    }
    let started = r.now - tapped;
    assert!(
        (started - 1.5).abs() < 0.03,
        "started {started:.3}s after the tap, at the loop's end"
    );
    assert!(
        matches!(
            r.m.sampling.as_ref().unwrap().state(),
            mpc_core::record::RecState::Recording
        ),
        "{}",
        r.status()
    );

    r.tap("stop");
    wait(&mut r, |r| !crate::panel::engine::record::busy(&r.m));
    r.run(0.05);
    r.tap("play");
    r.run(0.3);
    r.hit(7, 100);
    assert_eq!(rec_length::waiting(&r.m), Some(7), "{}", r.status());
    r.hit(7, 100);
    assert_eq!(rec_length::waiting(&r.m), None, "a second tap cancels");
    assert_eq!(r.status(), "take cancelled before it started");
}
