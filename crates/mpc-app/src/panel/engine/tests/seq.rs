use super::Rig;
use crate::panel::engine::screen::ScreenId;

pub(super) fn record_pads(r: &mut Rig, pads: &[(usize, f64)]) {
    r.tap("seqrecord");
    r.tap("play");
    let mut at = 0.0;
    for &(pad, when) in pads {
        r.run(when - at);
        at = when;
        r.hit(pad, 110);
    }
    r.run(2.0 - at - 0.05);
    r.tap("stop");
    r.run(0.05);
}

#[test]
fn sequence_mode_pads_pick_sequences_and_knobs_set_length_q_swing() {
    let mut r = Rig::bundled();
    r.tap("seq");
    assert_eq!(r.m.screen, ScreenId::Seq);
    r.hit(2, 100);
    r.run(0.02);
    assert_eq!(r.m.t().sequence, 2);
    assert!(r.status().contains("SEQ 3 (empty)"), "{}", r.status());
    assert!(r.text().contains("Sequence 03"), "{}", r.text());
    r.turn("k1", 1);
    assert_eq!(r.m.session.project.sequences[2].bars, 2);
    r.turn("k1", 1);
    assert_eq!(r.m.session.project.sequences[2].bars, 4);
    r.press("shift");
    r.turn("k1", -1);
    r.turn("k2", 1);
    r.turn("k3", 2);
    r.release("shift");
    assert_eq!(
        r.m.session.project.sequences[2].bars, 3,
        "SHIFT+K1 steps one bar"
    );
    assert_eq!(r.m.session.project.time_sig, [5, 4]);
    let k2 = r.m.session.project.q;
    r.turn("k2", -1);
    assert_ne!(r.m.session.project.q, k2);
    r.turn("k3", 4);
    assert_eq!(r.m.session.project.rt_swing, 54.0);
    r.tap("b3");
    assert!(r.m.session.project.rec_quantize);
    r.tap("b2");
    assert_eq!(
        r.m.session.project.bpm_mode,
        mpc_core::project::BpmMode::Seq
    );
    r.press("b1");
    assert!(r.text().contains("title: \"Tempo\""), "{}", r.text());
    r.turn("encoder", 3);
    r.tap("encoder");
    r.turn("encoder", 5);
    r.release("b1");
    assert!(!r.m.ui.seq.bpm_window, "letting go of B1 closes the window");
    assert_eq!(r.m.session.project.sequences[2].bpm, 123.5);
    r.run(0.02);
    assert!(
        r.view().transport.bpm.starts_with("123.5"),
        "{}",
        r.view().transport.bpm
    );
    r.healthy();
}

#[test]
fn sequence_pads_light_with_events_and_queue_while_playing() {
    let mut r = Rig::bundled();
    record_pads(&mut r, &[(0, 0.1), (1, 1.0)]);
    assert_eq!(r.m.session.project.sequences[0].events.len(), 2);
    r.tap("seq");
    let v = r.view();
    assert!(v.pads[0].lit && !v.pads[1].lit, "lit = has events");
    assert_eq!(v.pads[0].name, "SEQ 1");
    r.tap("play");
    r.run(0.1);
    r.hit(1, 100);
    r.run(0.05);
    assert_eq!(r.m.t().queued, Some(1));
    assert!(r.status().contains("queued"), "{}", r.status());
    r.run(2.0);
    assert_eq!(r.m.t().sequence, 1, "switched at the end of SEQ 1");
    r.tap("stop");
    r.turn("encoder", 2);
    r.run(0.02);
    assert!(
        r.view().transport.position.starts_with("001.03"),
        "{}",
        r.view().transport.position
    );
}

#[test]
fn half_double_erase_copy_and_time_correct_edit_the_sequence() {
    let mut r = Rig::bundled();
    record_pads(&mut r, &[(0, 0.13), (2, 1.02)]);
    let ev = r.m.session.project.sequences[0].events.clone();
    assert_eq!(ev.len(), 2);
    r.shift_pad(2);
    assert_eq!(r.m.session.project.sequences[0].bars, 2, "DOUBLE SEQ");
    assert_eq!(r.m.session.project.sequences[0].events.len(), 4);
    r.shift_pad(1);
    assert_eq!(r.m.session.project.sequences[0].bars, 1, "HALF SEQ");
    r.tap("seq");
    r.press("shift");
    r.press("erase");
    r.hit(5, 100);
    r.hit(6, 100);
    r.release("shift");
    r.release("erase");
    for i in [5, 6] {
        assert_eq!(
            r.m.session.project.sequences[i].events,
            r.m.session.project.sequences[0].events,
            "COPY to SEQ {}",
            i + 1
        );
    }
    r.press("erase");
    r.hit(6, 100);
    r.release("erase");
    assert!(
        r.m.session.project.sequences[6].events.is_empty(),
        "ERASE + pad erases the sequence"
    );
    r.shift_pad(13);
    assert_eq!(r.m.screen, ScreenId::TimeCorrect);
    r.tap("b3");
    assert!(r.status().contains("pick pads"), "{}", r.status());
    r.tap("b2");
    r.tap("b3");
    assert_eq!(r.m.screen, ScreenId::Seq);
    let q = r.m.session.project.q.ticks();
    for e in &r.m.session.project.sequences[0].events {
        assert_eq!(e.tick % q, 0, "on the grid: {}", e.tick);
    }
    r.shift_tap("minus");
    assert_eq!(
        r.m.session.project.sequences[0].events, ev,
        "undo the correction"
    );
    r.run(0.1);
    r.healthy();
}

#[test]
fn step_edit_steps_selects_nudges_and_erases_events() {
    let mut r = Rig::bundled();
    record_pads(&mut r, &[(0, 0.0), (3, 0.5)]);
    r.shift_tap("seq");
    assert_eq!(r.m.screen, ScreenId::StepEdit);
    let first = r.m.session.project.sequences[0].events[0].clone();
    r.turn("k3", -10);
    assert_eq!(
        r.m.session.project.sequences[0].events[0].vel,
        first.vel - 10
    );
    r.turn("encoder", 4);
    assert_eq!(r.m.ui.step.step, 4);
    assert!(r.text().contains("A04"), "{}", r.text());
    r.turn("fader", 10);
    assert!(
        r.m.session.project.sequences[0]
            .events
            .iter()
            .any(|e| e.pad == 3 && e.tick != 960 * 2 / 2)
    );
    let tick = |r: &Rig| {
        r.m.session.project.sequences[0]
            .events
            .iter()
            .find(|e| e.pad == 3)
            .map(|e| e.tick)
    };
    let before = tick(&r);
    let volume = r.m.session.project.pads[3].params.volume_db;
    r.set("fader", 0.5);
    r.set("fader", 0.5 + 3.0 / 32.0);
    assert_eq!(
        tick(&r),
        before.map(|t| t + 30),
        "a fader drag nudges the event"
    );
    assert_eq!(r.m.session.project.pads[3].params.volume_db, volume);
    r.tap("b3");
    assert_eq!(
        r.m.session.project.sequences[0].events.len(),
        1,
        "B3 erases the event"
    );
    r.healthy();
}
