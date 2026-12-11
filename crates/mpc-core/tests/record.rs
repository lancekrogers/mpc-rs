//! Recording at a rate term-mpc does not run at: hits at known frames read back exact ticks.

use std::sync::Arc;

use mpc_core::project::Project;
use mpc_core::seq::{Edit, Recorded};
use mpc_core::{Kit, PadParams, Player, Sample};

const RATE: u32 = 48_000;

fn player(setup: impl FnOnce(&mut Project)) -> Player {
    let mut imp = vec![0.0; 64];
    imp[0] = 1.0;
    let mut kit = Kit {
        samples: vec![Arc::new(Sample::mono(RATE, imp))],
        sample_names: vec!["imp".into()],
        ..Kit::default()
    };
    for pad in kit.pads.iter_mut().take(2) {
        *pad = PadParams {
            sample: Some(0),
            vel_sens: 0.0,
            ..PadParams::default()
        };
    }
    let mut p = Project::new("t");
    p.sequences[0].bars = 1;
    setup(&mut p);
    Player::new(kit, &p, RATE)
}

/// Renders up to `frame` in callback-sized pieces that do not line up with 256.
fn run_to(p: &mut Player, frame: u64, out: &mut Vec<f32>) {
    while p.frame() < frame {
        let n = (frame - p.frame()).min(441) as usize;
        let (mut l, mut r) = (vec![0.0; n], vec![0.0; n]);
        p.render(&mut l, &mut r);
        out.extend(l);
    }
}

fn notes(p: &mut Player) -> Vec<(u32, u8, u8)> {
    let mut out = Vec::new();
    p.drain(|r: Recorded| {
        if let Edit::Note(n) = r.edit {
            out.push((n.tick, n.pad, n.vel));
        }
    });
    out
}

#[test]
fn hits_at_known_frames_record_exact_ticks_at_48k() {
    // 120 BPM at 48 kHz: 24000 frames a beat, 25 frames a tick.
    let mut p = player(|_| {});
    let mut out = Vec::new();
    p.record(Some(true));
    p.play(None, false, false);
    run_to(&mut p, 24_000, &mut out);
    p.hit(0, 90);
    run_to(&mut p, 24_000 + 25 * 7, &mut out);
    p.hit(1, 50);
    assert_eq!(notes(&mut p), [(960, 0, 90), (967, 1, 50)]);

    // The second pass plays them back at those frames.
    run_to(&mut p, 96_000 + 30_000, &mut out);
    let onsets: Vec<usize> = (96_000..out.len()).filter(|&i| out[i] != 0.0).collect();
    assert_eq!(onsets, [96_000 + 24_000, 96_000 + 24_175]);
}

#[test]
fn the_record_offset_stamps_what_was_heard() {
    let mut p = player(|_| {});
    p.set_rec_offset(2_400.0);
    let mut out = Vec::new();
    p.record(Some(true));
    p.play(None, false, false);
    run_to(&mut p, 24_000, &mut out);
    p.hit(0, 100);
    // Just after the loop point, what is heard is still the end of the last pass.
    run_to(&mut p, 96_000 + 1_200, &mut out);
    p.hit(1, 100);
    assert_eq!(notes(&mut p), [(864, 0, 100), (3792, 1, 100)]);
}

#[test]
fn count_in_then_recording_starts_on_the_downbeat() {
    let mut p = player(|p| p.count_in = true);
    let mut out = Vec::new();
    p.record(Some(true));
    p.play(None, false, false);
    assert!(p.state().count_in);
    run_to(&mut p, 48_000, &mut out);
    p.hit(0, 100);
    run_to(&mut p, 96_000 + 12_000, &mut out);
    assert!(p.state().recording && !p.state().count_in);
    p.hit(1, 100);
    assert_eq!(
        notes(&mut p),
        [(480, 1, 100)],
        "the count-in hit is not recorded"
    );
    assert!(out[..96_000].iter().any(|&x| x != 0.0), "count-in clicks");
}
