use std::f64::consts::TAU;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use cpal::ErrorKind;
use mpc_audio::fake::{FakeControl, FakeInputs};
use mpc_audio::{Capture, CaptureError, InputSpec, Source, engine_pair, spawn_pump};
use mpc_core::record::{Finished, RecConfig, RecState, StopReason, Take};
use mpc_core::take::{TAKE_RATE, take_wav};
use mpc_core::{Kit, PadParams, Player, Sample};

const SR: u32 = 48_000;
const BLOCK: usize = 480;

fn tone(rate: u32, hz: f64, amp: f64, from: usize, frames: usize) -> Vec<f32> {
    (from..from + frames)
        .map(|n| (amp * (TAU * hz * n as f64 / rate as f64).sin()) as f32)
        .collect()
}

fn interleave(l: &[f32], channels: usize) -> Vec<f32> {
    l.iter()
        .flat_map(|&v| std::iter::repeat_n(v, channels))
        .collect()
}

fn rising_hz(x: &[f32], rate: u32) -> f64 {
    let at: Vec<f64> = x
        .windows(2)
        .enumerate()
        .filter(|(_, w)| w[0] < 0.0 && w[1] >= 0.0)
        .map(|(i, w)| i as f64 + (w[0] / (w[0] - w[1])) as f64)
        .collect();
    (at.len() - 1) as f64 * rate as f64 / (at[at.len() - 1] - at[0])
}

fn peak(x: &[f32]) -> f32 {
    x.iter().fold(0.0, |m, v| m.max(v.abs()))
}

fn rig(channels: u16, config: RecConfig) -> (Capture, FakeControl) {
    let (host, ctl) = FakeInputs::new(&["Line In", "USB Mic"], Some("Line In"), SR, channels);
    let mut cap = Capture::new(Box::new(host), config);
    assert_eq!(
        cap.select(&InputSpec::Name("USB Mic".into())).unwrap(),
        "USB Mic"
    );
    (cap, ctl)
}

/// Feeds mono `x` in device-sized callbacks, pumping after each.
fn play(cap: &mut Capture, ctl: &FakeControl, x: &[f32], channels: usize) {
    for block in x.chunks(BLOCK) {
        assert!(ctl.feed(&interleave(block, channels)));
        cap.pump();
    }
}

fn finished_take(cap: &mut Capture) -> (usize, Take) {
    match cap.take_finished() {
        Some((pad, Finished::Take(t))) => (pad, t),
        other => panic!("expected a take, got {other:?}"),
    }
}

#[test]
fn a_1khz_tone_comes_back_with_its_length_frequency_and_peak() {
    for channels in [1u16, 2, 4] {
        let (mut cap, ctl) = rig(channels, RecConfig::default());
        assert!(!ctl.is_open(), "choosing an input opens nothing");
        cap.set_target_pad(5);
        cap.arm().unwrap();
        assert!(ctl.is_open());
        assert_eq!(cap.state(), RecState::Recording, "-96 dB records at once");
        let x = tone(SR, 1000.0, 0.5, 0, SR as usize);
        play(&mut cap, &ctl, &x, channels as usize);
        assert!(cap.stop());
        let (pad, t) = finished_take(&mut cap);
        assert_eq!(pad, 5);
        assert_eq!((t.rate, t.frames(), t.dropped_frames), (SR, 48_000, 0));
        assert_eq!(t.l, x, "{channels} channels");
        assert_eq!(
            t.r, t.l,
            "mono and the first two of four play on both sides"
        );
        assert!((rising_hz(&t.l, SR) - 1000.0).abs() < 1e-3);
        assert!((t.peak - 0.5).abs() < 1e-4);

        let (bytes, sample) = take_wav(&t);
        assert_eq!(sample.rate, TAKE_RATE);
        assert_eq!(sample.frames(), 44_100);
        assert_eq!(bytes.len(), 44 + 44_100 * 6);
        let hz = rising_hz(&sample.l, TAKE_RATE);
        assert!((hz - 1000.0).abs() < 0.01, "{hz}");
        assert!((peak(&sample.l) - 0.5).abs() < 1e-3);
    }
}

#[test]
fn a_threshold_start_lands_inside_the_pre_roll() {
    let config = RecConfig {
        threshold_db: -30.0,
        pre_roll_seconds: 0.02,
        ..RecConfig::default()
    };
    let (mut cap, ctl) = rig(2, config);
    cap.arm().unwrap();
    assert_eq!(cap.state(), RecState::Armed);
    let onset = 24_000 + 137;
    let mut x: Vec<f32> = (0..onset)
        .map(|i| ((i * 7919 % 13) as f32 - 6.0) * 1e-4)
        .collect();
    x.extend(tone(SR, 1000.0, 0.5, 0, 9_000));
    play(&mut cap, &ctl, &x, 2);
    assert_eq!(cap.state(), RecState::Recording);
    let gain = 10f32.powf(-30.0 / 20.0);
    let crossing = x.iter().position(|v| v.abs() >= gain).unwrap();
    cap.stop();
    let (_, t) = finished_take(&mut cap);
    assert_eq!(t.pre_roll, 960);
    assert_eq!(t.l.iter().position(|v| v.abs() >= gain), Some(960));
    assert_eq!(&t.l[..], &x[crossing - 960..]);
    assert!(
        crossing - onset < 10,
        "the tone crosses -30 dB within its first samples"
    );
}

#[test]
fn the_length_cap_is_enforced_to_the_frame() {
    let config = RecConfig {
        max_seconds: 0.25,
        ..RecConfig::default()
    };
    let (mut cap, ctl) = rig(2, config);
    cap.start().unwrap();
    play(&mut cap, &ctl, &tone(SR, 1000.0, 0.5, 0, SR as usize), 2);
    assert_eq!(cap.state(), RecState::Idle);
    let (_, t) = finished_take(&mut cap);
    assert_eq!((t.frames(), t.reason), (12_000, StopReason::Length));
    assert!(cap.take_finished().is_none());
}

#[test]
fn an_overrun_is_counted_and_kept_as_silence() {
    let (mut cap, ctl) = rig(2, RecConfig::default());
    cap.arm().unwrap();
    let x = tone(SR, 1000.0, 0.5, 0, 250_000);
    for block in x.chunks(BLOCK) {
        ctl.feed(&interleave(block, 2));
    }
    let st = cap.status();
    assert_eq!(st.input_dropped_frames, 250_000 - 192_000);
    cap.pump();
    cap.stop();
    let (_, t) = finished_take(&mut cap);
    assert_eq!(t.dropped_frames, 58_000);
    assert_eq!(t.frames(), 250_000);
    assert_eq!(&t.l[..192_000], &x[..192_000]);
    assert!(t.l[192_000..].iter().all(|&v| v == 0.0));
    assert!(
        cap.probe_line().contains("drop 58000"),
        "{}",
        cap.probe_line()
    );
}

#[test]
fn losing_the_device_ends_the_take_with_what_was_captured() {
    let (mut cap, ctl) = rig(1, RecConfig::default());
    cap.set_target_pad(17);
    cap.start().unwrap();
    play(&mut cap, &ctl, &tone(SR, 1000.0, 0.5, 0, 14_400), 1);
    ctl.lose();
    cap.pump();
    assert!(!ctl.is_open(), "the lost stream is closed");
    let (pad, t) = finished_take(&mut cap);
    assert_eq!(
        (pad, t.frames(), t.reason),
        (17, 14_400, StopReason::DeviceLost)
    );
    assert!(cap.status().error.unwrap().contains("was lost"));

    ctl.set_devices(&["Line In", "Webcam"]);
    assert_eq!(
        cap.arm(),
        Err(CaptureError::NotListed("USB Mic".into())),
        "a gone device is not replaced"
    );
    assert_eq!(ctl.opened(), vec!["USB Mic"]);
    assert!(!ctl.is_open());
}

#[test]
fn a_chosen_index_is_kept_by_name_and_never_opens_another_device() {
    let (host, ctl) = FakeInputs::new(&["Line In", "USB Mic"], None, SR, 2);
    let mut cap = Capture::new(Box::new(host), RecConfig::default());
    assert_eq!(cap.arm(), Err(CaptureError::NoInputSelected));
    assert_eq!(
        cap.select(&InputSpec::Default),
        Err(CaptureError::NoDefault)
    );
    assert!(cap.select(&InputSpec::Name("Interface".into())).is_err());
    assert_eq!(cap.selected(), None);
    assert_eq!(cap.select(&InputSpec::Index(1)).unwrap(), "USB Mic");
    ctl.set_devices(&["USB Mic 2", "Other"]);
    assert_eq!(cap.start(), Err(CaptureError::NotListed("USB Mic".into())));
    assert!(ctl.opened().is_empty());
    ctl.set_devices(&["Other", "USB Mic"]);
    cap.start().unwrap();
    assert_eq!(ctl.opened(), vec!["USB Mic"]);
}

fn engine_with_tap(
    cap: &mut Capture,
    kit: Kit,
    rate: u32,
) -> (mpc_audio::Controller, mpc_audio::Engine) {
    let (ctl, mut engine) = engine_pair(Player::from_kit(kit, rate));
    engine.set_tap(cap.output_tap(rate));
    (ctl, engine)
}

#[test]
fn monitoring_mixes_the_input_into_the_output_at_the_output_rate() {
    let (mut cap, ctl) = rig(2, RecConfig::default());
    let (_c, mut engine) = engine_with_tap(&mut cap, Kit::default(), 44_100);
    let mut out = vec![0.0f32; 441 * 2];
    engine.process(&mut out, 2);
    assert!(
        out.iter().all(|&v| v == 0.0),
        "nothing until monitoring is on"
    );
    cap.set_monitor(true).unwrap();
    assert!(ctl.is_open() && cap.monitoring());
    let x = tone(SR, 1000.0, 0.25, 0, SR as usize / 2);
    let mut heard = Vec::new();
    let mut chunks = x.chunks(BLOCK);
    ctl.feed(&interleave(chunks.next().unwrap(), 2));
    cap.pump();
    for block in chunks {
        ctl.feed(&interleave(block, 2));
        cap.pump();
        engine.process(&mut out, 2);
        heard.extend(out.chunks(2).map(|f| f[0]));
    }
    let body = &heard[1_000..21_000];
    assert!((rising_hz(body, 44_100) - 1000.0).abs() < 0.05);
    assert!((peak(body) - 0.25).abs() < 1e-3);
    let st = cap.status();
    assert!(
        st.monitor_underruns <= 2,
        "only the resampler's start-up lag: {st:?}"
    );

    cap.set_monitor(false).unwrap();
    cap.pump();
    engine.process(&mut out, 2);
    engine.process(&mut out, 2);
    assert!(
        out.iter().all(|&v| v == 0.0),
        "silent from the next block on"
    );
}

#[test]
fn monitor_latency_stays_bounded_when_input_runs_ahead() {
    let (mut cap, ctl) = rig(2, RecConfig::default());
    let (_c, mut engine) = engine_with_tap(&mut cap, Kit::default(), SR);
    cap.set_monitor(true).unwrap();
    play(&mut cap, &ctl, &tone(SR, 500.0, 0.1, 0, 24_000), 2);
    let mut out = vec![0.0f32; 256 * 2];
    engine.process(&mut out, 2);
    let st = cap.status();
    assert!(st.monitor_skipped > 22_000, "{st:?}");
    assert!(st.monitor_skipped < 24_000 - 1_440, "keeps 30 ms: {st:?}");
}

#[test]
fn live_resample_records_the_engines_own_output_without_an_input() {
    let (host, ctl) = FakeInputs::new(&["USB Mic"], None, SR, 2);
    let mut cap = Capture::new(Box::new(host), RecConfig::default());
    assert_eq!(cap.set_source(Source::Resample), Ok(()));
    assert_eq!(cap.arm(), Err(CaptureError::NoOutput));
    let mut kit = Kit {
        samples: vec![Arc::new(Sample::mono(SR, tone(SR, 1000.0, 0.5, 0, 9_600)))],
        sample_names: vec!["t".into()],
        ..Kit::default()
    };
    kit.pads[0] = PadParams {
        sample: Some(0),
        ..PadParams::default()
    };
    let (mut pads, mut engine) = engine_with_tap(&mut cap, kit, SR);
    cap.set_target_pad(3);
    cap.arm().unwrap();
    pads.hit(0, 127);
    let mut out = vec![0.0f32; 512 * 2];
    let mut played = Vec::new();
    for _ in 0..30 {
        engine.process(&mut out, 2);
        played.extend(out.chunks(2).map(|f| f[0]));
        cap.pump();
    }
    cap.stop();
    let (pad, t) = finished_take(&mut cap);
    assert_eq!(pad, 3);
    assert_eq!(t.rate, SR);
    assert_eq!(t.l, played, "the take is what played");
    assert!((rising_hz(&t.l[..9_000], SR) - 1000.0).abs() < 0.01);
    assert!(ctl.opened().is_empty(), "no input device involved");
    assert_eq!(cap.status().resample_dropped, 0);
}

#[test]
fn the_pump_thread_drains_while_the_ui_holds_the_capture_briefly() {
    let (cap, ctl) = rig(2, RecConfig::default());
    let cap = Arc::new(Mutex::new(cap));
    let pump = spawn_pump(cap.clone());
    cap.lock().unwrap().start().unwrap();
    let x = tone(SR, 1000.0, 0.5, 0, 4_800);
    for block in x.chunks(BLOCK) {
        ctl.feed(&interleave(block, 2));
    }
    let until = Instant::now() + Duration::from_secs(5);
    while cap.lock().unwrap().status().recorded_frames < 4_800 && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(1));
    }
    drop(pump);
    let mut c = cap.lock().unwrap();
    c.stop();
    let (_, t) = finished_take(&mut c);
    assert_eq!(t.l, x);
}

fn resample_rig() -> (Capture, mpc_audio::Controller, mpc_audio::Engine) {
    let (host, _) = FakeInputs::new(&[], None, SR, 2);
    let mut cap = Capture::new(Box::new(host), RecConfig::default());
    cap.set_source(Source::Resample).unwrap();
    let mut kit = Kit {
        samples: vec![Arc::new(Sample::mono(SR, tone(SR, 500.0, 0.5, 0, 200_000)))],
        sample_names: vec!["t".into()],
        ..Kit::default()
    };
    kit.pads[0] = PadParams {
        sample: Some(0),
        ..PadParams::default()
    };
    let (pads, engine) = engine_with_tap(&mut cap, kit, SR);
    (cap, pads, engine)
}

#[test]
fn resample_takes_nothing_played_before_the_arm() {
    let (mut cap, mut pads, mut engine) = resample_rig();
    pads.hit(0, 127);
    let mut out = vec![0.0f32; 512 * 2];
    for _ in 0..120 {
        engine.process(&mut out, 2);
    }
    cap.arm().unwrap();
    for _ in 0..10 {
        engine.process(&mut out, 2);
    }
    cap.stop();
    let (_, t) = finished_take(&mut cap);
    assert_eq!((t.frames(), t.dropped_frames), (5_120, 0));
    assert_eq!(t.l[5_119], out[511 * 2]);
    assert_eq!(cap.status().resample_dropped, 0);
}

#[test]
fn a_full_resample_ring_is_counted_in_the_take() {
    let (mut cap, mut pads, mut engine) = resample_rig();
    cap.arm().unwrap();
    pads.hit(0, 127);
    let mut out = vec![0.0f32; 512 * 2];
    for _ in 0..120 {
        engine.process(&mut out, 2);
    }
    cap.stop();
    let (_, t) = finished_take(&mut cap);
    assert_eq!(t.frames(), 61_440);
    assert_eq!(t.dropped_frames, 61_440 - 48_000);
    assert_eq!(cap.status().resample_dropped, 13_440);
}

#[test]
fn device_xruns_during_a_take_are_reported_with_it() {
    let (mut cap, ctl) = rig(2, RecConfig::default());
    ctl.error(ErrorKind::Xrun);
    cap.start().unwrap();
    ctl.error(ErrorKind::Xrun);
    ctl.error(ErrorKind::Xrun);
    play(&mut cap, &ctl, &tone(SR, 1000.0, 0.5, 0, 960), 2);
    cap.stop();
    let (_, t) = finished_take(&mut cap);
    assert_eq!((t.xruns, t.dropped_frames), (2, 0));
    assert_eq!(cap.status().xruns, 2);
}
