//! Where the panel may write: nothing without a project folder, nothing with `--read-only`,
//! and what the panel learns (touch calibration) is kept in the project's app settings.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde_json::json;

use super::{Rig, scratch};
use crate::panel::PanelModel;
use crate::panel::engine::{sample, song};
use crate::session::Session;

/// Every file under `dir` with its bytes.
fn snapshot(dir: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut out = BTreeMap::new();
    let mut todo = vec![dir.to_path_buf()];
    while let Some(d) = todo.pop() {
        for e in std::fs::read_dir(&d).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                todo.push(p);
            } else {
                out.insert(p.clone(), std::fs::read(&p).unwrap());
            }
        }
    }
    out
}

/// Edits through the panel, then every way the panel writes: autosave, SAVE, a sample saved,
/// a song export, quitting.
fn try_every_write(r: &mut Rig) {
    r.hit(0, 100);
    r.tap("seq");
    r.turn("k1", 1);
    r.m.set_setting("touch", Some(json!({"calibrations": []})));
    r.run(3.0);
    r.m.save_now();
    sample::save_sample(&mut r.m);
    sample::save_sample_as(&mut r.m, "kept");
    song::export_audio(&mut r.m, "song");
    r.m.closing();
}

#[test]
fn without_a_project_folder_nothing_is_written() {
    let mut r = Rig::bundled();
    assert!(r.m.session.dir.is_none() && r.m.session.writable_dir().is_none());
    try_every_write(&mut r);
    assert!(r.m.session.dir.is_none());
    assert!(
        r.status().contains("needs a project folder"),
        "{}",
        r.status()
    );
    assert_eq!(
        r.view().badges,
        vec!["not saved: no project folder".to_string()]
    );
}

#[test]
fn read_only_leaves_the_project_folder_byte_for_byte() {
    let dir = scratch("read-only");
    let (mut s, _) = Session::open(&dir).unwrap();
    s.save().unwrap();
    let before = snapshot(&dir);
    assert!(before.len() > 1, "a project with its samples");

    let (mut s, kit) = Session::open(&dir).unwrap();
    s.read_only = true;
    let mut r = Rig::with(s, kit, false);
    assert_eq!(r.view().badges, vec!["read-only".to_string()]);
    try_every_write(&mut r);
    assert!(r.status().contains("read-only"), "says why: {}", r.status());
    assert!(r.m.session.save().is_err());
    assert!(r.m.session.save_as(&dir.with_extension("copy")).is_err());
    assert!(!dir.with_extension("copy").exists());
    assert_eq!(snapshot(&dir), before);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn read_only_survives_loading_another_project() {
    let root = scratch("read-only-load");
    let (mut a, _) = Session::open(&root.join("a")).unwrap();
    a.save().unwrap();
    let (mut b, kit) = Session::open(&root.join("b")).unwrap();
    b.save().unwrap();
    b.read_only = true;
    let before = snapshot(&root);
    let mut r = Rig::with(b, kit, false);
    let (other, kit) = Session::open(&root.join("a")).unwrap();
    r.m.replace_session(other, kit);
    assert!(r.m.session.read_only);
    try_every_write(&mut r);
    assert_eq!(snapshot(&root), before);
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn touch_calibration_is_kept_in_the_app_settings_beside_midi() {
    let dir = scratch("touch-setting");
    let mut r = Rig::project(&dir, false);
    r.m.session.save().unwrap();
    let value = json!({"calibrations": [{"device": "test touchscreen", "width": 1280}]});
    r.m.set_setting("touch", Some(value.clone()));
    assert!(r.m.session.dirty);
    assert_eq!(r.m.setting("touch"), Some(value.clone()));
    r.m.closing();
    let (s, _) = Session::open(&dir).unwrap();
    assert_eq!(s.project.app.as_ref().unwrap()["touch"], value);
    r.m.session.dirty = false;
    r.m.set_setting("touch", Some(value));
    assert!(!r.m.session.dirty, "an unchanged value is not a change");
    r.m.set_setting("touch", None);
    assert!(r.m.session.dirty);
    std::fs::remove_dir_all(&dir).unwrap();
}
