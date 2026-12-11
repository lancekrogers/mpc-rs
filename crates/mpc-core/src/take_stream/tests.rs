use std::io::Cursor;

use super::*;
use crate::record::{Finished, RecConfig, Recorder, StopReason, Take};
use crate::take::take_wav;

fn scratch(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/test-scratch/take-stream")
        .join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn signal(frames: usize, rate: u32) -> (Vec<f32>, Vec<f32>) {
    let l: Vec<f32> = (0..frames)
        .map(|i| (i as f64 * 440.0 * std::f64::consts::TAU / rate as f64).sin() as f32 * 0.6)
        .collect();
    let r = l.iter().map(|v| -v * 0.5).collect();
    (l, r)
}

fn take(rate: u32, l: Vec<f32>, r: Vec<f32>) -> Take {
    Take {
        rate,
        l,
        r,
        reason: StopReason::Manual,
        pre_roll: 0,
        dropped_frames: 0,
        xruns: 0,
        peak: 0.6,
    }
}

#[test]
fn a_streamed_take_is_byte_for_byte_the_in_memory_take() {
    for rate in [44_100, 48_000, 96_000] {
        let dir = scratch(&format!("same-{rate}"));
        let (l, r) = signal(rate as usize * 3 / 2 + 17, rate);
        let mut f = TakeFile::create(&part_path(&dir, "rec-A1"), rate).unwrap();
        for (a, b) in l.chunks(97).zip(r.chunks(97)) {
            f.push(a, b).unwrap();
        }
        let dest = dir.join("rec-A1.wav");
        let frames = f.finish(&dest).unwrap();
        let (want, _) = take_wav(&take(rate, l, r));
        assert_eq!(fs::read(&dest).unwrap(), want, "{rate} Hz");
        assert_eq!(frames as usize, (want.len() - 44) / 6);
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 1, "the part is gone");
    }
}

#[test]
fn the_header_is_patched_every_second_so_the_part_is_a_valid_wav() {
    let dir = scratch("checkpoint");
    let (l, r) = signal(48_000 * 5 / 2, 48_000);
    let part = part_path(&dir, "rec-B2");
    let mut f = TakeFile::create(&part, 48_000).unwrap();
    for (a, b) in l.chunks(480).zip(r.chunks(480)) {
        f.push(a, b).unwrap();
    }
    let s = read_wav(Cursor::new(fs::read(&part).unwrap())).unwrap();
    assert!(s.frames() as u64 >= 2 * CHECKPOINT_FRAMES, "{}", s.frames());
    assert!((s.frames() as u64) <= f.frames());
    f.abandon();
    assert!(!part.exists());
}

#[test]
fn a_part_left_by_a_crash_is_recovered_up_to_its_last_whole_frame() {
    let dir = scratch("recover");
    let (l, r) = signal(44_100 * 2 + 30_000, 44_100);
    let part = part_path(&dir, "rec-C3");
    let mut f = TakeFile::create(&part, 44_100).unwrap();
    for (a, b) in l.chunks(1000).zip(r.chunks(1000)) {
        f.push(a, b).unwrap();
    }
    // A crash: nothing more is flushed, and a frame was half written.
    std::mem::forget(f);
    let mut raw = OpenOptions::new().append(true).open(&part).unwrap();
    raw.write_all(&[1, 2, 3, 4]).unwrap();
    drop(raw);
    fs::write(dir.join(".other.part"), b"not a take").unwrap();

    let got = recover(&dir).unwrap();
    assert_eq!(got.len(), 1);
    assert_eq!(got[0].path, dir.join("rec-C3-recovered.wav"));
    let bytes = fs::read(&got[0].path).unwrap();
    let s = read_wav(Cursor::new(&bytes)).unwrap();
    assert_eq!(s.frames() as u64, got[0].frames);
    assert!(got[0].frames >= 2 * CHECKPOINT_FRAMES, "{}", got[0].frames);
    let (want, _) = take_wav(&take(44_100, l, r));
    assert_eq!(&bytes[44..], &want[44..bytes.len()]);
    assert!(
        dir.join(".other.part").exists(),
        "a foreign part is left alone"
    );
}

#[test]
fn a_recorder_drained_as_it_goes_keeps_its_count_cap_and_audio() {
    let rate = 1_000;
    let cfg = RecConfig {
        threshold_db: -96.0,
        max_seconds: 2.5,
        pre_roll_seconds: 0.0,
    };
    let (l, r) = signal(4_000, rate);
    let mut rec = Recorder::new(rate, cfg);
    rec.arm();
    let (mut got_l, mut got_r) = (Vec::new(), Vec::new());
    for (a, b) in l.chunks(300).zip(r.chunks(300)) {
        rec.push(a, b);
        rec.drain_recorded(|x, y| {
            got_l.extend_from_slice(x);
            got_r.extend_from_slice(y);
        });
        assert!(rec.recorded_frames() <= 2_500);
    }
    match rec.take_finished() {
        Some(Finished::Take(t)) => {
            assert_eq!(t.reason, StopReason::Length);
            got_l.extend_from_slice(&t.l);
            got_r.extend_from_slice(&t.r);
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(got_l.len(), 2_500);
    assert_eq!((&got_l[..], &got_r[..]), (&l[..2_500], &r[..2_500]));

    rec.arm();
    rec.push(&l[..10], &r[..10]);
    rec.drain_recorded(|_, _| {});
    rec.stop();
    assert!(
        matches!(rec.take_finished(), Some(Finished::Take(t)) if t.l.is_empty()),
        "a fully drained take is still a take"
    );
    let long = RecConfig {
        max_seconds: 3600.0,
        ..cfg
    };
    assert_eq!(Recorder::new(rate, long).limit_frames(), 1_200_000);
}

#[test]
fn an_adopted_take_is_on_its_pad() {
    let dir = scratch("adopt");
    let samples = dir.join("samples");
    let (l, r) = signal(4_410, 44_100);
    let mut f = TakeFile::create(&part_path(&samples, "rec-A2"), 44_100).unwrap();
    f.push(&l, &r).unwrap();
    let dest = unique_path(&samples, "rec-A2");
    f.finish(&dest).unwrap();
    let mut p = Project::new("t");
    let stored = adopt(&mut p, 1, &dest).unwrap();
    assert_eq!(stored.library_path, "./samples/rec-A2.wav");
    assert_eq!(p.pads[1].sample.as_deref(), Some(stored.id.as_str()));
    assert_eq!(stored.sample.frames(), 4_410);
}
