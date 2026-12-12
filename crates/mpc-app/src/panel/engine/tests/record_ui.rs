//! Sample Record's threshold light, the second tap, the Resample source, offline Resample and
//! the format of a stored take.

use mpc_audio::fake::{FakeControl, FakeInputs};
use mpc_audio::{InputSpec, Source};
use mpc_core::record::RecConfig;

use super::{Rig, peak, scratch};
use crate::capture::Sampling;
use crate::panel::engine::screen::ScreenId;
use crate::panel::gfx;

pub(super) fn fake(rate: u32, channels: u16) -> (Sampling, FakeControl) {
    let (host, ctl) = FakeInputs::new(&["Test In"], None, rate, channels);
    let mut sampling = Sampling::new(Box::new(host), RecConfig::default());
    sampling.select(&InputSpec::Index(0)).unwrap();
    (sampling, ctl)
}

pub(super) fn feed(ctl: &FakeControl, frames: usize, level: f32) {
    let data: Vec<f32> = (0..frames)
        .map(|i| level * (i as f32 * 0.05).sin())
        .collect();
    for block in data.chunks(480) {
        assert!(ctl.feed(block));
    }
}

pub(super) fn wait(r: &mut Rig, done: impl Fn(&Rig) -> bool) {
    let until = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while !done(r) && std::time::Instant::now() < until {
        std::thread::sleep(std::time::Duration::from_millis(2));
        r.run(0.005);
    }
}

fn record_screen(r: &Rig) -> gfx::RecordScreen {
    match r.view().gfx {
        Some(gfx::Screen::Record(s)) => s,
        other => panic!("Sample Record draws its own screen, got {other:?}"),
    }
}

fn busy(r: &Rig) -> bool {
    matches!(
        r.m.sampling.as_ref().unwrap().state(),
        mpc_core::record::RecState::Armed | mpc_core::record::RecState::Recording
    )
}

#[test]
fn the_threshold_icon_lights_when_the_input_passes_the_threshold() {
    let (sampling, ctl) = fake(44_100, 1);
    let mut r = Rig::bundled();
    r.m = r.m.with_sampling(sampling);
    r.tap("samplerecord");
    r.turn("k3", 66);
    assert_eq!(r.m.ui.record.threshold_db, -30.0);
    assert_eq!(r.view().dials["k3"].display, "-30dB");
    assert_eq!(record_screen(&r).threshold_db, -30.0);
    wait(&mut r, |r| {
        r.m.sampling.as_ref().unwrap().status().open.is_some()
    });
    r.run(0.1);
    assert!(!record_screen(&r).above_threshold, "silence is below it");
    feed(&ctl, 4_410, 0.5);
    wait(&mut r, |r| record_screen(r).above_threshold);
    assert!(record_screen(&r).above_threshold, "0.5 is above -30 dB");
    assert!(r.view().meters.input.is_some());
    for _ in 0..40 {
        feed(&ctl, 441, 0.001);
        std::thread::sleep(std::time::Duration::from_millis(3));
        r.run(0.02);
    }
    assert!(
        !record_screen(&r).above_threshold,
        "and it goes out when the input falls below"
    );
    r.turn("k3", -66);
    assert_eq!(r.view().dials["k3"].display, "OFF");
    feed(&ctl, 4_410, 0.5);
    wait(&mut r, |r| r.m.ui.record.peak > 0.2);
    assert!(record_screen(&r).above_threshold, "OFF passes anything");
}

#[test]
fn the_pad_tapped_again_stops_the_take_and_stays_in_sample_record() {
    let (sampling, ctl) = fake(48_000, 1);
    let mut r = Rig::bundled();
    r.m = r.m.with_sampling(sampling);
    r.tap("samplerecord");
    r.hit(12, 100);
    assert!(busy(&r), "{}", r.status());
    assert!(r.status().contains("recording to A13"), "{}", r.status());
    assert!(r.view().pads[12].selected && r.view().pads[12].flash > 0.0);
    feed(&ctl, 9_600, 0.5);
    wait(&mut r, |r| {
        r.m.sampling.as_ref().unwrap().status().recorded_frames >= 9_600
    });
    r.hit(13, 100);
    assert!(busy(&r), "another pad does not stop it");
    assert!(r.status().contains("not in this app"), "{}", r.status());
    r.hit(12, 100);
    assert!(!busy(&r), "tapping the pad again stops it");
    assert_eq!(r.m.screen, ScreenId::Record, "and stays in Sample Record");
    assert!(r.status().contains("take stopped"), "{}", r.status());
    wait(&mut r, |r| r.m.kit.pads[12].sample.is_some());
    assert!(r.m.kit.pads[12].sample.is_some(), "{}", r.status());
    assert!(!r.view().pads[12].selected, "no longer recording");
    assert!(r.view().pads[12].lit);
    r.tap("sample");
    r.hit(12, 120);
    assert!(peak(&r.run(0.05)) > 0.05, "the take plays");
    r.healthy();
}

fn take_bars(r: &mut Rig) {
    r.tap("seqrecord");
    r.tap("play");
    r.run(0.1);
    r.hit(0, 110);
    r.run(0.5);
    r.hit(1, 110);
    r.run(1.3);
    r.tap("stop");
    r.run(0.05);
    assert_eq!(r.m.session.project.sequences[0].events.len(), 2);
}

#[test]
fn the_resample_source_records_what_the_engine_plays() {
    let (sampling, _ctl) = fake(48_000, 2);
    let tap = sampling.tap_maker()(super::RATE).expect("a tap");
    let mut r = Rig::bundled();
    r.m.backend().unwrap().engine_mut().set_tap(tap);
    r.m = r.m.with_sampling(sampling);
    take_bars(&mut r);
    r.tap("samplerecord");
    for _ in 0..4 {
        r.turn("k1", 1);
        if r.m.sampling.as_ref().unwrap().source() == Source::Resample {
            break;
        }
    }
    assert_eq!(r.m.sampling.as_ref().unwrap().source(), Source::Resample);
    assert_eq!(r.view().dials["k1"].display, "RESAMPLE");
    r.hit(12, 100);
    assert!(busy(&r), "{}", r.status());
    r.tap("play");
    let played = r.run(2.0);
    r.hit(12, 100);
    assert!(!busy(&r));
    let before = r.m.kit.pads[12].sample;
    wait(&mut r, |r| r.m.kit.pads[12].sample != before);
    let idx = r.m.kit.pads[12].sample.expect("the take is on pad 13");
    assert_ne!(Some(idx), before);
    let take = r.m.kit.samples[idx].clone();
    let got = take.l.iter().fold(0.0f32, |m, v| m.max(v.abs()));
    assert!(
        got > 0.3 && (got - peak(&played)).abs() < 0.2,
        "the take holds what the engine played: {got} vs {}",
        peak(&played)
    );
    assert_eq!(take.rate, super::RATE);
    r.healthy();
}

#[test]
fn shift_pad_11_renders_the_sequence_onto_the_tapped_pad() {
    let dir = scratch("resample-offline");
    let mut r = Rig::project(&dir, false);
    take_bars(&mut r);
    r.shift_pad(10);
    assert_eq!(r.m.screen, ScreenId::Resample);
    let before = r.m.kit.pads[14].sample;
    assert!(r.text().contains("CANCEL"), "{}", r.text());
    r.hit(14, 100);
    assert_eq!(r.m.screen, ScreenId::Sample, "the screen closes");
    assert_eq!(r.m.sel, 14, "the new pad is selected");
    assert!(r.status().contains("RESAMPLE: SEQ 1"), "{}", r.status());
    let idx = r.m.kit.pads[14].sample.expect("the render is on pad 15");
    assert_ne!(Some(idx), before, "in place of the old sample");
    let render = r.m.kit.samples[idx].clone();
    assert_eq!(render.rate, super::RATE);
    let seconds = render.frames() as f64 / render.rate as f64;
    assert!(
        (1.9..3.0).contains(&seconds),
        "one bar at 120 BPM: {seconds}"
    );
    assert!(render.l.iter().fold(0.0f32, |m, v| m.max(v.abs())) > 0.2);
    let wrote = std::fs::read_dir(dir.join("samples"))
        .unwrap()
        .filter_map(|e| e.ok())
        .any(|e| e.file_name().to_string_lossy().contains("resample"));
    assert!(wrote, "a file in samples/");
    assert!(r.m.session.dirty);
    r.run(0.1);
    r.hit(14, 127);
    assert!(peak(&r.run(0.1)) > 0.05, "it plays");

    r.shift_pad(10);
    r.tap("b1");
    assert_eq!(r.m.screen, ScreenId::Sample, "B1 cancels");
    assert!(r.status().contains("cancelled"), "{}", r.status());
    r.healthy();
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn offline_resample_without_a_project_folder_says_so() {
    let mut r = Rig::bundled();
    let before = r.m.kit.pads[14].sample;
    r.shift_pad(10);
    r.hit(14, 100);
    assert!(r.status().contains("project folder"), "{}", r.status());
    assert_eq!(r.m.kit.pads[14].sample, before);
    assert_eq!(r.m.screen, ScreenId::Resample, "it stays open");
}

fn wav_header(bytes: &[u8]) -> (u16, u16, u32, u16) {
    assert_eq!(&bytes[..4], b"RIFF");
    assert_eq!(&bytes[8..12], b"WAVE");
    let mut at = 12;
    while at + 8 <= bytes.len() {
        let size = u32::from_le_bytes(bytes[at + 4..at + 8].try_into().unwrap()) as usize;
        if &bytes[at..at + 4] == b"fmt " {
            let b = &bytes[at + 8..];
            return (
                u16::from_le_bytes([b[0], b[1]]),
                u16::from_le_bytes([b[2], b[3]]),
                u32::from_le_bytes([b[4], b[5], b[6], b[7]]),
                u16::from_le_bytes([b[14], b[15]]),
            );
        }
        at += 8 + size + (size & 1);
    }
    panic!("no fmt chunk");
}

#[test]
fn a_stored_take_is_a_24_bit_44_1_khz_file() {
    let dir = scratch("take-format");
    let (sampling, ctl) = fake(48_000, 1);
    let mut r = Rig::project(&dir, false);
    r.m = r.m.with_sampling(sampling);
    r.tap("samplerecord");
    r.hit(13, 100);
    feed(&ctl, 9_600, 0.5);
    wait(&mut r, |r| {
        r.m.sampling.as_ref().unwrap().status().recorded_frames >= 9_600
    });
    let before = r.m.kit.pads[13].sample;
    r.tap("stop");
    wait(&mut r, |r| r.m.kit.pads[13].sample != before);
    let path = dir.join("samples/rec-A14.wav");
    assert!(path.exists(), "{}", r.status());
    let bytes = std::fs::read(&path).unwrap();
    let (format, channels, rate, bits) = wav_header(&bytes);
    assert!(format == 1 || format == 0xFFFE, "PCM: {format}");
    assert_eq!(bits, 24);
    assert_eq!(rate, 44_100, "a 48 kHz input is stored at 44.1 kHz");
    assert!(channels >= 1);
    let idx = r.m.kit.pads[13].sample.unwrap();
    let seconds = r.m.kit.samples[idx].frames() as f64 / r.m.kit.samples[idx].rate as f64;
    assert!((0.15..0.25).contains(&seconds), "0.2 s was fed: {seconds}");
    assert_eq!(r.m.kit.samples[idx].rate, 44_100);
    r.healthy();
    std::fs::remove_dir_all(&dir).unwrap();
}
