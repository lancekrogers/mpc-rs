use std::sync::Arc;

use mpc_audio::fake::{FakeControl, FakeInputs};
use mpc_audio::{Capture, InputSpec, Source, engine_pair};
use mpc_core::limits::RECALL_SECONDS;
use mpc_core::record::RecConfig;
use mpc_core::{Kit, PadParams, Player, Sample};

const SR: u32 = 48_000;

fn rig() -> (Capture, FakeControl) {
    let (host, ctl) = FakeInputs::new(&["Line In", "USB In"], Some("Line In"), SR, 2);
    let mut cap = Capture::new(Box::new(host), RecConfig::default());
    cap.select(&InputSpec::Default).unwrap();
    (cap, ctl)
}

fn ramp(from: usize, frames: usize) -> Vec<f32> {
    (from..from + frames)
        .map(|i| ((i % 100_000) as f32 / 100_000.0) - 0.5)
        .collect()
}

fn feed(cap: &mut Capture, ctl: &FakeControl, x: &[f32]) {
    for block in x.chunks(480) {
        let data: Vec<f32> = block.iter().flat_map(|&v| [v, -v]).collect();
        assert!(ctl.feed(&data));
        cap.pump();
    }
}

#[test]
fn recall_holds_the_last_25_seconds_only_while_listening() {
    let (mut cap, ctl) = rig();
    assert!(cap.recall().is_none());
    assert!(!ctl.is_open(), "nothing opens the input for Recall unasked");

    cap.set_listening(true).unwrap();
    assert!(ctl.is_open());
    let x = ramp(0, SR as usize * 30);
    feed(&mut cap, &ctl, &x);
    let s = cap.status();
    assert!(s.listening && (s.recall_seconds - RECALL_SECONDS).abs() < 1e-9);
    let t = cap.recall().unwrap();
    let keep = (RECALL_SECONDS * SR as f64) as usize;
    assert_eq!((t.rate, t.frames()), (SR, keep));
    assert_eq!(t.l, x[x.len() - keep..].to_vec());
    assert!(t.r.iter().zip(&t.l).all(|(r, l)| *r == -*l));
    assert!(cap.recall().is_some(), "Recall does not empty the ring");

    cap.set_listening(false).unwrap();
    assert!(!ctl.is_open(), "listening off closes the input");
    assert!(cap.recall().is_none());
    assert_eq!(cap.status().recall_seconds, 0.0);
}

#[test]
fn a_new_device_or_source_starts_an_empty_ring() {
    let (mut cap, ctl) = rig();
    cap.set_listening(true).unwrap();
    feed(&mut cap, &ctl, &ramp(0, 4_800));
    assert_eq!(cap.recall().unwrap().frames(), 4_800);
    cap.select(&InputSpec::Name("USB In".into())).unwrap();
    assert!(cap.recall().is_none());
    feed(&mut cap, &ctl, &ramp(0, 960));
    assert_eq!(cap.recall().unwrap().frames(), 960);
    cap.set_monitor(true).unwrap();
    cap.set_listening(false).unwrap();
    assert!(ctl.is_open(), "monitoring still needs the input");
}

#[test]
fn resample_recall_keeps_the_engines_output() {
    let mut kit = Kit {
        samples: vec![Arc::new(Sample::mono(44_100, vec![0.5; 20_000]))],
        sample_names: vec!["dc".into()],
        ..Kit::default()
    };
    kit.pads[0] = PadParams {
        sample: Some(0),
        ..PadParams::default()
    };
    let (host, _ctl) = FakeInputs::new(&[], None, SR, 2);
    let mut cap = Capture::new(Box::new(host), RecConfig::default());
    cap.set_source(Source::Resample).unwrap();
    assert!(
        cap.set_listening(true).is_err(),
        "resample needs the output tap"
    );
    let (mut pads, mut engine) = engine_pair(Player::from_kit(kit, 44_100));
    engine.set_tap(cap.output_tap(44_100));
    cap.set_listening(true).unwrap();
    pads.hit(0, 127);
    let mut out = vec![0.0f32; 256 * 2];
    for _ in 0..40 {
        engine.process(&mut out, 2);
        cap.pump();
    }
    let t = cap.recall().unwrap();
    assert_eq!((t.rate, t.frames()), (44_100, 40 * 256));
    assert!(t.peak > 0.1, "peak {}", t.peak);
    cap.set_listening(false).unwrap();
    for _ in 0..4 {
        engine.process(&mut out, 2);
        cap.pump();
    }
    assert!(cap.recall().is_none());
}
