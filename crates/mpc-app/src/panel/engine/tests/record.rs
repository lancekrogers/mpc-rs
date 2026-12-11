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
