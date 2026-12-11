//! SAMPLE SELECT as a tree of `samples/`, and its file menu: new folder, rename, move,
//! delete to the trash and restore, checked against the project as saved on disk.

use std::path::Path;

use super::screen::ScreenId;
use super::tests::{Rig, scratch};
use crate::session::Session;

fn wav(path: &Path, frames: usize, value: f32) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let l = vec![value; frames];
    let bytes = mpc_core::sample_file::encode_wav24(44_100, &l, &l);
    std::fs::write(path, bytes).unwrap();
}

fn rows(r: &Rig) -> Vec<String> {
    super::browser::browser_rows(&r.m)
        .0
        .into_iter()
        .map(|(_, s)| s)
        .collect()
}

fn highlight(r: &mut Rig, row: &str) {
    let at = rows(r).iter().position(|s| s == row);
    let at = at.unwrap_or_else(|| panic!("{row} not in {:?}", rows(r)));
    r.m.ui.menus.at = at;
}

fn file_menu(r: &mut Rig, action: usize) {
    r.shift_tap("b3");
    assert!(r.m.ui.browser.menu.is_some(), "{}", r.status());
    r.turn("encoder", -10);
    r.turn("encoder", action as i32);
    r.tap("encoder");
}

fn type_name(r: &mut Rig, text: &str) {
    assert_eq!(r.m.screen, ScreenId::Name);
    r.m.ui.name.chars = text.chars().collect();
    r.m.ui.name.pos = text.len();
    r.tap("b3");
}

/// A project with `samples/drums/kick.wav` and `samples/loose.wav`, SAMPLE SELECT open.
fn rig(name: &str, read_only: bool) -> (Rig, std::path::PathBuf) {
    let dir = scratch(name);
    let mut r = Rig::project(&dir, false);
    r.m.session.save().unwrap();
    wav(&dir.join("samples/drums/kick.wav"), 4_410, 0.25);
    wav(&dir.join("samples/loose.wav"), 2_205, -0.5);
    r.m.session.read_only = read_only;
    r.tap("sampleselect");
    assert_eq!(r.m.screen, ScreenId::Browser);
    (r, dir)
}

/// The pad's sample as the project on disk loads it.
fn on_disk(dir: &Path, pad: usize) -> Option<Vec<f32>> {
    let (_, kit) = Session::open(dir).unwrap();
    kit.pads[pad].sample.map(|i| kit.samples[i].l.clone())
}

#[test]
fn folders_come_first_open_with_a_push_and_b1_goes_up_then_closes() {
    let (mut r, _dir) = rig("tree", false);
    assert_eq!(rows(&r)[0], "drums/");
    assert!(rows(&r).contains(&"loose.wav".to_string()));
    highlight(&mut r, "drums/");
    r.tap("encoder");
    assert_eq!(r.m.ui.browser.folder, "samples/drums");
    assert_eq!(rows(&r), vec!["kick.wav"]);
    assert!(r.text().contains("UP"), "{}", r.text());
    r.m.sel = 3;
    r.tap("encoder");
    assert!(r.status().contains("loaded on pad"), "{}", r.status());
    let lib = &r.m.session.project.library;
    assert!(lib.iter().any(|e| e.path() == "./samples/drums/kick.wav"));
    let id = r.m.session.project.pads[3].sample.clone().unwrap();
    assert_eq!(
        rows(&r),
        vec![id],
        "now the kit's sample, by its library id"
    );
    r.tap("b1");
    assert_eq!(r.m.ui.browser.folder, "samples");
    assert_eq!(rows(&r)[r.m.ui.menus.at], "drums/", "back on the folder");
    r.tap("b1");
    assert_ne!(r.m.screen, ScreenId::Browser);
}

#[test]
fn move_and_rename_keep_the_pad_on_the_same_audio_after_reopening() {
    let (mut r, dir) = rig("move", false);
    highlight(&mut r, "loose.wav");
    r.m.sel = 5;
    r.tap("encoder");
    r.m.session.save().unwrap();
    let audio = on_disk(&dir, 5).expect("the pad plays loose.wav");
    highlight(&mut r, "loose");
    file_menu(&mut r, 2);
    let targets = rows(&r);
    let at = targets.iter().position(|t| t == "samples/drums").unwrap();
    r.turn("encoder", at as i32);
    r.tap("encoder");
    assert!(
        r.status().contains("moved to samples/drums/loose.wav"),
        "{}",
        r.status()
    );
    assert!(dir.join("samples/drums/loose.wav").is_file());
    assert_eq!(on_disk(&dir, 5).as_ref(), Some(&audio), "saved at once");

    highlight(&mut r, "drums/");
    file_menu(&mut r, 1);
    type_name(&mut r, "perc");
    assert_eq!(r.m.screen, ScreenId::Browser);
    assert!(
        dir.join("samples/perc/loose.wav").is_file(),
        "{}",
        r.status()
    );
    assert_eq!(on_disk(&dir, 5).as_ref(), Some(&audio));
    r.healthy();
}

#[test]
fn delete_moves_to_the_trash_clears_the_pads_and_restore_and_undo_bring_it_back() {
    let (mut r, dir) = rig("trash", false);
    highlight(&mut r, "loose.wav");
    r.m.sel = 2;
    r.tap("encoder");
    r.m.sel = 7;
    r.tap("encoder");
    highlight(&mut r, "loose");
    file_menu(&mut r, 3);
    assert!(r.text().contains("2 pad(s) use it"), "{}", r.text());
    r.tap("encoder");
    assert!(
        dir.join("samples/loose.wav").is_file(),
        "a push does not confirm"
    );
    r.tap("b3");
    assert!(!dir.join("samples/loose.wav").exists());
    assert!(dir.join("samples/.trash/loose.wav").is_file());
    assert!(r.m.kit.pads[2].sample.is_none() && r.m.kit.pads[7].sample.is_none());
    assert_eq!(on_disk(&dir, 2), None);
    assert!(
        !rows(&r).iter().any(|s| s.starts_with('.')),
        "{:?}",
        rows(&r)
    );

    r.shift_tap("minus");
    assert!(
        r.m.kit.pads[2].sample.is_some(),
        "undo puts the sample back on the pads"
    );
    r.m.session.save().unwrap();
    assert!(
        on_disk(&dir, 2).is_some(),
        "and it still loads, from the trash"
    );

    file_menu(&mut r, 4);
    assert!(
        r.status().contains("restored samples/loose.wav"),
        "{}",
        r.status()
    );
    assert!(dir.join("samples/loose.wav").is_file());
    assert!(on_disk(&dir, 7).is_some());
}

#[test]
fn an_empty_folder_is_deleted_a_full_one_is_refused_and_new_folders_are_made_where_open() {
    let (mut r, dir) = rig("folders", false);
    file_menu(&mut r, 0);
    type_name(&mut r, "keys");
    assert!(dir.join("samples/keys").is_dir(), "{}", r.status());
    highlight(&mut r, "keys/");
    file_menu(&mut r, 3);
    r.tap("b3");
    assert!(!dir.join("samples/keys").exists(), "{}", r.status());
    highlight(&mut r, "drums/");
    file_menu(&mut r, 3);
    r.tap("b3");
    assert!(r.status().contains("not empty"), "{}", r.status());
    assert!(dir.join("samples/drums/kick.wav").is_file());
}

#[test]
fn file_changes_are_refused_read_only_and_without_a_project() {
    let (mut r, dir) = rig("ro", true);
    highlight(&mut r, "loose.wav");
    file_menu(&mut r, 3);
    assert!(r.status().contains("read-only"), "{}", r.status());
    assert!(dir.join("samples/loose.wav").is_file());
    file_menu(&mut r, 0);
    assert_eq!(r.m.screen, ScreenId::Browser);

    let mut r = Rig::bundled();
    r.tap("sampleselect");
    file_menu(&mut r, 0);
    assert!(
        r.status().contains("needs a project folder"),
        "{}",
        r.status()
    );
    assert_eq!(r.m.screen, ScreenId::Browser);
}

/// `just roundtrip` reads this project with term-mpc: a sample moved into a subfolder on a pad.
#[test]
fn a_sample_moved_into_a_subfolder_is_saved_as_a_local_path() {
    let out = std::env::var_os("MPC_RS_PANEL_FOLDER_DIR").map(std::path::PathBuf::from);
    let (mut r, dir) = rig("subfolder", false);
    highlight(&mut r, "loose.wav");
    r.m.sel = 0;
    r.tap("encoder");
    highlight(&mut r, "loose");
    file_menu(&mut r, 2);
    let at = rows(&r).iter().position(|t| t == "samples/drums").unwrap();
    r.turn("encoder", at as i32);
    r.tap("encoder");
    let id = r.m.session.project.pads[0].sample.clone().unwrap();
    let entry =
        r.m.session
            .project
            .library
            .iter()
            .find(|e| e.id() == id)
            .unwrap();
    assert_eq!(entry.path(), "./samples/drums/loose.wav");
    if let Some(out) = out {
        std::fs::create_dir_all(out.join("samples/drums")).unwrap();
        for f in ["project.json", "samples/drums/loose.wav"] {
            std::fs::copy(dir.join(f), out.join(f)).unwrap();
        }
    }
}
