//! SAMPLE SELECT previews the highlighted sample through the engine's own voice: it starts on
//! a highlight, stops when the highlight moves or the page closes, follows MAIN VOLUME, and is
//! never in a recorded sequence or an export.

use mpc_core::project::NoteEvent;

use super::{Rig, peak, scratch};
use crate::panel::engine::preview;
use crate::panel::model::{PanelAction, RowAction};

fn previewing(r: &Rig) -> bool {
    r.m.controller().unwrap().status().previewing()
}

/// Runs until the preview plays (true) or `seconds` pass.
fn until_heard(r: &mut Rig, seconds: f64) -> bool {
    let mut t = 0.0;
    while t < seconds {
        if previewing(r) {
            return true;
        }
        std::thread::sleep(std::time::Duration::from_millis(2));
        r.run(0.01);
        t += 0.01;
    }
    previewing(r)
}

fn no_pad_sounds(r: &Rig) -> bool {
    let s = r.m.controller().unwrap().status();
    (0..mpc_core::PAD_COUNT).all(|p| !s.sounding(p))
}

#[test]
fn a_highlighted_sample_is_heard_and_stops_when_the_highlight_moves_or_the_page_closes() {
    let mut r = Rig::bundled();
    r.tap("sampleselect");
    assert!(until_heard(&mut r, 2.0), "the highlighted sample previews");
    let heard = r.run(0.1);
    assert!(peak(&heard) > 0.01, "and is audible");
    assert!(no_pad_sounds(&r), "through no pad's voice");

    r.turn("encoder", 1);
    r.run(0.01);
    assert!(
        !previewing(&r),
        "moving the highlight stops the old one at once"
    );
    assert!(until_heard(&mut r, 2.0), "and previews the new one");

    r.act(PanelAction::Row(RowAction::Select(r.m.ui.menus.at)));
    r.run(0.01);
    assert!(
        until_heard(&mut r, 2.0),
        "a tap on the same row plays it again"
    );

    r.tap("sample");
    r.run(0.05);
    assert!(!previewing(&r), "leaving the page stops it");
    let after = r.run(0.2);
    assert!(
        peak(&after) < 1e-6,
        "silence after the fade: {}",
        peak(&after)
    );
    r.healthy();
}

#[test]
fn a_decode_that_finishes_after_the_highlight_moved_on_is_dropped() {
    let mut r = Rig::bundled();
    r.tap("sampleselect");
    r.turn("encoder", 1);
    r.turn("encoder", 1);
    r.tap("sample");
    assert!(!preview::pending(&r.m));
    for _ in 0..30 {
        std::thread::sleep(std::time::Duration::from_millis(5));
        r.run(0.01);
        assert!(!previewing(&r), "a stale clip never plays");
    }
}

#[test]
fn b3_and_settings_turn_preview_off_and_main_volume_scales_it() {
    let mut r = Rig::bundled();
    r.tap("sampleselect");
    assert_eq!(r.tab(2), "PREVIEW");
    r.tap("b3");
    assert!(!preview::on(&r.m));
    r.run(0.05);
    r.turn("encoder", 1);
    assert!(!until_heard(&mut r, 0.3), "off: nothing previews");
    r.tap("b3");
    assert!(until_heard(&mut r, 2.0), "on again: the highlight previews");
    let full = peak(&r.run(0.05));
    r.act(PanelAction::Set {
        control: "mainvolume",
        value: 0.0,
    });
    r.run(0.02);
    let quiet = peak(&r.run(0.05));
    assert!(full > 0.01 && quiet < full * 0.01, "{full} then {quiet}");

    r.tap("sample");
    r.tap("inputpick");
    let rows = crate::panel::engine::settings::rows(&r.m);
    let k = rows
        .iter()
        .position(|(l, _)| l == "Sample Preview")
        .unwrap();
    r.act(PanelAction::Row(RowAction::Select(k)));
    r.act(PanelAction::Row(RowAction::Change(-1)));
    assert!(!preview::on(&r.m));
}

#[test]
fn a_preview_while_recording_is_not_in_the_sequence_or_the_export() {
    let dir = scratch("preview-export");
    let mut r = Rig::project(&dir, false);
    r.m.session.project.song = vec![0];
    r.m.session.project.sequences[0]
        .events
        .push(NoteEvent::new(0, 0, 100, 96));
    r.m.sequence_changed(0);
    r.run(0.05);
    crate::panel::engine::song::export_audio(&mut r.m, "plain");
    r.finish_export();
    let plain = std::fs::read(r.m.ui.song.exported.clone().unwrap()).unwrap();

    r.tap("seq");
    r.tap("seqrecord");
    r.tap("play");
    r.run(0.1);
    assert!(r.m.t().recording);
    r.tap("sampleselect");
    assert!(until_heard(&mut r, 2.0));
    crate::panel::engine::song::export_audio(&mut r.m, "with-preview");
    r.finish_export();
    let with = std::fs::read(r.m.ui.song.exported.clone().unwrap()).unwrap();
    r.run(1.0);
    r.tap("stop");
    r.run(0.1);
    assert_eq!(
        r.m.session.project.sequences[0].events.len(),
        1,
        "nothing was recorded but the one note"
    );
    assert_eq!(plain, with, "the export is the same with a preview playing");
    r.healthy();
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn preview_and_big_lists_are_kept_in_the_settings_file() {
    use crate::machine::{BIG_LISTS, Machine, PREVIEW};
    let root = scratch("preview-settings");
    let file = root.join("settings.json");
    let mut r = Rig::bundled();
    r.m = r.m.with_machine(Machine::load(&file, true));
    assert_eq!(r.m.ui.big.setting, None);
    r.tap("inputpick");
    for (label, dir) in [("Big Lists", 1), ("Sample Preview", -1)] {
        let rows = crate::panel::engine::settings::rows(&r.m);
        let k = rows.iter().position(|(l, _)| l == label).unwrap();
        r.act(PanelAction::Row(RowAction::Select(k)));
        r.act(PanelAction::Row(RowAction::Change(dir)));
    }
    r.m.closing();
    let saved: serde_json::Value = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
    assert_eq!(saved[BIG_LISTS], true);
    assert_eq!(saved[PREVIEW], false);

    let mut again = Rig::bundled();
    again.m = again.m.with_machine(Machine::load(&file, true));
    assert_eq!(again.m.ui.big.setting, Some(true));
    assert!(!preview::on(&again.m));
    let _ = std::fs::remove_dir_all(&root);
}
