//! Behaviours the guide gives that term-mpc does differently.

use mpc_core::project::Metronome;

use super::tests::{Rig, peak};
use crate::panel::model::TransportState;

/// The count-in with the metronome set to `metronome`: what it plays before recording starts.
fn count_in_with(metronome: Metronome) -> f32 {
    let mut r = Rig::bundled();
    r.m.session.project.count_in = true;
    r.m.session.project.metronome = metronome;
    r.m.configure();
    r.tap("seqrecord");
    r.tap("play");
    let heard = r.run(1.5);
    assert!(
        matches!(r.view().transport.state, TransportState::CountIn { .. }),
        "{:?}",
        r.view().transport.state
    );
    peak(&heard)
}

#[test]
fn the_count_in_is_heard_only_when_the_metronome_is_on_or_record() {
    assert_eq!(count_in_with(Metronome::Off), 0.0, "Off: a silent count-in");
    assert!(count_in_with(Metronome::Record) > 0.05);
    assert!(count_in_with(Metronome::On) > 0.05);
}
