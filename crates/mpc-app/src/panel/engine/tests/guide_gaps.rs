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

fn sampling_rig(labels: &[&str]) -> Rig {
    let (host, _ctl) = mpc_audio::fake::FakeInputs::new(labels, Some(labels[0]), 48_000, 2);
    let mut sampling =
        crate::capture::Sampling::new(Box::new(host), mpc_core::record::RecConfig::default());
    sampling.select(&mpc_audio::InputSpec::Index(0)).unwrap();
    let mut r = Rig::bundled();
    r.m = r.m.with_sampling(sampling);
    r
}

fn monitoring(r: &Rig) -> bool {
    r.m.sampling.as_ref().unwrap().status().monitor
}

#[test]
fn auto_monitors_only_while_sample_record_is_in_focus() {
    let mut r = sampling_rig(&["Line Interface"]);
    r.tap("samplerecord");
    r.tap("b1");
    assert_eq!(r.m.ui.record.monitor, super::record::Monitor::Auto);
    r.run(0.02);
    assert!(monitoring(&r), "Sample Record is in focus");
    assert!(!r.text().contains("speaker_off: true"), "{}", r.text());
    r.shift_tap("sample");
    r.run(0.02);
    assert!(!monitoring(&r), "Input Config has the focus");
    r.tap("b3");
    r.run(0.02);
    assert!(monitoring(&r), "back on Sample Record");
    r.tap("sample");
    r.run(0.02);
    assert!(!monitoring(&r), "Sample Mode");
}

#[test]
fn a_microphone_is_never_monitored_and_the_speaker_icon_is_crossed_out() {
    let mut r = sampling_rig(&["MacBook Pro Microphone"]);
    r.tap("samplerecord");
    r.run(0.02);
    assert!(
        !r.text().contains("speaker_off: true"),
        "Off: nothing to hold off"
    );
    r.tap("b1");
    r.tap("b1");
    assert_eq!(r.m.ui.record.monitor, super::record::Monitor::On);
    r.run(0.02);
    assert!(!monitoring(&r));
    assert!(
        r.status().contains("not for a microphone"),
        "{}",
        r.status()
    );
    assert!(r.text().contains("speaker_off: true"), "{}", r.text());

    let mut r = sampling_rig(&["Line Interface", "Built-in Input"]);
    r.tap("samplerecord");
    r.turn("k1", -1);
    assert!(r.text().contains("MIC"), "{}", r.text());
    r.tap("b1");
    r.run(0.02);
    assert!(
        !monitoring(&r),
        "the guide's Mic source is the default input: a microphone"
    );
}
