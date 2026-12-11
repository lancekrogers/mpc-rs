//! Browser -/+, name entry, the pad and sequence banks, and the MIDI Config rows that reach
//! the input thread.

use std::sync::{Arc, Mutex};

use mpc_audio::{MidiOut, MidiSink};

use super::{Rig, peak, scratch};
use crate::midi_link::MidiLink;
use crate::panel::engine::midi_config;
use crate::panel::engine::screen::ScreenId;
use crate::panel::gfx;
use mpc_core::midi_sync::MidiSettings;

fn list(r: &Rig) -> gfx::ListScreen {
    match r.view().gfx {
        Some(gfx::Screen::List(l)) => l,
        other => panic!("expected a list, got {other:?}"),
    }
}

fn name_entry(r: &Rig) -> gfx::NameScreen {
    match r.view().gfx {
        Some(gfx::Screen::NameEntry(n)) => n,
        other => panic!("expected name entry, got {other:?}"),
    }
}

fn typed(r: &Rig) -> String {
    r.m.ui.name.chars.iter().collect()
}

#[test]
fn minus_and_plus_browse_the_sample_list() {
    let mut r = Rig::bundled();
    r.tap("sampleselect");
    assert_eq!(r.m.screen, ScreenId::Browser);
    let rows = list(&r).rows.len();
    assert!(rows > 3, "{rows}");
    let start = r.m.ui.menus.at;
    assert_eq!(list(&r).selected, Some(start));
    r.tap("minus");
    assert_eq!(r.m.ui.menus.at, start + 1);
    assert_eq!(list(&r).selected, Some(start + 1), "the highlight moves");
    r.tap("minus");
    assert_eq!(list(&r).selected, Some(start + 2));
    r.tap("plus");
    assert_eq!(list(&r).selected, Some(start + 1));
    for _ in 0..rows + 3 {
        r.tap("plus");
    }
    assert_eq!(list(&r).selected, Some(0), "+ stops at the top");
    for _ in 0..rows + 3 {
        r.tap("minus");
    }
    assert_eq!(list(&r).selected, Some(rows - 1), "and at the bottom");
    let target = 2;
    for _ in 0..rows {
        r.tap("plus");
    }
    for _ in 0..target {
        r.tap("minus");
    }
    let label = list(&r).rows[target].label.clone();
    r.tap("encoder");
    assert!(r.status().contains(&label), "{}", r.status());
    assert_eq!(
        r.m.sample_name(r.m.sel).map(str::to_string),
        Some(label),
        "the pushed entry is on the pad"
    );
    r.healthy();
}

#[test]
fn name_entry_edits_with_encoder_shift_minus_plus_and_the_b_buttons() {
    let parent = scratch("name-entry");
    let dir = parent.join("proj");
    let mut r = Rig::project(&dir, false);
    r.shift_pad(15);
    assert_eq!(r.m.screen, ScreenId::Project);
    r.turn("encoder", 1);
    r.tap("encoder");
    assert_eq!(r.m.screen, ScreenId::Name);
    let first = typed(&r);
    assert!(!first.is_empty(), "starts from the project's name");
    assert_eq!(r.m.ui.name.pos, first.chars().count());
    assert_eq!(name_entry(&r).name, first);
    assert_eq!(r.tab(0), "CANCEL");
    assert_eq!(r.tab(2), "DO IT");
    assert_eq!(r.tab(1), "ERASE");
    r.press("shift");
    assert_eq!(r.tab(1), "CLEAR");
    r.now += 1.0;
    r.release("shift");

    r.shift_tap("b2");
    assert_eq!(typed(&r), "", "SHIFT+B2 erases every character");
    r.turn("encoder", 2);
    assert_eq!(typed(&r), "b", "the encoder picks a character");
    r.tap("encoder");
    assert_eq!(r.m.ui.name.pos, 1, "a push moves on");
    r.turn("encoder", 3);
    r.tap("encoder");
    r.act(crate::panel::model::PanelAction::Turn {
        control: "encoder",
        steps: 4,
        shift: true,
    });
    assert_eq!(typed(&r), "bcD", "SHIFT gives capitals");
    assert_eq!(name_entry(&r).name, "bcD");
    assert_eq!(name_entry(&r).cursor, 2);

    r.tap("minus");
    assert_eq!(r.m.ui.name.pos, 1);
    r.tap("minus");
    r.tap("minus");
    assert_eq!(r.m.ui.name.pos, 0, "-/+ stop at the start");
    r.tap("plus");
    r.tap("plus");
    r.tap("plus");
    r.tap("plus");
    assert_eq!(r.m.ui.name.pos, 3, "and at the end");
    r.tap("minus");
    r.tap("minus");
    assert_eq!(r.m.ui.name.pos, 1);
    r.tap("b2");
    assert_eq!(typed(&r), "bD", "B2 erases the character under the cursor");
    r.turn("encoder", -1);
    assert_eq!(typed(&r), "bc", "-/+ moved the cursor onto the capital D");

    r.tap("b1");
    assert_eq!(r.m.screen, ScreenId::Sample, "B1 cancels");
    assert!(r.status().contains("cancelled"), "{}", r.status());
    assert!(!parent.join("bc").exists(), "nothing saved");

    r.shift_pad(15);
    r.turn("encoder", 1);
    r.tap("encoder");
    r.shift_tap("b2");
    r.tap("b3");
    assert_eq!(r.m.screen, ScreenId::Name, "an empty name is not accepted");
    assert!(r.status().contains("enter a name"), "{}", r.status());
    r.shift_tap("b2");
    r.turn("encoder", 14);
    r.tap("encoder");
    r.turn("encoder", 15);
    assert_eq!(typed(&r), "no");
    r.tap("b3");
    assert_eq!(r.m.screen, ScreenId::Sample, "B3 Do It closes the entry");
    assert!(r.status().contains("saved as no"), "{}", r.status());
    assert!(parent.join("no/project.json").is_file(), "{}", r.status());
    std::fs::remove_dir_all(&parent).unwrap();
}

#[test]
fn all_128_sequences_are_reached_by_the_pad_banks() {
    let mut r = Rig::bundled();
    assert_eq!(r.m.session.project.sequences.len(), 128);
    r.tap("seq");
    r.tap("padbank");
    assert_eq!(r.view().bank, 1);
    assert_eq!(r.view().pads[0].name, "SEQ 17");
    r.hit(0, 100);
    r.run(0.02);
    assert_eq!(r.m.t().sequence, 16, "bank B pad 1 is sequence 17");
    assert!(r.status().contains("SEQ 17"), "{}", r.status());
    r.tap("seqrecord");
    r.tap("play");
    r.run(0.2);
    r.tap("sample");
    r.hit(3, 110);
    r.run(0.3);
    r.tap("stop");
    r.run(0.05);
    assert_eq!(r.m.session.project.sequences[16].events.len(), 1);
    assert!(r.m.session.project.sequences[0].events.is_empty());
    r.tap("seq");
    assert!(r.view().pads[0].lit, "SEQ 17 holds the take");
    assert!(r.view().pads[0].selected);
    r.press("padbank");
    r.hit(7, 100);
    r.release("padbank");
    assert_eq!(r.view().bank, 7);
    assert_eq!(r.view().pads[15].name, "SEQ 128");
    r.hit(15, 100);
    r.run(0.02);
    assert_eq!(r.m.t().sequence, 127, "bank H pad 16 is the last sequence");
    assert!(r.status().contains("SEQ 128"), "{}", r.status());
    assert!(!r.view().pads[15].lit);
    r.shift_tap("padbank");
    assert_eq!(r.view().bank, 6);
    r.tap("padbank");
    r.tap("padbank");
    assert_eq!(r.view().bank, 0, "the banks wrap");
    r.hit(0, 100);
    r.run(0.02);
    assert_eq!(r.m.t().sequence, 0);
    r.healthy();
}

struct Wire(Arc<Mutex<Vec<Vec<u8>>>>);

impl MidiSink for Wire {
    fn send(&mut self, message: &[u8]) -> Result<(), String> {
        self.0.lock().unwrap().push(message.to_vec());
        Ok(())
    }
}

fn listening() -> (Rig, Arc<Mutex<Vec<Vec<u8>>>>) {
    let mut r = Rig::bundled();
    let (mut link, tx) = MidiLink::idle(MidiSettings::default());
    let wire = Arc::new(Mutex::new(Vec::new()));
    link.set_out(MidiOut::spawn(Box::new(Wire(wire.clone())), None).unwrap());
    let sender = r.m.audio.controller_mut().unwrap().take_sender().unwrap();
    link.listen(sender, tx);
    r.m.ui.midi_in.map = link.map.clone();
    r.m.link = Some(link);
    (r, wire)
}

fn set_row(r: &mut Rig, name: &str, presses: usize) {
    let rows = midi_config::rows(&r.m);
    let at = rows.iter().position(|(l, _)| l == name).unwrap() as i32;
    r.turn("encoder", at - midi_config::selected(&r.m) as i32);
    for _ in 0..presses {
        r.tap("plus");
    }
}

fn quiet(wire: &Arc<Mutex<Vec<Vec<u8>>>>) -> bool {
    std::thread::sleep(std::time::Duration::from_millis(100));
    wire.lock().unwrap().is_empty()
}

fn settle(wire: &Arc<Mutex<Vec<Vec<u8>>>>, count: usize) -> Vec<Vec<u8>> {
    let until = std::time::Instant::now() + std::time::Duration::from_secs(2);
    while wire.lock().unwrap().len() < count && std::time::Instant::now() < until {
        std::thread::yield_now();
    }
    std::thread::sleep(std::time::Duration::from_millis(20));
    wire.lock().unwrap().clone()
}

#[test]
fn the_midi_thru_row_forwards_what_arrives_to_the_midi_output() {
    let (mut r, wire) = listening();
    r.shift_pad(7);
    assert_eq!(r.m.screen, ScreenId::MidiConfig);
    let rows = midi_config::rows(&r.m);
    assert_eq!(
        rows.iter().find(|(l, _)| l == "MIDI Thru").unwrap().1,
        "Off"
    );
    r.m.link.as_ref().unwrap().receive(&[0xB0, 7, 100]);
    assert!(quiet(&wire), "off: nothing is forwarded");

    set_row(&mut r, "MIDI Thru", 1);
    assert!(r.status().contains("MIDI Thru: On"), "{}", r.status());
    let rows = midi_config::rows(&r.m);
    assert_eq!(rows.iter().find(|(l, _)| l == "MIDI Thru").unwrap().1, "On");
    assert!(midi_config::settings(&r.m).thru);
    assert_eq!(
        r.m.session.project.app.as_ref().unwrap()["midi"]["MIDI Thru"],
        "On",
        "kept in the project"
    );
    r.m.link.as_ref().unwrap().receive(&[0xB0, 7, 100]);
    r.m.link.as_ref().unwrap().receive(&[0x90, 40, 90]);
    let got = settle(&wire, 2);
    assert_eq!(got, vec![vec![0xB0, 7, 100], vec![0x90, 40, 90]]);

    r.tap("minus");
    assert!(!midi_config::settings(&r.m).thru);
    wire.lock().unwrap().clear();
    r.m.link.as_ref().unwrap().receive(&[0xB0, 7, 5]);
    assert!(quiet(&wire), "off again");
    r.healthy();
}

#[test]
fn receive_program_change_sequence_selects_the_sequence_the_message_names() {
    let (mut r, _wire) = listening();
    r.shift_pad(7);
    r.m.link.as_ref().unwrap().receive(&[0xC0, 3]);
    r.run(0.05);
    assert_eq!(r.m.t().sequence, 0, "Off: a Program Change does nothing");

    set_row(&mut r, "Receive Program Change", 1);
    assert!(
        r.status().contains("Receive Program Change: Sequence"),
        "{}",
        r.status()
    );
    assert_eq!(
        r.m.session.project.app.as_ref().unwrap()["midi"]["Receive Program Change"],
        "Sequence"
    );
    r.m.link.as_ref().unwrap().receive(&[0xC0, 3]);
    r.run(0.05);
    assert_eq!(r.m.t().sequence, 3, "program 3 is sequence 4");
    r.m.link.as_ref().unwrap().receive(&[0xC5, 9]);
    r.run(0.05);
    assert_eq!(
        r.m.t().sequence,
        9,
        "on any channel while In Channel is All"
    );
    r.tap("b1");
    r.tap("seq");
    assert!(
        r.status().contains("SEQ 10") || r.text().contains("Sequence 10"),
        "{}",
        r.text()
    );
    assert!(r.view().pads[9].selected, "the pad shows the selection");
    r.m.link.as_ref().unwrap().receive(&[0xC0, 127]);
    r.run(0.05);
    assert_eq!(r.m.t().sequence, 127);
    r.shift_pad(7);
    r.tap("minus");
    r.m.link.as_ref().unwrap().receive(&[0xC0, 1]);
    r.run(0.05);
    assert_eq!(r.m.t().sequence, 127, "Off again");
    assert!(peak(&r.run(0.05)) < 1e-6);
    r.healthy();
}
