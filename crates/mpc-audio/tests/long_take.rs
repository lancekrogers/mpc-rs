use std::f64::consts::TAU;
use std::fs;
use std::path::{Path, PathBuf};

use mpc_audio::fake::{FakeControl, FakeInputs};
use mpc_audio::{Capture, InputSpec, WrittenTake};
use mpc_core::limits::MAX_SAMPLE_SECONDS;
use mpc_core::project::Project;
use mpc_core::record::{RecConfig, RecState, StopReason, Take};
use mpc_core::take::take_wav;
use mpc_core::take_stream;

const SR: u32 = 48_000;
const BLOCK: usize = 480;

fn scratch(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/test-scratch/long-take")
        .join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn rig(max_seconds: f64, dir: &Path) -> (Capture, FakeControl) {
    let (host, ctl) = FakeInputs::new(&["Line In"], Some("Line In"), SR, 2);
    let config = RecConfig {
        max_seconds,
        ..RecConfig::default()
    };
    let mut cap = Capture::new(Box::new(host), config);
    cap.select(&InputSpec::Default).unwrap();
    cap.set_take_dir(Some(dir), "rec").unwrap();
    (cap, ctl)
}

fn stereo(frames: usize, from: usize) -> (Vec<f32>, Vec<f32>) {
    let l: Vec<f32> = (from..from + frames)
        .map(|n| (0.5 * (TAU * 997.0 * n as f64 / SR as f64).sin()) as f32)
        .collect();
    let r = l.iter().map(|v| v * -0.5).collect();
    (l, r)
}

fn feed(cap: &mut Capture, ctl: &FakeControl, l: &[f32], r: &[f32]) {
    for (a, b) in l.chunks(BLOCK).zip(r.chunks(BLOCK)) {
        let data: Vec<f32> = a.iter().zip(b).flat_map(|(&x, &y)| [x, y]).collect();
        assert!(ctl.feed(&data));
        cap.pump();
    }
}

/// A real input arrives in real time; this one is fed faster, so it waits for the writer to
/// be less than a second behind, as a disk keeping up would be.
fn catch_up(cap: &mut Capture) {
    while cap.status().disk_backlog > SR as usize * 2 {
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
}

fn written(cap: &mut Capture) -> WrittenTake {
    loop {
        if let Some(w) = cap.take_written() {
            return w;
        }
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
}

fn take(l: Vec<f32>, r: Vec<f32>, reason: StopReason) -> Take {
    Take {
        rate: SR,
        l,
        r,
        reason,
        pre_roll: 0,
        dropped_frames: 0,
        xruns: 0,
        peak: 0.5,
    }
}

#[test]
fn a_long_take_goes_to_disk_as_it_records_and_matches_the_in_memory_bytes() {
    let dir = scratch("stream").join("samples");
    let (mut cap, ctl) = rig(MAX_SAMPLE_SECONDS, &dir);
    let s = cap.status();
    assert!(s.streaming);
    assert_eq!(s.cap_seconds(), 1200.0);
    cap.set_target_pad(17);
    cap.start().unwrap();
    let total = SR as usize * 30;
    let (l, r) = stereo(total, 0);
    for k in 0..30 {
        let at = k * SR as usize;
        feed(
            &mut cap,
            &ctl,
            &l[at..at + SR as usize],
            &r[at..at + SR as usize],
        );
        let s = cap.status();
        assert_eq!(s.recorded_frames, at + SR as usize);
        catch_up(&mut cap);
        assert!((s.remaining_seconds() - (1200.0 - (k + 1) as f64)).abs() < 1e-9);
        assert!(cap.writing());
    }
    assert!(fs::read_dir(&dir).unwrap().any(|e| {
        let p = e.unwrap().path();
        p.extension().is_some_and(|x| x == "part")
    }));
    assert!(cap.stop());
    assert!(
        cap.take_finished().is_none(),
        "streamed takes do not come back in memory"
    );
    let w = written(&mut cap);
    assert_eq!(w.pad, 17);
    let path = w.result.clone().unwrap();
    assert_eq!(path, dir.join("rec-B2.wav"));
    assert_eq!((w.reason, w.disk_dropped), (StopReason::Manual, 0));
    let (want, _) = take_wav(&take(l, r, StopReason::Manual));
    let got = fs::read(&path).unwrap();
    assert_eq!(got.len(), want.len());
    assert!(got == want, "bytes differ from the in-memory take");
    assert_eq!(w.frames as usize, (want.len() - 44) / 6);
    assert!((w.seconds() - 30.0).abs() < 1e-3);
    assert_eq!(fs::read_dir(&dir).unwrap().count(), 1, "no part left");

    let mut p = Project::new("t");
    let stored = take_stream::adopt(&mut p, 17, &path).unwrap();
    assert_eq!(stored.library_path, "./samples/rec-B2.wav");
    assert_eq!(p.pads[17].sample.as_deref(), Some(stored.id.as_str()));
}

#[test]
fn the_cap_ends_a_streamed_take_and_takes_follow_each_other() {
    let dir = scratch("cap");
    let (mut cap, ctl) = rig(1.5, &dir);
    cap.set_target_pad(0);
    cap.start().unwrap();
    let (l, r) = stereo(SR as usize * 2, 0);
    feed(&mut cap, &ctl, &l, &r);
    assert_eq!(cap.state(), RecState::Idle);
    let w = written(&mut cap);
    assert_eq!(w.reason, StopReason::Length);
    let n = SR as usize * 3 / 2;
    let (want, _) = take_wav(&take(l[..n].to_vec(), r[..n].to_vec(), StopReason::Length));
    assert!(fs::read(w.result.unwrap()).unwrap() == want);

    cap.start().unwrap();
    let (l2, r2) = stereo(4_800, 99);
    feed(&mut cap, &ctl, &l2, &r2);
    cap.stop();
    let w = written(&mut cap);
    assert_eq!(w.result.clone().unwrap(), dir.join("rec-A1-2.wav"));
    let (want, _) = take_wav(&take(l2, r2, StopReason::Manual));
    assert!(fs::read(w.result.unwrap()).unwrap() == want);

    cap.set_take_dir(None, "rec").unwrap();
    assert!(!cap.status().streaming);
    cap.start().unwrap();
    feed(&mut cap, &ctl, &l[..480], &r[..480]);
    cap.stop();
    assert!(cap.take_finished().is_some(), "back to takes in memory");
}

#[test]
fn a_take_too_short_to_spill_and_a_lost_device_still_reach_the_disk() {
    let dir = scratch("short");
    let (mut cap, ctl) = rig(MAX_SAMPLE_SECONDS, &dir);
    cap.start().unwrap();
    cap.stop();
    assert!(
        cap.take_finished().is_some(),
        "nothing recorded comes back as Nothing"
    );
    assert!(cap.take_written().is_none());

    cap.start().unwrap();
    let (l, r) = stereo(2_000, 0);
    feed(&mut cap, &ctl, &l, &r);
    ctl.lose();
    cap.pump();
    let w = written(&mut cap);
    assert_eq!(w.reason, StopReason::DeviceLost);
    let (want, _) = take_wav(&take(l, r, StopReason::DeviceLost));
    assert!(fs::read(w.result.unwrap()).unwrap() == want);
}
