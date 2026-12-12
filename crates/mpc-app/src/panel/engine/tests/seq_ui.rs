//! Sequence Mode, Time Correct and Step Edit controls, and the sequence tools on the pads.

use mpc_core::seqedit::time_correct;
use mpc_core::timing::Division;

use super::{Rig, peak};
use crate::panel::engine::screen::{ScreenId, button_for};
use crate::panel::gfx;
use crate::panel::model::{Light, PanelAction, TransportState};

fn record(r: &mut Rig, hits: &[(usize, f64)]) {
    r.tap("seqrecord");
    r.tap("play");
    let mut at = 0.0;
    for &(pad, when) in hits {
        r.run(when - at);
        at = when;
        r.hit(pad, 110);
    }
    r.run(2.0 - at - 0.05);
    r.tap("stop");
    r.run(0.05);
}

fn events(r: &Rig) -> Vec<(u32, u8, u8)> {
    r.m.session.project.sequences[r.m.t().sequence]
        .events
        .iter()
        .map(|e| (e.tick, e.pad, e.vel))
        .collect()
}

fn turn_shift(r: &mut Rig, control: &'static str, steps: i32) {
    r.act(PanelAction::Turn {
        control,
        steps,
        shift: true,
    });
}

fn button(r: &Rig, b: usize) -> String {
    button_for(&r.m, b, false).map_or(String::new(), |x| x.label)
}

fn flashes(r: &mut Rig, pad: usize, seconds: f64) -> Vec<f32> {
    let mut out = Vec::new();
    for _ in 0..(seconds / 0.05) as usize {
        r.run(0.05);
        out.push(r.view().pads[pad].flash);
    }
    out
}

#[test]
fn shift_pad_6_and_7_halve_and_double_the_speed_of_the_sequence() {
    let mut r = Rig::bundled();
    record(&mut r, &[(0, 0.2), (1, 1.0)]);
    let before = events(&r);
    assert_eq!(before.len(), 2);
    let bars = r.m.session.project.sequences[0].bars;
    r.shift_pad(5);
    assert!(r.status().contains("HALF SPEED"), "{}", r.status());
    assert_eq!(r.m.session.project.sequences[0].bars, bars * 2);
    let half = events(&r);
    assert_eq!(
        half.iter().map(|e| e.0).collect::<Vec<_>>(),
        before.iter().map(|e| e.0 * 2).collect::<Vec<_>>(),
        "every event takes twice as long to come"
    );
    assert_eq!(half.iter().map(|e| e.1).collect::<Vec<_>>(), [0, 1]);
    r.shift_pad(6);
    assert!(r.status().contains("DOUBLE SPEED"), "{}", r.status());
    assert_eq!(r.m.session.project.sequences[0].bars, bars);
    assert_eq!(events(&r), before, "double speed undoes half speed");
    r.shift_pad(6);
    assert_eq!(r.m.session.project.sequences[0].bars, 1, "at least a bar");
    let fast = events(&r);
    assert!(
        fast[1].0.abs_diff(before[1].0 / 2) <= 1 && fast[0].0.abs_diff(before[0].0 / 2) <= 1,
        "{fast:?} vs {before:?}"
    );
    r.shift_tap("minus");
    assert_eq!(events(&r), before, "undo");
    assert!(peak(&r.run(0.05)) < 1e-6, "SHIFT + pad does not play");
}

#[test]
fn shift_pad_10_toggles_record_quantize() {
    let mut r = Rig::bundled();
    let was = r.m.session.project.rec_quantize;
    r.shift_pad(9);
    assert_eq!(r.m.session.project.rec_quantize, !was);
    assert!(r.m.session.dirty);
    assert!(r.status().contains("REC QUANTIZE"), "{}", r.status());
    r.tap("seq");
    assert_eq!(
        r.m.session.project.rec_quantize, !was,
        "B3 on the Sequence screen shows the same setting"
    );
    assert_eq!(r.view().light("b3") == Light::Lit, !was);
    r.shift_pad(9);
    assert_eq!(r.m.session.project.rec_quantize, was);
    assert!(r.status().contains("REC QUANTIZE"), "{}", r.status());
}

#[test]
fn a_queued_sequence_pad_blinks_while_the_playing_one_stays_lit() {
    let mut r = Rig::bundled();
    r.tap("seq");
    r.tap("play");
    r.run(0.1);
    r.hit(1, 100);
    r.run(0.02);
    assert_eq!(r.m.t().queued, Some(1));
    let mut queued = Vec::new();
    let mut playing = Vec::new();
    for _ in 0..30 {
        r.run(0.05);
        queued.push(r.view().pads[1].flash);
        playing.push(r.view().pads[0].flash);
    }
    assert!(
        queued.iter().any(|f| *f > 0.0) && queued.contains(&0.0),
        "the queued pad blinks: {queued:?}"
    );
    assert!(playing.iter().all(|f| *f > 0.0), "the playing one is solid");
}

#[test]
fn the_selected_sequence_flashes_while_stopped_and_is_solid_while_playing() {
    let mut r = Rig::bundled();
    r.tap("seq");
    let stopped = flashes(&mut r, 0, 1.5);
    assert!(
        stopped.iter().any(|f| *f > 0.0) && stopped.contains(&0.0),
        "flashing while stopped: {stopped:?}"
    );
    assert!(r.view().pads[1].flash == 0.0, "only the selected one");
    r.tap("play");
    r.run(0.1);
    let playing = flashes(&mut r, 0, 1.0);
    assert!(playing.iter().all(|f| *f > 0.0), "solid while playing");
    r.tap("stop");
    r.run(0.1);
    let again = flashes(&mut r, 0, 1.5);
    assert!(again.contains(&0.0), "flashes again when stopped");
}

#[test]
fn seq_and_sample_held_together_keep_the_sequence_display_with_sample_pads() {
    let mut r = Rig::bundled();
    r.press("sample");
    assert_eq!(r.m.screen, ScreenId::Sample);
    r.press("seq");
    assert_eq!(r.m.screen, ScreenId::Seq);
    assert!(r.m.ui.seq.sample_seq);
    assert!(r.status().contains("SAMPLE/SEQ"), "{}", r.status());
    r.release("seq");
    r.release("sample");
    assert_eq!(r.m.screen, ScreenId::Seq, "still the Sequence display");
    let v = r.view();
    assert_eq!(v.pads[1].name, "snare", "the pads are the samples");
    assert_eq!(v.light("seq"), Light::Blink);
    assert!(r.text().contains("Sequence"), "{}", r.text());
    r.hit(1, 120);
    assert!(peak(&r.run(0.05)) > 0.05, "the pad plays its sample");
    assert_eq!(r.m.t().sequence, 0, "and does not pick a sequence");
    assert_eq!(r.m.t().queued, None);

    r.tap("seq");
    assert!(!r.m.ui.seq.sample_seq);
    r.hit(2, 100);
    r.run(0.02);
    assert_eq!(
        r.m.t().sequence,
        2,
        "SEQ alone brings the sequence pads back"
    );

    r.press("seq");
    r.press("sample");
    assert_eq!(r.m.screen, ScreenId::Seq, "either order");
    assert!(r.m.ui.seq.sample_seq);
    r.release("sample");
    r.release("seq");
    assert_eq!(r.view().pads[0].name, "kick");
}

#[test]
fn both_buttons_flash_while_sample_seq_is_engaged() {
    let mut r = Rig::bundled();
    r.press("sample");
    r.press("seq");
    r.release("seq");
    r.release("sample");
    assert!(r.m.ui.seq.sample_seq);
    assert_eq!(r.view().light("seq"), Light::Blink);
    assert_eq!(r.view().light("sample"), Light::Blink);
}

#[test]
fn shift_encoder_moves_the_playhead_by_q_and_plain_by_a_beat() {
    let mut r = Rig::bundled();
    r.tap("seq");
    let q = r.m.session.project.q.ticks();
    let at = |tick: u32| format!("001.{:02}.{:03}", tick / 960 + 1, tick % 960);
    r.act(PanelAction::Turn {
        control: "encoder",
        steps: 3,
        shift: true,
    });
    r.run(0.02);
    assert_eq!(r.view().transport.position, at(3 * q));
    assert!(r.status().contains("playhead +3"), "{}", r.status());
    r.act(PanelAction::Turn {
        control: "encoder",
        steps: -1,
        shift: true,
    });
    r.run(0.02);
    assert_eq!(r.view().transport.position, at(2 * q));
    r.turn("encoder", 1);
    r.run(0.02);
    assert_eq!(r.view().transport.position, at(2 * q + 960), "a beat");
}

#[test]
fn a_note_on_pad_records_how_long_it_was_held() {
    let mut r = Rig::bundled();
    r.hit(0, 100);
    r.shift_tap("chop");
    assert!(r.m.pad(0).note_on);
    r.tap("seqrecord");
    r.tap("play");
    r.run(0.25);
    let c = r.pad_down(0, 110);
    r.run(0.5);
    r.pad_up(0, c);
    r.run(0.2);
    r.hit(1, 110);
    r.run(0.1);
    r.tap("stop");
    r.run(0.05);
    let seq = &r.m.session.project.sequences[0];
    let held = seq.events.iter().find(|e| e.pad == 0).expect("recorded");
    let tapped = seq.events.iter().find(|e| e.pad == 1).expect("recorded");
    assert!(
        (860..=1060).contains(&held.dur),
        "half a second at 120 BPM is 960 ticks: {}",
        held.dur
    );
    assert!(
        tapped.dur <= 240 && held.dur > tapped.dur * 3,
        "a one-shot is a short tap: {}",
        tapped.dur
    );
    r.run(0.1);
    r.tap("play");
    let out = r.run(1.0);
    assert!(peak(&out) > 0.05);
    r.healthy();
}

fn time_correct_rig() -> Rig {
    let mut r = Rig::bundled();
    record(&mut r, &[(0, 0.13), (2, 0.31), (0, 0.55)]);
    assert_eq!(events(&r).len(), 3);
    r.shift_pad(13);
    assert_eq!(r.m.screen, ScreenId::TimeCorrect);
    r
}

#[test]
fn time_correct_k1_sets_q_and_it_is_the_one_sequence_mode_shows() {
    let mut r = time_correct_rig();
    assert_eq!(r.view().dials["k1"].label, "Q");
    let start = r.m.session.project.q;
    assert_eq!(start, Division::Q16);
    r.turn("k1", -1);
    assert_eq!(r.m.session.project.q, Division::Q8T);
    assert_eq!(r.view().dials["k1"].display, Division::Q8T.name());
    assert!(r.text().contains(Division::Q8T.name()), "the big Q readout");
    r.turn("k1", -1);
    assert_eq!(r.m.session.project.q, Division::Q8);
    r.hit(0, 100);
    r.tap("b3");
    assert_eq!(r.m.screen, ScreenId::Seq);
    for (tick, pad, _) in events(&r) {
        if pad == 0 {
            assert_eq!(tick % 480, 0, "Do It snaps to the 1/8 grid: {tick}");
        }
    }
    assert_eq!(
        r.view().dials["k2"].display,
        Division::Q8.name(),
        "Sequence Mode's Q is the same"
    );
    r.turn("k2", 1);
    r.shift_pad(13);
    assert_eq!(r.view().dials["k1"].display, r.m.session.project.q.name());
    assert_ne!(r.m.session.project.q, Division::Q8);
}

#[test]
fn time_correct_k2_shifts_the_events_it_applies_to() {
    let mut r = time_correct_rig();
    let before = r.m.session.project.sequences[0].clone();
    assert_eq!(r.view().dials["k2"].label, "SHIFT");
    r.turn("k2", 3);
    assert_eq!(r.view().dials["k2"].display, "+15");
    r.hit(0, 100);
    r.tap("b3");
    let after = r.m.session.project.sequences[0].clone();
    let want = time_correct(
        &before,
        Some(&[0]),
        Division::Q16,
        15.0,
        r.m.session.project.swing,
        r.m.session.project.time_sig,
    );
    assert_eq!(after.events, want.events);
    for e in after.events.iter().filter(|e| e.pad == 0) {
        assert_eq!(e.tick % 240, 15, "on the grid, then 15 ticks later");
    }
    let untouched = |s: &mpc_core::project::Sequence| {
        s.events
            .iter()
            .filter(|e| e.pad == 2)
            .map(|e| e.tick)
            .collect::<Vec<_>>()
    };
    assert_eq!(untouched(&after), untouched(&before), "only the picked pad");
    r.shift_pad(13);
    assert_eq!(r.view().dials["k2"].display, "+0", "starts again at zero");
    turn_shift(&mut r, "k2", 3);
    assert_eq!(r.view().dials["k2"].display, "+3", "SHIFT is the fine step");
    turn_shift(&mut r, "k2", -1000);
    assert_eq!(r.view().dials["k2"].display, "-240");
}

#[test]
fn time_correct_k3_sets_the_swing_that_note_repeat_also_uses() {
    let mut r = time_correct_rig();
    let before = r.m.session.project.sequences[0].clone();
    assert_eq!(r.view().dials["k3"].label, "SWING");
    let was = r.m.session.project.swing;
    r.turn("k3", 16);
    assert_eq!(r.m.session.project.swing, was + 16.0);
    assert_eq!(r.view().dials["k3"].display, format!("{}%", was + 16.0));
    assert_eq!(
        r.m.session.project.rt_swing, 50.0,
        "RT Swing is a different value"
    );
    assert!(r.status().contains("Note Repeat"), "{}", r.status());
    r.tap("b2");
    r.tap("b3");
    let want = time_correct(
        &before,
        None,
        Division::Q16,
        0.0,
        was + 16.0,
        r.m.session.project.time_sig,
    );
    assert_eq!(r.m.session.project.sequences[0].events, want.events);
    assert_ne!(
        r.m.session.project.sequences[0].events, before.events,
        "swing moved events"
    );
    let cfg = mpc_core::seq::SeqConfig::of(&r.m.session.project);
    assert_eq!(cfg.swing, was + 16.0, "the engine's swing is this one");
    r.tap("seq");
    assert_eq!(
        r.view().dials["k3"].display,
        "50%",
        "RT swing is separate in Sequence Mode"
    );
    r.turn("k3", 4);
    assert_eq!(r.m.session.project.swing, was + 16.0);
    assert_eq!(r.m.session.project.rt_swing, 54.0);
}

#[test]
fn swing_set_in_time_correct_changes_when_note_repeat_hits_fall() {
    let onsets = |swing_turns: i32| {
        let mut r = Rig::bundled();
        r.shift_pad(13);
        r.turn("k3", swing_turns);
        r.tap("b1");
        r.tap("sample");
        r.press("noterepeat");
        let c = r.pad_down(8, 127);
        let out = r.run(1.5);
        r.pad_up(8, c);
        let mut at = Vec::new();
        let mut quiet = 10_000usize;
        for (i, v) in out.iter().step_by(2).enumerate() {
            if v.abs() > 0.01 && quiet > 1500 {
                at.push(i);
            }
            quiet = if v.abs() > 0.01 { 0 } else { quiet + 1 };
        }
        at
    };
    let gaps = |x: &[usize]| x.windows(2).map(|w| w[1] - w[0]).collect::<Vec<_>>();
    let straight = gaps(&onsets(0));
    let swung = gaps(&onsets(16));
    assert!(
        straight.len() >= 4 && swung.len() >= 4,
        "{straight:?} {swung:?}"
    );
    let spread = |g: &[usize]| g.iter().max().unwrap() - g.iter().min().unwrap();
    assert!(spread(&straight) < 400, "even repeats: {straight:?}");
    assert!(spread(&swung) > 1500, "swung repeats: {swung:?}");
}

#[test]
fn time_correct_b1_cancels_and_changes_nothing() {
    let mut r = time_correct_rig();
    let before = events(&r);
    r.turn("k1", 1);
    r.turn("k2", 4);
    r.hit(0, 100);
    r.tap("b2");
    assert!(r.m.ui.seq.tc_all);
    assert_eq!(button(&r, 0), "CANCEL");
    r.tap("b1");
    assert_eq!(r.m.screen, ScreenId::Seq);
    assert_eq!(events(&r), before);
    r.shift_pad(13);
    assert_eq!(events(&r), before, "nothing was kept");
    assert!(!r.m.ui.seq.tc_all && r.m.ui.seq.tc_pads.is_empty());
    assert_eq!(r.m.ui.seq.tc_shift, 0);
}

#[test]
fn picked_pads_are_lit_and_highlighted_on_time_correct() {
    let mut r = time_correct_rig();
    let cell = |r: &Rig, i: usize| match r.view().gfx {
        Some(gfx::Screen::Grid(g)) => g.cells[i].state,
        other => panic!("Time Correct is a grid, got {other:?}"),
    };
    assert_eq!(cell(&r, 0), gfx::CellState::Off);
    assert!(r.view().pads[0].lit, "a pad with events is lit");
    assert!(!r.view().pads[5].lit && !r.view().pads[0].selected);
    r.hit(5, 100);
    assert!(r.view().pads[5].selected && r.view().pads[5].lit);
    assert!(r.view().pads[5].flash > 0.0);
    assert_eq!(cell(&r, 5), gfx::CellState::On);
    assert_eq!(cell(&r, 4), gfx::CellState::Off);
    assert!(r.status().contains("1 pad"), "{}", r.status());
    r.hit(5, 100);
    assert!(!r.view().pads[5].selected && !r.view().pads[5].lit);
    assert_eq!(cell(&r, 5), gfx::CellState::Off);
    r.tap("b2");
    for i in 0..16 {
        assert!(r.view().pads[i].selected, "B2 picks every pad");
        assert_eq!(cell(&r, i), gfx::CellState::On);
    }
    assert_eq!(r.view().light("b2"), Light::Lit);
    r.tap("b2");
    assert!(!r.view().pads[3].selected);
    assert_eq!(r.view().light("b2"), Light::On);
}

fn step_rig() -> Rig {
    let mut r = Rig::bundled();
    record(&mut r, &[(0, 0.05), (3, 0.09), (1, 0.5)]);
    assert_eq!(events(&r).len(), 3);
    r.shift_tap("seq");
    assert_eq!(r.m.screen, ScreenId::StepEdit);
    r
}

fn picked(r: &Rig) -> Option<usize> {
    match r.view().gfx {
        Some(gfx::Screen::StepEdit(s)) => s.selected,
        other => panic!("Step Edit draws its own screen, got {other:?}"),
    }
}

#[test]
fn step_edit_minus_plus_pick_an_event_on_the_step() {
    let mut r = step_rig();
    assert_eq!(picked(&r), Some(0));
    r.tap("plus");
    assert_eq!(picked(&r), Some(1), "the second event of the step");
    r.turn("k3", -10);
    let ev = events(&r);
    assert_eq!(ev[1].2, 100, "K3 edits the picked event");
    assert_eq!(ev[0].2, 110, "and not the other");
    r.tap("plus");
    assert_eq!(picked(&r), Some(1), "no further event on this step");
    r.tap("minus");
    assert_eq!(picked(&r), Some(0));
    r.tap("minus");
    assert_eq!(picked(&r), Some(0));
    r.turn("k3", 5);
    assert_eq!(events(&r)[0].2, 115);
    let later = events(&r)[2].0 / 240;
    r.turn("encoder", later as i32 - r.m.ui.step.step as i32);
    assert_eq!(picked(&r), Some(2), "the next step's event");
    r.tap("plus");
    assert_eq!(picked(&r), Some(2));
    assert!(r.m.session.dirty);
}

#[test]
fn step_edit_a_pad_picks_its_event_and_plays() {
    let mut r = step_rig();
    assert_eq!(picked(&r), Some(0));
    r.hit(3, 100);
    assert_eq!(picked(&r), Some(1), "pad 4's event on the step");
    assert!(peak(&r.run(0.05)) > 0.05, "and the pad plays");
    r.run(0.5);
    r.hit(0, 100);
    assert_eq!(picked(&r), Some(0));
    r.run(0.5);
    r.hit(7, 100);
    assert_eq!(
        picked(&r),
        Some(0),
        "a pad with no event here leaves the pick"
    );
    assert_eq!(events(&r).len(), 3, "playing does not record");
    r.turn("k3", 1);
    assert_eq!(events(&r)[0].2, 111);
}

#[test]
fn step_edit_erase_pad_asks_then_b3_erases_and_b1_cancels() {
    let mut r = step_rig();
    r.press("erase");
    r.hit(3, 100);
    r.release("erase");
    assert_eq!(r.m.ui.step.erase_pad, Some(3));
    assert!(r.status().contains("B3 Do It"), "{}", r.status());
    assert_eq!(button(&r, 0), "CANCEL");
    assert_eq!(button(&r, 2), "DO IT");
    assert_eq!(events(&r).len(), 3, "nothing is erased yet");
    r.tap("b1");
    assert_eq!(r.m.ui.step.erase_pad, None);
    assert_eq!(events(&r).len(), 3);
    assert_eq!(button(&r, 2), "ERASE EVENT");

    r.press("erase");
    r.hit(0, 100);
    r.release("erase");
    r.tap("b3");
    let left = events(&r);
    assert_eq!(left.len(), 2);
    assert!(left.iter().all(|e| e.1 != 0), "pad 1's events are gone");
    assert!(left.iter().any(|e| e.1 == 3) && left.iter().any(|e| e.1 == 1));
    assert!(r.status().contains("events erased"), "{}", r.status());
    r.shift_tap("minus");
    assert_eq!(events(&r).len(), 3, "undo brings them back");
}

#[test]
fn step_edit_knobs_and_b1_work_as_in_sequence_mode() {
    let mut r = step_rig();
    assert_eq!(r.view().dials["k1"].label, "LENGTH");
    r.turn("k1", 1);
    assert_eq!(r.m.session.project.sequences[0].bars, 2);
    assert_eq!(r.view().dials["k1"].display, "2 bars");
    turn_shift(&mut r, "k1", 1);
    assert_eq!(r.m.session.project.sequences[0].bars, 3, "any length");
    let q = r.m.session.project.q;
    r.turn("k2", -1);
    assert_ne!(r.m.session.project.q, q);
    assert_eq!(r.view().dials["k2"].display, r.m.session.project.q.name());
    turn_shift(&mut r, "k2", 1);
    assert_eq!(r.m.session.project.time_sig, [5, 4]);
    assert_eq!(r.view().dials["k2"].label, "Q");
    r.press("shift");
    assert_eq!(r.view().dials["k2"].label, "TIME SIG");
    r.now += 1.0;
    r.release("shift");
    assert!(button(&r, 0).starts_with("BPM"), "{}", button(&r, 0));
    r.press("b1");
    assert!(r.m.ui.seq.bpm_window);
    assert_eq!(r.view().dials["encoder"].label, "BPM");
    let bpm = r.m.session.project.bpm;
    r.turn("encoder", 4);
    assert_eq!(r.m.session.project.bpm, bpm + 4.0);
    r.release("b1");
    assert!(!r.m.ui.seq.bpm_window);
    assert_eq!(
        r.view().dials["encoder"].label,
        "step  -/+ K2 Q",
        "back to steps; -/+ nudge the knob last turned"
    );
    r.run(0.02);
    assert!(
        r.view().transport.bpm.starts_with("124.0"),
        "{}",
        r.view().transport.bpm
    );
    assert_eq!(r.m.screen, ScreenId::StepEdit);
}

#[test]
fn sample_while_armed_goes_to_sample_mode_and_recording_stays_armed() {
    let mut r = Rig::bundled();
    r.tap("seq");
    r.tap("seqrecord");
    r.run(0.02);
    assert_eq!(r.view().transport.state, TransportState::Armed);
    r.tap("sample");
    r.run(0.02);
    assert_eq!(r.m.screen, ScreenId::Sample);
    assert_eq!(r.view().transport.state, TransportState::Armed);
    assert_eq!(r.view().light("seqrecord"), Light::Blink, "armed blinks");
    r.tap("play");
    r.run(0.3);
    assert_eq!(r.view().transport.state, TransportState::Recording);
    r.hit(1, 100);
    r.run(0.3);
    r.tap("stop");
    r.run(0.05);
    assert_eq!(r.m.screen, ScreenId::Sample, "still in Sample Mode");
    let ev = events(&r);
    assert_eq!(ev.len(), 1);
    assert_eq!(ev[0].1, 1, "the pad hit in Sample Mode was recorded");
    r.healthy();
}
