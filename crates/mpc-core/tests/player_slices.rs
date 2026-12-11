//! Slices, Full Level and 16 Levels through the player: sequenced slice events play their slice,
//! sequenced hits keep their velocity under Full Level, and live slice hits record their slice
//! with the velocity Full Level gives them.

use std::sync::Arc;

use mpc_core::levels::{SixteenLevels, SixteenType};
use mpc_core::project::{NoteEvent, Project};
use mpc_core::seq::{Edit, Recorded};
use mpc_core::{Kit, PadParams, Player, Sample};

const RATE: u32 = 44_100;

fn player(vel_sens: f64, setup: impl FnOnce(&mut Project)) -> Player {
    let mut kit = Kit {
        samples: vec![Arc::new(Sample::mono(RATE, vec![0.5; 4000]))],
        sample_names: vec!["dc".into()],
        ..Kit::default()
    };
    kit.pads[0] = PadParams {
        sample: Some(0),
        vel_sens,
        ..PadParams::default()
    };
    let mut p = Project::new("t");
    p.sequences[0].bars = 1;
    setup(&mut p);
    let mut player = Player::new(kit, &p, RATE);
    player.mixer_mut().set_slices(0, &[0.0, 0.25, 0.5, 0.75]);
    player
}

fn render(p: &mut Player, frames: usize) -> Vec<f32> {
    let (mut l, mut r) = (vec![0.0; frames], vec![0.0; frames]);
    for (a, b) in l.chunks_mut(441).zip(r.chunks_mut(441)) {
        p.render(a, b);
    }
    l
}

fn sounding(x: &[f32]) -> usize {
    x.iter().filter(|v| v.abs() > 1e-4).count()
}

fn event(vel: u8, slice: Option<u8>) -> NoteEvent {
    NoteEvent {
        slice,
        ..NoteEvent::new(0, 0, vel, 240)
    }
}

#[test]
fn a_sequenced_slice_event_plays_its_slice() {
    let mut p = player(0.0, |p| p.sequences[0].events.push(event(127, Some(3))));
    p.play(None, false, false);
    let n = sounding(&render(&mut p, 6000));
    assert!(
        n.abs_diff(1000) <= 2,
        "slice 4 of 4000 frames sounds {n} frames"
    );
}

#[test]
fn full_level_leaves_sequenced_hits_and_lifts_live_ones() {
    let mut p = player(127.0, |p| p.sequences[0].events.push(event(20, None)));
    p.mixer_mut().set_full_level(true);
    p.play(None, false, false);
    let seq = render(&mut p, 2000)[1000];
    let soft = 0.5 * (20.0f32 / 127.0).powi(2);
    assert!(
        (seq - soft).abs() < 1e-3,
        "sequenced hit at {seq}, want {soft}"
    );
    p.stop();
    render(&mut p, 2000);
    p.hit(0, 20);
    let live = render(&mut p, 2000)[1000];
    assert!((live - 0.5).abs() < 1e-3, "live hit at {live}");
}

#[test]
fn live_slice_hits_record_their_slice_and_level() {
    let mut p = player(0.0, |_| {});
    p.mixer_mut().set_sixteen_levels(SixteenLevels {
        on: true,
        kind: SixteenType::Velocity,
        pad: 0,
    });
    p.record(Some(true));
    p.play(None, false, false);
    render(&mut p, 4410);
    p.hit_slice(3, 90, Some(2));
    let out = render(&mut p, 3000);
    assert!(
        sounding(&out).abs_diff(1000) <= 2,
        "slice 3 from the source pad"
    );
    let mut notes = Vec::new();
    p.drain(|r: Recorded| {
        if let Edit::Note(n) = r.edit {
            notes.push((n.pad, n.vel, n.slice));
        }
    });
    assert_eq!(notes, [(3, 32, Some(2))]);
}
