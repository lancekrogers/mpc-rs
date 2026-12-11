//! Settings: the input picked by id, the filtered listing, the visible errors on Sample
//! Record, and nothing opened by looking.

use mpc_audio::InputSpec;
use mpc_audio::fake::{FakeControl, FakeInputs, alsa_laptop_listing};
use mpc_core::record::RecConfig;

use super::screen::ScreenId;
use super::tests::Rig;
use crate::capture::{INPUT_ID_KEY, Sampling};
use crate::panel::model::PanelAction;

fn host(listing: &[(&str, &str)], default: Option<&str>) -> (Sampling, FakeControl) {
    let (host, ctl) = FakeInputs::new(&[], default, 48_000, 2);
    ctl.set_listing(listing);
    (Sampling::new(Box::new(host), RecConfig::default()), ctl)
}

fn rig_with(sampling: Sampling) -> Rig {
    let mut r = Rig::bundled();
    r.m = r.m.with_sampling(sampling);
    r
}

fn wait(r: &mut Rig, done: impl Fn(&Rig) -> bool) {
    let until = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while !done(r) && std::time::Instant::now() < until {
        std::thread::sleep(std::time::Duration::from_millis(2));
        r.run(0.005);
    }
}

fn open_settings(r: &mut Rig) {
    r.tap("inputpick");
    assert_eq!(r.m.screen, ScreenId::Settings);
}

/// Opens the input list and picks row `i` with the encoder.
fn pick(r: &mut Rig, i: i32) {
    r.m.ui.settings.at = 0;
    r.tap("encoder");
    assert!(r.m.ui.settings.picking.is_some(), "{}", r.status());
    r.turn("encoder", -20);
    r.turn("encoder", i);
    r.tap("encoder");
    assert!(r.m.ui.settings.picking.is_none());
}

#[test]
fn equal_labels_resolve_to_the_device_picked_by_id_and_the_next_take_uses_it() {
    let (sampling, ctl) = host(
        &[
            ("usb:1", "USB Audio [usb:1]"),
            ("usb:2", "USB Audio [usb:2]"),
        ],
        Some("usb:1"),
    );
    let mut r = rig_with(sampling);
    open_settings(&mut r);
    assert!(ctl.opened().is_empty(), "showing Settings opens nothing");
    pick(&mut r, 1);
    assert!(r.status().contains("USB Audio [usb:2]"), "{}", r.status());
    assert_eq!(
        r.m.session.project.app.as_ref().unwrap()[INPUT_ID_KEY],
        "usb:2"
    );
    assert_eq!(
        r.m.session.project.rest["record"]["source"],
        "USB Audio [usb:2]"
    );
    assert!(r.status().contains("for this session"), "{}", r.status());
    assert!(ctl.opened().is_empty(), "picking opens nothing");
    r.tap("b1");
    r.tap("samplerecord");
    assert!(r.text().contains("USB Audio [usb:2]"), "{}", r.text());
    r.hit(4, 100);
    wait(&mut r, |_| !ctl.opened().is_empty());
    assert_eq!(ctl.opened().last().map(String::as_str), Some("usb:2"));
    r.tap("stop");
}

#[test]
fn a_saved_id_is_found_again_and_its_label_stands_in_when_the_id_is_gone() {
    let (mut sampling, _ctl) = host(&[("a", "Mic"), ("b", "Mic 2")], None);
    let spec = InputSpec::saved_id(Some("b"), Some("Mic")).unwrap();
    sampling.select(&spec).unwrap();
    assert_eq!(sampling.selected_device().unwrap().id, "b");
    let spec = InputSpec::saved_id(Some("gone"), Some("Mic")).unwrap();
    sampling.select(&spec).unwrap();
    assert_eq!(sampling.selected_device().unwrap().id, "a");
}

#[test]
fn the_laptop_listing_offers_the_system_default_and_the_codec_only() {
    let raw = alsa_laptop_listing();
    assert_eq!(raw.len(), 18);
    let kept = mpc_audio::alsa_inputs(&raw, "alsa:", false);
    let pairs: Vec<(&str, &str)> = kept
        .iter()
        .map(|d| (d.id.as_str(), d.label.as_str()))
        .collect();
    let (sampling, ctl) = host(&pairs, Some("alsa:default"));
    let mut r = rig_with(sampling);
    open_settings(&mut r);
    r.tap("encoder");
    let text = r.text();
    assert!(text.contains(mpc_audio::SYSTEM_DEFAULT), "{text}");
    assert!(text.contains("HD-Audio Generic, ALC245 Analog"), "{text}");
    for gone in [
        "Discard all samples",
        "Rate Converter",
        "JACK",
        "Open Sound",
        "upmix",
    ] {
        assert!(!text.contains(gone), "{gone} is offered: {text}");
    }
    assert_eq!(r.m.ui.settings.devices.len(), 2);
    assert!(ctl.opened().is_empty());
}

#[test]
fn visiting_settings_opens_nothing_and_test_opens_the_input_until_turned_off() {
    let (sampling, ctl) = host(&[("in", "Line In")], Some("in"));
    let mut r = rig_with(sampling);
    r.m.sampling
        .as_mut()
        .unwrap()
        .select(&InputSpec::Default)
        .unwrap();
    open_settings(&mut r);
    for _ in 0..5 {
        r.turn("encoder", 1);
        r.run(0.01);
    }
    r.turn("encoder", -5);
    r.run(0.05);
    assert!(ctl.opened().is_empty(), "looking opens nothing");
    assert!(r.text().contains("OFF (B2 TEST)"), "{}", r.text());
    r.tap("b2");
    r.run(0.02);
    assert!(ctl.is_open(), "TEST opens the input");
    let tone: Vec<f32> = (0..9_600).map(|i| 0.5 * (i as f32 * 0.05).sin()).collect();
    for b in tone.chunks(960) {
        ctl.feed(b);
    }
    wait(&mut r, |r| r.m.ui.record.peak > 0.2);
    assert!(r.text().contains(" dB"), "{}", r.text());
    r.tap("b2");
    r.run(0.02);
    assert!(!ctl.is_open(), "TEST off closes it");
    r.tap("b2");
    r.run(0.02);
    assert!(ctl.is_open());
    r.tap("b1");
    r.run(0.02);
    assert!(!ctl.is_open(), "leaving Settings closes it");
}

#[test]
fn an_input_that_opens_but_never_calls_back_is_named_on_the_record_screen() {
    let (sampling, ctl) = host(&[("dead", "Dead Input")], Some("dead"));
    ctl.set_silent("dead");
    let mut r = rig_with(sampling);
    r.m.sampling
        .as_mut()
        .unwrap()
        .select(&InputSpec::Default)
        .unwrap();
    r.tap("samplerecord");
    r.hit(2, 100);
    r.run(0.5);
    assert!(!r.text().contains("sends no audio"), "not before a second");
    r.run(0.7);
    let text = r.text();
    assert!(
        text.contains("Input Dead Input opened but sends no audio"),
        "{text}"
    );
    assert!(
        text.contains("takes stay in memory and are not saved"),
        "{text}"
    );
}

#[test]
fn a_take_that_cannot_start_says_why_with_the_device_label() {
    let (sampling, ctl) = host(&[("x", "Gone Mic")], Some("x"));
    let mut r = rig_with(sampling);
    r.m.sampling
        .as_mut()
        .unwrap()
        .select(&InputSpec::Default)
        .unwrap();
    ctl.set_listing(&[]);
    r.tap("samplerecord");
    r.hit(0, 100);
    let text = r.text();
    assert!(text.contains("Gone Mic"), "{text}");
    assert!(
        text.contains("could not start") || text.contains("failed"),
        "{text}"
    );
}

#[test]
fn the_settings_button_and_input_config_and_midi_config_reach_settings() {
    let mut r = Rig::bundled();
    r.shift_tap("sample");
    assert_eq!(r.m.screen, ScreenId::InputConfig);
    r.tap("b2");
    assert_eq!(r.m.screen, ScreenId::Settings);
    r.tap("b1");
    assert_eq!(r.m.screen, ScreenId::Sample);
    r.shift_pad(7);
    r.tap("b3");
    assert_eq!(r.m.screen, ScreenId::Settings);
    r.act(PanelAction::Turn {
        control: "arrows",
        steps: -1,
        shift: false,
    });
    r.tap("b1");
    assert_eq!(r.m.screen, ScreenId::Sample);
}
