use mpc_audio::fake::{FakeControl, FakeInputs};
use mpc_audio::{Capture, CaptureError, InputSpec};
use mpc_core::record::{Finished, RecConfig, Take};
use mpc_core::record_source::InputChannels;

const SR: u32 = 48_000;

fn rig(channels: u16) -> (Capture, FakeControl) {
    let (host, ctl) = FakeInputs::new(&["Interface"], Some("Interface"), SR, channels);
    let mut cap = Capture::new(Box::new(host), RecConfig::default());
    cap.select(&InputSpec::Default).unwrap();
    (cap, ctl)
}

/// `frames` frames where channel c carries (c + 1) / 10 and the frame number.
fn frames(channels: usize, frames: usize) -> Vec<f32> {
    (0..frames)
        .flat_map(|f| (0..channels).map(move |c| (c + 1) as f32 / 10.0 + f as f32 * 1e-6))
        .collect()
}

fn record(cap: &mut Capture, ctl: &FakeControl, channels: usize) -> Take {
    cap.start().unwrap();
    assert!(ctl.feed(&frames(channels, 100)));
    cap.stop();
    match cap.take_finished() {
        Some((_, Finished::Take(t))) => t,
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_stereo_pair_or_one_channel_of_a_multichannel_input_is_recorded() {
    let (mut cap, ctl) = rig(4);
    let t = record(&mut cap, &ctl, 4);
    assert!(
        (t.l[0] - 0.1).abs() < 1e-6 && (t.r[0] - 0.2).abs() < 1e-6,
        "default is 1+2"
    );

    cap.set_channels(InputChannels::Stereo(2, 3)).unwrap();
    let t = record(&mut cap, &ctl, 4);
    assert!((t.l[5] - 0.3 - 5e-6).abs() < 1e-6 && (t.r[5] - 0.4 - 5e-6).abs() < 1e-6);

    cap.set_channels(InputChannels::Mono(1)).unwrap();
    assert_eq!(cap.status().channels, InputChannels::Mono(1));
    let t = record(&mut cap, &ctl, 4);
    assert_eq!(t.l, t.r, "one channel on both sides");
    assert!((t.l[0] - 0.2).abs() < 1e-6);
}

#[test]
fn a_channel_the_device_lacks_is_refused_and_a_running_take_keeps_its_channels() {
    let (mut cap, ctl) = rig(1);
    let t = record(&mut cap, &ctl, 1);
    assert_eq!(t.l, t.r, "a mono device plays on both sides");

    let open = cap.set_channels(InputChannels::Mono(1));
    assert!(
        matches!(open, Err(CaptureError::Open(..))),
        "the open input is reopened: {open:?}"
    );
    assert!(!ctl.is_open());
    match cap.start() {
        Err(CaptureError::Open(_, why)) => assert!(why.contains("1 channel"), "{why}"),
        other => panic!("{other:?}"),
    }
    assert!(!ctl.is_open());
    cap.set_channels(InputChannels::Mono(0)).unwrap();
    cap.start().unwrap();
    assert_eq!(
        cap.set_channels(InputChannels::default()),
        Err(CaptureError::Busy)
    );
    cap.stop();
}

#[test]
fn changing_channels_while_listening_reopens_the_input_and_empties_recall() {
    let (mut cap, ctl) = rig(2);
    cap.set_listening(true).unwrap();
    assert!(ctl.feed(&frames(2, 480)));
    cap.pump();
    assert_eq!(cap.recall().unwrap().frames(), 480);
    cap.set_channels(InputChannels::Mono(1)).unwrap();
    assert!(ctl.is_open());
    assert!(cap.recall().is_none());
    assert!(ctl.feed(&frames(2, 480)));
    let t = cap.recall().unwrap();
    assert_eq!(t.l, t.r);
    assert!((t.l[0] - 0.2).abs() < 1e-6);
}
