//! MIDI input reaching the panel, MIDI Config's rows and Pad MIDI Out.

use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};

use mpc_audio::{MidiOut, MidiSink};
use mpc_core::fx::FxCommand;
use mpc_core::midi_sync::{MidiSettings, PadMidiOut, SyncMode};
use mpc_core::project::BpmMode;

use super::Rig;
use crate::midi_link::{FromMidi, MidiLink, SETTINGS_KEY};
use crate::panel::engine::midi_config;

fn linked() -> (Rig, Sender<FromMidi>) {
    let mut r = Rig::bundled();
    let (link, tx) = MidiLink::idle(MidiSettings::default());
    r.m.ui.midi_in.map = link.map.clone();
    r.m.link = Some(link);
    (r, tx)
}

fn send(r: &mut Rig, tx: &Sender<FromMidi>, bytes: &[u8]) {
    tx.send(FromMidi::Bytes(bytes.to_vec())).unwrap();
    r.run(0.02);
}

#[test]
fn poly_aftertouch_presses_pad_fx_on_the_pad_its_note_holds() {
    let (mut r, tx) = linked();
    r.tap("padfx");
    r.m.sent_fx.clear();
    let note = r.m.ui.midi_in.map.notes.notes_for(2).next().unwrap();
    send(&mut r, &tx, &[0x90, note, 100]);
    send(&mut r, &tx, &[0xA0, note, 64]);
    send(&mut r, &tx, &[0xA0, note, 120]);
    send(&mut r, &tx, &[0x80, note, 0]);
    let sent = &r.m.sent_fx;
    assert!(
        sent.iter()
            .any(|c| matches!(c, FxCommand::PadFxDown { pad: 2, .. })),
        "{sent:?}"
    );
    assert!(
        sent.iter()
            .any(|c| matches!(c, FxCommand::PadFxPressure { pad: 2, pressure } if *pressure > 0.9)),
        "{sent:?}"
    );
    r.healthy();
}

#[test]
fn channel_aftertouch_without_a_held_note_does_nothing() {
    let (mut r, tx) = linked();
    r.tap("padfx");
    r.m.sent_fx.clear();
    send(&mut r, &tx, &[0xD0, 100]);
    assert!(r.m.sent_fx.is_empty(), "{:?}", r.m.sent_fx);
}

#[test]
fn cc_70_turns_k1_through_its_takeover() {
    let (mut r, tx) = linked();
    let before = r.knob(0);
    for v in (0..=127).step_by(8).chain([127]) {
        send(&mut r, &tx, &[0xB0, 70, v]);
    }
    let after = r.knob(0);
    assert!(after > before + 0.1, "K1 {before} -> {after}");
    assert!((after - 1.0).abs() < 0.05, "K1 ends at the top: {after}");
    r.healthy();
}

#[test]
fn cc_on_a_screen_without_k3_says_so() {
    let (mut r, tx) = linked();
    r.shift_pad(7);
    send(&mut r, &tx, &[0xB0, 72, 100]);
    assert!(r.status().contains("K3 does nothing"), "{}", r.status());
}

#[test]
fn the_masters_tempo_sets_global_tempo_mode_and_the_bpm() {
    let (mut r, tx) = linked();
    r.m.session.project.bpm_mode = BpmMode::Seq;
    tx.send(FromMidi::Tempo(128.0)).unwrap();
    r.run(0.05);
    assert_eq!(r.m.session.project.bpm_mode, BpmMode::Gbl);
    assert_eq!(r.m.session.project.bpm, 128.0);
    assert!((r.m.t().bpm - 128.0).abs() < 1e-6, "{}", r.m.t().bpm);
    assert!(r.status().contains("128.0 BPM"), "{}", r.status());
    r.healthy();
}

#[test]
fn midi_config_rows_change_and_are_kept_in_the_project() {
    let (mut r, _tx) = linked();
    r.shift_pad(7);
    let rows = midi_config::rows(&r.m);
    let at = |name: &str| rows.iter().position(|(l, _)| l == name).unwrap() as i32;
    r.turn("encoder", at("MIDI Sync Out"));
    r.tap("plus");
    assert!(
        r.status().contains("MIDI Sync Out: Midi Clock"),
        "{}",
        r.status()
    );
    r.tap("plus");
    assert!(r.status().contains("MIDI Sync Out: MTC"), "{}", r.status());
    r.tap("minus");
    r.turn("encoder", at("Pad MIDI Out") - at("MIDI Sync Out"));
    r.tap("plus");
    let s = midi_config::settings(&r.m);
    assert_eq!(s.sync_out, SyncMode::MidiClock);
    assert_eq!(s.pad_out, PadMidiOut::Always);
    assert!(r.m.session.dirty);
    let saved = r.m.session.project.app.as_ref().unwrap()[SETTINGS_KEY].clone();
    assert_eq!(saved["MIDI Sync Out"], "Midi Clock");
    assert_eq!(saved["Pad MIDI Out"], "Always");
    assert!(r.text().contains("Pad MIDI Out"), "{}", r.text());
    r.turn("encoder", 99);
    r.tap("plus");
    r.tap("b1");
    r.healthy();
}

struct Wire(Arc<Mutex<Vec<Vec<u8>>>>);

impl MidiSink for Wire {
    fn send(&mut self, message: &[u8]) -> Result<(), String> {
        self.0.lock().unwrap().push(message.to_vec());
        Ok(())
    }
}

#[test]
fn pad_midi_out_sends_live_hits_on_the_out_channel() {
    let (mut r, _tx) = linked();
    let wire = Arc::new(Mutex::new(Vec::new()));
    let out = MidiOut::spawn(Box::new(Wire(wire.clone())), None).unwrap();
    r.m.link.as_mut().unwrap().set_out(out);
    r.shift_pad(7);
    let rows = midi_config::rows(&r.m);
    let at = |name: &str| rows.iter().position(|(l, _)| l == name).unwrap() as i32;
    r.turn("encoder", at("MIDI Out Channel"));
    r.tap("plus");
    r.turn("encoder", at("Pad MIDI Out") - at("MIDI Out Channel"));
    r.tap("plus");
    r.tap("b1");
    let note = r.m.ui.midi_in.map.notes.notes_for(0).next().unwrap();
    r.hit(0, 99);
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
    while wire.lock().unwrap().len() < 2 && std::time::Instant::now() < deadline {
        std::thread::yield_now();
    }
    let got = wire.lock().unwrap().clone();
    assert_eq!(got, vec![vec![0x91, note, 99], vec![0x81, note, 0]]);
}
