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

#[test]
fn without_a_project_the_status_line_says_nothing_is_saved_and_takes_run_to_20_minutes() {
    let (host, _ctl) = mpc_audio::fake::FakeInputs::new(&["In"], Some("In"), 48_000, 2);
    let sampling =
        crate::capture::Sampling::new(Box::new(host), mpc_core::record::RecConfig::default());
    let mut r = Rig::bundled();
    assert!(r.m.session.dir.is_none());
    r.m = r.m.with_sampling(sampling);
    let badges = r.view().badges;
    assert_eq!(badges, vec!["not saved: no project folder".to_string()]);
    let cap = r.m.sampling.as_ref().unwrap().config().max_seconds;
    assert_eq!(cap, mpc_core::limits::MAX_SAMPLE_SECONDS);
    r.tap("samplerecord");
    assert!(
        r.text().contains("takes stay in memory and are not saved"),
        "{}",
        r.text()
    );

    let dir = super::tests::scratch("badge");
    let mut r = Rig::project(&dir, false);
    assert!(r.view().badges.is_empty(), "{:?}", r.view().badges);
    r.m.session.read_only = true;
    assert_eq!(r.view().badges, vec!["read-only".to_string()]);
}
