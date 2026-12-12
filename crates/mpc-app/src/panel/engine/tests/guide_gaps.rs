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

struct Wire(std::sync::Arc<std::sync::Mutex<Vec<Vec<u8>>>>);

impl mpc_audio::MidiSink for Wire {
    fn send(&mut self, message: &[u8]) -> Result<(), String> {
        self.0.lock().unwrap().push(message.to_vec());
        Ok(())
    }
}

/// A rig whose engine stamps clock and sequenced notes for a MIDI output on `wire`.
fn midi_rig(settings: mpc_core::midi_sync::MidiSettings) -> (Rig, Wire) {
    let mut r = Rig::bundled();
    let (out, feed) = mpc_audio::clock_pair(super::tests::RATE);
    let shared = out.shared().clone();
    r.m.backend().unwrap().engine_mut().set_clock_out(out);
    let (mut link, _tx) = crate::midi_link::MidiLink::idle(settings);
    let wire = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let sink = mpc_audio::MidiOut::spawn(Box::new(Wire(wire.clone())), Some(feed)).unwrap();
    link.set_out(sink);
    link.set_clock(shared);
    r.m.ui.midi_in.map = link.map.clone();
    r.m.link = Some(link);
    (r, Wire(wire))
}

fn wait_for(wire: &Wire, n: usize) -> Vec<Vec<u8>> {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
    while wire.0.lock().unwrap().len() < n && std::time::Instant::now() < deadline {
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    wire.0.lock().unwrap().clone()
}

#[test]
fn sequenced_notes_go_out_on_pad_midi_out_with_their_note_off() {
    use mpc_core::midi_sync::{MidiSettings, PadMidiOut};
    let settings = MidiSettings {
        pad_out: PadMidiOut::Always,
        out_channel: 2,
        ..MidiSettings::default()
    };
    let (mut r, wire) = midi_rig(settings);
    let ppq = mpc_core::timing::PPQ;
    let seq = &mut r.m.session.project.sequences[0];
    seq.events
        .push(mpc_core::project::NoteEvent::new(0, 3, 90, ppq / 4));
    seq.events
        .push(mpc_core::project::NoteEvent::new(ppq, 5, 70, ppq / 4));
    r.m.sequence_changed(0);
    let map = r.m.link.as_ref().unwrap().map.clone();
    let note = |pad: u8| map.notes.notes_for(pad).next().unwrap();
    r.tap("play");
    r.run(0.7);
    r.tap("stop");
    let got = wait_for(&wire, 4);
    assert_eq!(
        got,
        vec![
            vec![0x92, note(3), 90],
            vec![0x82, note(3), 0],
            vec![0x92, note(5), 70],
            vec![0x82, note(5), 0],
        ],
        "each event with its Note Off after its length, on the MIDI Out Channel"
    );
}

#[test]
fn sequenced_notes_follow_never_and_empty() {
    use mpc_core::midi_sync::{MidiSettings, PadMidiOut};
    let empty = MidiSettings {
        pad_out: PadMidiOut::Empty,
        ..MidiSettings::default()
    };
    let (mut r, wire) = midi_rig(empty);
    let silent = (0..16).find(|&p| r.m.kit.pads[p].sample.is_none());
    let with = (0..16).find(|&p| r.m.kit.pads[p].sample.is_some()).unwrap();
    let seq = &mut r.m.session.project.sequences[0];
    seq.events
        .push(mpc_core::project::NoteEvent::new(0, with as u8, 100, 240));
    if let Some(p) = silent {
        seq.events
            .push(mpc_core::project::NoteEvent::new(0, p as u8, 100, 240));
    }
    r.m.sequence_changed(0);
    r.tap("play");
    r.run(0.3);
    r.tap("stop");
    let got = wait_for(&wire, if silent.is_some() { 2 } else { 1 });
    let ons = got.iter().filter(|m| m[0] & 0xF0 == 0x90).count();
    assert_eq!(
        ons,
        silent.map_or(0, |_| 1),
        "Empty: only pads without a sample send"
    );

    let (mut r, wire) = midi_rig(MidiSettings::default());
    let seq = &mut r.m.session.project.sequences[0];
    seq.events
        .push(mpc_core::project::NoteEvent::new(0, 0, 100, 240));
    r.m.sequence_changed(0);
    r.tap("play");
    r.run(0.3);
    std::thread::sleep(std::time::Duration::from_millis(400));
    assert!(wire.0.lock().unwrap().is_empty(), "Never sends nothing");
}

#[test]
fn the_waveform_shows_a_playhead_while_the_pad_plays() {
    let mut r = Rig::bundled();
    r.tap("sample");
    let pad = (0..16).find(|&p| r.m.kit.pads[p].sample.is_some()).unwrap();
    r.hit(pad, 100);
    r.run(0.03);
    let first = r.m.controller().unwrap().status().playhead(r.m.sel);
    assert!(r.text().contains("playhead: Some("), "{}", r.text());
    let at = first.expect("the selected pad plays");
    assert!(at > 0.0 && at < 1.0, "{at}");
    r.run(0.05);
    let later =
        r.m.controller()
            .unwrap()
            .status()
            .playhead(r.m.sel)
            .unwrap_or(1.0);
    assert!(later > at, "it moves: {at} then {later}");
    r.tap("stop");
    r.run(1.0);
    assert!(r.text().contains("playhead: None"), "{}", r.text());
}

#[test]
fn a_take_is_drawn_as_it_records() {
    let (host, ctl) = mpc_audio::fake::FakeInputs::new(&["In"], Some("In"), 48_000, 2);
    let mut sampling =
        crate::capture::Sampling::new(Box::new(host), mpc_core::record::RecConfig::default());
    sampling.select(&mpc_audio::InputSpec::Index(0)).unwrap();
    let mut r = Rig::bundled();
    r.m = r.m.with_sampling(sampling);
    r.tap("samplerecord");
    assert!(r.text().contains("take: None"));
    r.hit(9, 100);
    r.run(0.05);
    let tone: Vec<f32> = (0..9_600 * 2)
        .map(|i| 0.5 * ((i / 2) as f32 * 0.05).sin())
        .collect();
    for b in tone.chunks(960) {
        ctl.feed(b);
    }
    let until = std::time::Instant::now() + std::time::Duration::from_secs(3);
    while !r.text().contains("take: Some(") && std::time::Instant::now() < until {
        std::thread::sleep(std::time::Duration::from_millis(2));
        r.run(0.005);
    }
    assert!(r.text().contains("take: Some("), "{}", r.status());
    r.tap("stop");
}

#[test]
fn the_compressor_screen_meters_its_gain_reduction() {
    let dir = super::tests::scratch("gr");
    let mut r = Rig::project(&dir, true);
    r.shift_pad(4);
    for _ in 0..12 {
        r.act(crate::panel::model::PanelAction::Turn {
            control: "k3",
            steps: 30,
            shift: false,
        });
        r.run(0.01);
    }
    let amount = r.m.session.fx.compressor.amount;
    assert!(amount > 0.5, "{amount}");
    if r.m.session.fx.compressor.bypass {
        r.tap("b3");
    }
    assert!(!r.m.session.fx.compressor.bypass);
    let gr = |r: &Rig| r.m.controller().unwrap().status().reduction_db();
    r.run(0.05);
    assert_eq!(gr(&r), 0.0, "silence is not reduced");
    r.tap("sample");
    for pad in 0..4 {
        r.hit(pad, 127);
    }
    let heard = super::tests::peak(&r.run(0.1));
    assert!(heard > 0.1, "{heard}");
    assert!(gr(&r) > 1.0, "{}", gr(&r));
    r.shift_pad(4);
    assert!(!r.text().contains("reduction_db: 0.0"), "{}", r.text());
}

fn set_midi_row(r: &mut Rig, name: &str, value: &str) {
    use super::midi_config;
    if r.m.screen != super::screen::ScreenId::MidiConfig {
        r.shift_pad(7);
    }
    let rows = midi_config::rows(&r.m);
    let at = rows.iter().position(|(l, _)| l == name).unwrap() as i32;
    r.turn("encoder", at - midi_config::selected(&r.m) as i32);
    for _ in 0..3 {
        if midi_config::rows(&r.m)[at as usize].1 == value {
            return;
        }
        r.tap("plus");
    }
    assert_eq!(midi_config::rows(&r.m)[at as usize].1, value);
}

#[test]
fn midi_sync_out_mtc_sends_a_full_frame_then_quarter_frames_while_playing() {
    let (mut r, wire) = midi_rig(mpc_core::midi_sync::MidiSettings::default());
    set_midi_row(&mut r, "MIDI Sync Out", "MTC");
    assert!(r.status().contains("MIDI Sync Out: MTC"), "{}", r.status());
    r.tap("main");
    r.tap("play");
    r.run(0.5);
    r.tap("stop");
    let got = wait_for(&wire, 1 + 50);
    assert_eq!(
        got[0],
        mpc_core::midi_sync::full_frame(0.0).to_vec(),
        "a full frame at the start"
    );
    let quarters = got.iter().filter(|m| m[0] == 0xF1).count();
    assert!(
        (50..=64).contains(&quarters),
        "{quarters} quarter frames in 0.5 s"
    );
    assert!(
        got.iter().all(|m| m[0] == 0xF1 || m[0] == 0xF0),
        "no clock with MTC"
    );
    assert_eq!(
        &got[1][..],
        &[0xF1, 0x00][..],
        "piece 0 of 00:00:00:00 first"
    );
}

#[test]
fn midi_sync_in_mtc_locates_starts_and_stops_the_transport() {
    use mpc_core::midi_sync::{full_frame, quarter_frame, ticks_at};
    let mut r = Rig::bundled();
    let (mut link, tx) = crate::midi_link::MidiLink::idle(Default::default());
    let sender = r.m.audio.controller_mut().unwrap().take_sender().unwrap();
    link.listen(sender, tx);
    r.m.ui.midi_in.map = link.map.clone();
    r.m.link = Some(link);
    set_midi_row(&mut r, "MIDI Sync In", "MTC");
    r.tap("main");
    let bpm = r.m.controller().unwrap().status().transport().bpm;
    let len = r.m.controller().unwrap().status().transport().length;
    let secs = 2.0 + 4.0 / 30.0;
    r.m.link.as_ref().unwrap().receive(&full_frame(secs));
    r.run(0.02);
    let t = r.m.controller().unwrap().status().transport();
    assert!(!t.playing);
    let want = ticks_at(secs, bpm).rem_euclid(len);
    assert!(
        (t.tick - want).abs() < 1.0,
        "located to {} not {want}",
        t.tick
    );

    let q0 = (secs * 120.0).round() as u64;
    for q in q0..q0 + 8 {
        r.m.link.as_ref().unwrap().receive(&quarter_frame(q));
    }
    r.run(0.05);
    let t = r.m.controller().unwrap().status().transport();
    assert!(t.playing, "the eighth quarter frame starts the transport");
    assert!(r.m.link.as_ref().unwrap().following());
    let from = ticks_at(secs + 1.75 / 30.0, bpm);
    let ahead = (t.tick - from).rem_euclid(len);
    assert!(ahead < ticks_at(0.2, bpm), "{} from {from}", t.tick);

    std::thread::sleep(std::time::Duration::from_millis(300));
    r.run(0.05);
    assert!(
        !r.m.controller().unwrap().status().transport().playing,
        "time code stopped coming: the transport stops"
    );
}

#[test]
fn erase_and_a_knob_erase_that_parameters_automation_after_b3() {
    use mpc_core::project::{AutoEvent, AutoParam};
    let mut r = Rig::bundled();
    let seq = &mut r.m.session.project.sequences[0];
    for (tick, pad, param) in [
        (0, 0, AutoParam::Volume),
        (480, 0, AutoParam::Volume),
        (0, 0, AutoParam::Pan),
        (0, 1, AutoParam::Volume),
    ] {
        seq.automation.push(AutoEvent {
            tick,
            pad,
            param,
            value: -3.0,
            extra: None,
        });
    }
    r.m.sequence_changed(0);
    r.tap("sample");
    r.tap("b1");
    assert_eq!(r.view().dials["k1"].label, "VOLUME", "the MIX page");
    let volume_before = r.m.pad(0).volume_db;
    let autos = |r: &Rig| r.m.session.project.sequences[0].automation.len();

    r.press("erase");
    r.turn("k1", 1);
    r.release("erase");
    assert!(r.status().contains("B3 Do It"), "{}", r.status());
    assert_eq!(r.m.pad(0).volume_db, volume_before, "the knob did not move");
    assert_eq!(r.tab(0), "CANCEL");
    r.tap("b1");
    assert_eq!(autos(&r), 4, "cancelled");
    assert_ne!(r.tab(0), "CANCEL");

    r.press("erase");
    r.turn("k1", -1);
    r.release("erase");
    r.tap("b3");
    let left: Vec<_> = r.m.session.project.sequences[0]
        .automation
        .iter()
        .map(|a| (a.pad, a.param))
        .collect();
    assert_eq!(left, [(0, AutoParam::Pan), (1, AutoParam::Volume)]);
    assert!(r.status().contains("2 VOLUME"), "{}", r.status());
    r.shift_tap("minus");
    assert_eq!(autos(&r), 4, "undo brings it back");

    r.press("erase");
    r.turn("k1", 1);
    r.release("erase");
    assert_eq!(r.tab(2), "DO IT");
    r.tap("seq");
    assert_ne!(r.tab(2), "DO IT", "leaving the page drops the question");
    r.tap("b3");
    r.tap("sample");
    assert_eq!(autos(&r), 4, "B3 elsewhere erases nothing");

    r.press("erase");
    r.turn("k2", 1);
    r.release("erase");
    assert!(!r.status().contains("B3 Do It"), "{}", r.status());

    let target = super::takeover::fader_target(&r.m);
    assert_eq!(
        target,
        super::params::P::Volume,
        "the FADER's default target"
    );
    r.press("erase");
    r.set("fader", 0.2);
    r.release("erase");
    r.tap("b3");
    assert_eq!(
        r.m.session.project.sequences[0].automation.len(),
        2,
        "ERASE + the FADER erases what it controls"
    );
}

#[test]
fn reset_factory_settings_asks_then_restores_midi_and_takeover() {
    use mpc_core::control::TakeoverModes;
    use mpc_core::midi_sync::{MidiSettings, SyncMode};
    let (mut r, _wire) = midi_rig(MidiSettings::default());
    set_midi_row(&mut r, "MIDI Sync Out", "MTC");
    set_midi_row(&mut r, "Param Takeover", "Instant");
    let changed = super::midi_config::modes(&r.m);
    assert_ne!(changed, TakeoverModes::default());
    let last = super::midi_config::rows(&r.m).len() as i32 - 1;
    let to_reset = |r: &mut Rig| {
        r.turn("encoder", last - super::midi_config::selected(&r.m) as i32);
        assert!(r.status().contains("B3 YES"), "{}", r.status());
        assert_eq!((r.tab(0), r.tab(2)), ("NO".into(), "YES".into()));
    };
    to_reset(&mut r);
    r.tap("b1");
    assert_eq!(r.m.screen, super::screen::ScreenId::MidiConfig, "NO stays");
    assert_eq!(super::midi_config::settings(&r.m).sync_out, SyncMode::Mtc);
    assert_eq!(super::midi_config::modes(&r.m), changed);

    r.m.session
        .project
        .app
        .get_or_insert_with(Default::default)
        .insert(crate::capture::REC_GAIN_KEY.into(), 6.0.into());
    assert_eq!(super::record::rec_gain_db(&r.m), 6.0);
    to_reset(&mut r);
    r.tap("b3");
    assert_eq!(
        super::record::rec_gain_db(&r.m),
        0.0,
        "REC GAIN back to 0 dB"
    );
    assert_eq!(super::midi_config::settings(&r.m), MidiSettings::default());
    assert_eq!(r.m.link.as_ref().unwrap().settings, MidiSettings::default());
    assert_eq!(super::midi_config::modes(&r.m), TakeoverModes::default());
    assert!(r.m.session.dirty);
    assert_eq!(r.tab(0), "BACK");
}

#[test]
fn rec_gain_in_settings_scales_the_input_before_the_meter_and_the_take() {
    let (host, ctl) = mpc_audio::fake::FakeInputs::new(&["In"], Some("In"), 48_000, 2);
    let mut sampling =
        crate::capture::Sampling::new(Box::new(host), mpc_core::record::RecConfig::default());
    sampling.select(&mpc_audio::InputSpec::Index(0)).unwrap();
    let mut r = Rig::bundled();
    r.m = r.m.with_sampling(sampling);
    let level = |r: &mut Rig| {
        r.m.ui.record.peak = 0.0;
        let tone: Vec<f32> = (0..4_800 * 2)
            .map(|i| 0.2 * ((i / 2) as f32 * 0.05).sin())
            .collect();
        let until = std::time::Instant::now() + std::time::Duration::from_secs(3);
        while r.m.ui.record.peak < 0.05 && std::time::Instant::now() < until {
            for b in tone.chunks(960) {
                ctl.feed(b);
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
            r.run(0.01);
        }
        r.m.ui.record.peak
    };
    r.tap("samplerecord");
    let plain = level(&mut r);
    assert!((plain - 0.2).abs() < 0.03, "{plain}");

    r.tap("inputpick");
    let rows = super::settings::rows(&r.m);
    let at = rows.iter().position(|(l, _)| l == "Rec Gain").unwrap();
    assert_eq!(rows[at].1, "+0 dB");
    r.m.ui.settings.at = 0;
    r.turn("encoder", at as i32);
    for _ in 0..6 {
        r.tap("plus");
    }
    assert!(r.status().contains("REC GAIN +6 dB"), "{}", r.status());
    assert_eq!(super::settings::rows(&r.m)[at].1, "+6 dB");
    r.tap("samplerecord");
    let louder = level(&mut r);
    assert!((louder / plain - 2.0).abs() < 0.15, "{plain} -> {louder}");
    assert_eq!(
        r.m.session.project.app.as_ref().unwrap()[crate::capture::REC_GAIN_KEY],
        6.0,
        "kept with the project"
    );
    r.tap("stop");
}

#[test]
fn a_held_sequenced_note_gets_its_note_off_when_play_stops() {
    use mpc_core::midi_sync::{MidiSettings, PadMidiOut};
    let settings = MidiSettings {
        pad_out: PadMidiOut::Always,
        ..MidiSettings::default()
    };
    let (mut r, wire) = midi_rig(settings);
    r.tap("sample");
    r.hit(0, 100);
    r.shift_tap("chop");
    assert!(r.m.pad(0).note_on);
    let ppq = mpc_core::timing::PPQ;
    let seq = &mut r.m.session.project.sequences[0];
    seq.events
        .push(mpc_core::project::NoteEvent::new(0, 0, 90, ppq * 3));
    r.m.sequence_changed(0);
    wait_for(&wire, 2);
    wire.0.lock().unwrap().clear();
    r.tap("play");
    r.run(0.3);
    r.tap("stop");
    r.run(0.05);
    wait_for(&wire, 2);
    std::thread::sleep(std::time::Duration::from_millis(200));
    let got = wire.0.lock().unwrap().clone();
    let note =
        r.m.link
            .as_ref()
            .unwrap()
            .map
            .notes
            .notes_for(0)
            .next()
            .unwrap();
    assert_eq!(got.first(), Some(&vec![0x90, note, 90]), "{got:?}");
    assert_eq!(
        got.iter().filter(|m| m[..2] == [0x80, note]).count(),
        1,
        "STOP ends the held note: {got:?}"
    );
}
