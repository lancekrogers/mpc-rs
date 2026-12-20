use mpc_audio::InputSpec;
use mpc_audio::fake::FakeInputs;
use mpc_core::record::RecConfig;

use super::Rig;
use crate::capture::Sampling;
use crate::panel::engine::screen::ScreenId;

#[test]
fn sample_record_takes_a_fake_input_onto_a_tapped_pad() {
    let (host, ctl) = FakeInputs::new(&["Test In"], None, 48_000, 1);
    let mut sampling = Sampling::new(Box::new(host), RecConfig::default());
    sampling.select(&InputSpec::Index(0)).unwrap();
    let mut r = Rig::bundled();
    r.m.sampling = Some(sampling);
    r.tap("samplerecord");
    assert_eq!(r.m.screen, ScreenId::Record);
    assert!(r.text().contains("state: Waiting"), "{}", r.text());
    r.hit(12, 100);
    assert!(r.status().contains("recording to A13"), "{}", r.status());
    let tone: Vec<f32> = (0..9_600).map(|i| 0.5 * (i as f32 * 0.05).sin()).collect();
    for block in tone.chunks(480) {
        assert!(ctl.feed(block));
    }
    let until = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while r.m.sampling.as_ref().unwrap().status().recorded_frames < 9_600
        && std::time::Instant::now() < until
    {
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    r.run(0.02);
    let meters = r.view().meters;
    assert!(
        meters.input.is_some() && meters.hold_left > 0.3,
        "input meters replace the output: {meters:?}"
    );
    r.tap("samplerecord");
    assert_eq!(
        r.m.screen,
        ScreenId::Sample,
        "SAMPLE RECORD lands in Sample Mode"
    );
    assert_eq!(r.m.sel, 12);
    for _ in 0..50 {
        r.run(0.01);
        if r.m.kit.pads[12].sample.is_some() {
            break;
        }
    }
    assert!(r.m.kit.pads[12].sample.is_some(), "{}", r.status());
    r.hit(12, 120);
    assert!(super::peak(&r.run(0.05)) > 0.05, "the take plays");
    r.shift_tap("sample");
    assert_eq!(r.m.screen, ScreenId::InputConfig);
    r.turn("k3", 30);
    assert_eq!(r.m.ui.record.threshold_db, -66.0);
    r.tap("b3");
    assert_eq!(r.m.screen, ScreenId::Sample);
    r.healthy();
}

#[test]
fn without_an_input_sample_record_says_so() {
    let mut r = Rig::bundled();
    r.tap("samplerecord");
    assert!(r.status().contains("no input device"), "{}", r.status());
    r.hit(0, 100);
    assert!(r.status().contains("sampling is off"), "{}", r.status());
}

fn fake(channels: u16) -> (Sampling, mpc_audio::fake::FakeControl) {
    let (host, ctl) = FakeInputs::new(&["Test In"], None, 48_000, channels);
    let mut sampling = Sampling::new(Box::new(host), RecConfig::default());
    sampling.select(&InputSpec::Index(0)).unwrap();
    (sampling, ctl)
}

fn wait(r: &mut Rig, done: impl Fn(&Rig) -> bool) {
    let until = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while !done(r) && std::time::Instant::now() < until {
        std::thread::sleep(std::time::Duration::from_millis(2));
        r.run(0.005);
    }
}

fn tone(ctl: &mpc_audio::fake::FakeControl, frames: usize, channels: usize) {
    let data: Vec<f32> = (0..frames * channels)
        .map(|i| 0.5 * ((i / channels) as f32 * 0.05).sin())
        .collect();
    for block in data.chunks(480 * channels) {
        assert!(ctl.feed(block));
    }
}

#[test]
fn recall_listens_only_while_a_sampling_screen_is_open_and_lands_on_a_free_pad() {
    let dir = super::scratch("recall");
    let (sampling, ctl) = fake(2);
    let mut r = Rig::project(&dir, false);
    r.m = r.m.with_sampling(sampling);
    r.run(0.02);
    assert!(
        !ctl.is_open(),
        "no input opened outside the sampling screens"
    );
    r.shift_tap("samplerecord");
    assert!(r.status().contains("open SAMPLE RECORD"), "{}", r.status());
    r.tap("samplerecord");
    r.run(0.02);
    assert!(ctl.is_open(), "SAMPLE RECORD listens for Recall");
    tone(&ctl, 9_600, 2);
    std::thread::sleep(std::time::Duration::from_millis(50));
    let free = mpc_core::recall::next_free_pad(&r.m.session.project, 0).unwrap();
    r.shift_tap("samplerecord");
    assert!(r.status().starts_with("RECALL recorded"), "{}", r.status());
    assert_eq!(r.m.sel, free);
    assert!(r.m.kit.pads[free].sample.is_some());
    let wrote = std::fs::read_dir(dir.join("samples"))
        .unwrap()
        .filter_map(|e| e.ok())
        .any(|e| e.file_name().to_string_lossy().starts_with("recall-"));
    assert!(wrote, "the recall is a file in samples/");
    r.tap("sample");
    r.run(0.02);
    assert!(
        !ctl.is_open(),
        "leaving the sampling screens closes the input"
    );
    r.healthy();
}

#[test]
fn a_take_is_written_to_samples_as_it_records_and_put_on_its_pad() {
    let dir = super::scratch("longtake");
    let (sampling, ctl) = fake(1);
    let mut r = Rig::project(&dir, false);
    r.m = r.m.with_sampling(sampling);
    let cap = r.m.sampling.as_ref().unwrap().config().max_seconds;
    assert_eq!(cap, mpc_core::limits::MAX_SAMPLE_SECONDS);
    r.tap("samplerecord");
    r.hit(13, 100);
    tone(&ctl, 9_600, 1);
    wait(&mut r, |r| {
        r.m.sampling.as_ref().unwrap().status().recorded_frames >= 9_600
    });
    let before = r.m.kit.pads[13].sample;
    r.tap("stop");
    wait(&mut r, |r| r.m.kit.pads[13].sample != before);
    assert_ne!(r.m.kit.pads[13].sample, before, "{}", r.status());
    assert!(r.status().contains("./samples/rec-A14"), "{}", r.status());
    assert!(dir.join("samples/rec-A14.wav").exists());
    let lib = &r.m.session.project.library;
    assert!(lib.iter().any(|e| e.path().starts_with("./samples/rec-")));
    r.healthy();
}

#[test]
fn k1_walks_the_guide_sources_and_keeps_the_channels_in_the_project() {
    let (sampling, _ctl) = fake(2);
    let mut r = Rig::bundled();
    r.m = r.m.with_sampling(sampling);
    r.tap("samplerecord");
    assert!(r.text().contains("REAR"), "{}", r.text());
    r.turn("k1", 1);
    assert_eq!(
        r.m.sampling.as_ref().unwrap().channels(),
        mpc_core::record_source::InputChannels::Mono(0)
    );
    assert_eq!(r.m.session.project.rest["record"]["channels"], "1");
    r.turn("k1", 2);
    assert_eq!(
        r.m.sampling.as_ref().unwrap().source(),
        mpc_audio::Source::Resample
    );
    r.turn("k1", 1);
    assert!(r.status().contains("needs the hardware"), "{}", r.status());
    assert_eq!(
        r.m.sampling.as_ref().unwrap().source(),
        mpc_audio::Source::Resample
    );
}

#[test]
fn mic_takes_the_default_input_and_rear_goes_back_to_the_chosen_one() {
    let (host, _ctl) = FakeInputs::new(
        &["Interface", "Built-in Mic"],
        Some("Built-in Mic"),
        48_000,
        2,
    );
    let mut sampling = Sampling::new(Box::new(host), RecConfig::default());
    sampling.select(&InputSpec::Index(0)).unwrap();
    let mut r = Rig::bundled();
    r.m = r.m.with_sampling(sampling);
    r.tap("samplerecord");
    r.turn("k1", -1);
    assert!(r.text().contains("MIC"), "{}", r.text());
    assert_eq!(
        r.m.sampling.as_ref().unwrap().selected().as_deref(),
        Some("Built-in Mic")
    );
    r.turn("k1", 1);
    assert!(r.text().contains("REAR"), "{}", r.text());
    assert_eq!(
        r.m.sampling.as_ref().unwrap().selected().as_deref(),
        Some("Interface")
    );
    r.healthy();
}

#[test]
fn a_take_cut_short_by_a_crash_is_recovered_when_the_project_opens() {
    let dir = super::scratch("recover");
    drop(Rig::project(&dir, false));
    let samples = dir.join("samples");
    let part = mpc_core::take_stream::part_path(&samples, "rec-A05");
    let mut f = mpc_core::take_stream::TakeFile::create(&part, 44_100).unwrap();
    f.push(&[0.25; 4410], &[0.25; 4410]).unwrap();
    f.checkpoint().unwrap();
    std::mem::forget(f);
    let r = Rig::project(&dir, false);
    assert!(r.status().contains("recovered"), "{}", r.status());
    assert!(!part.exists());
}

#[test]
fn sample_record_pressed_again_listens_once_the_input_can_be_opened() {
    let (host, ctl) = FakeInputs::new(&["Mic"], None, 48_000, 1);
    let mut sampling = Sampling::new(Box::new(host), RecConfig::default());
    sampling.select(&InputSpec::Index(0)).unwrap();
    let mut r = Rig::bundled();
    r.m.sampling = Some(sampling);
    let listening = |r: &Rig| r.m.sampling.as_ref().unwrap().listening();
    ctl.set_devices(&[]);
    r.tap("samplerecord");
    r.run(0.02);
    assert!(r.status().contains("not listening"), "{}", r.status());
    ctl.set_devices(&["Mic"]);
    r.run(0.02);
    assert!(!listening(&r), "not by itself");
    r.tap("samplerecord");
    r.run(0.02);
    assert!(listening(&r) && r.m.screen == ScreenId::Record);
    assert!(!r.status().contains("not listening"), "{}", r.status());
}
