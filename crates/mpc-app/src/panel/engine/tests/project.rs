use super::{Rig, scratch};
use crate::panel::engine::screen::ScreenId;
use crate::session::Session;

#[test]
fn changes_save_by_themselves_and_quitting_saves() {
    let dir = scratch("autosave");
    let mut r = Rig::project(&dir, false);
    r.tap("seq");
    r.turn("k1", 1);
    assert!(
        r.view().project.ends_with('*'),
        "changed: {}",
        r.view().project
    );
    r.run(0.5);
    assert!(!dir.join("project.json").exists(), "not yet");
    r.run(2.0);
    assert!(dir.join("project.json").exists(), "auto-saved");
    assert!(!r.view().project.ends_with('*'));
    let (s, _) = Session::open(&dir).unwrap();
    assert_eq!(s.project.sequences[0].bars, 2);
    r.turn("k3", 3);
    r.m.closing();
    let (s, _) = Session::open(&dir).unwrap();
    assert_eq!(s.project.rt_swing, 53.0, "quit saves without asking");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn project_menu_saves_as_starts_new_and_loads_another() {
    let root = scratch("menu");
    let first = root.join("first");
    let mut r = Rig::project(&first, false);
    r.hit(0, 100);
    r.m.session.save().unwrap();
    r.shift_pad(15);
    assert_eq!(r.m.screen, ScreenId::Project);
    assert!(r.text().contains("SAVE AS"), "{}", r.text());
    r.turn("encoder", 1);
    r.tap("encoder");
    assert_eq!(r.m.screen, ScreenId::Name);
    r.press("shift");
    r.tap("b2");
    r.release("shift");
    r.turn("encoder", 2);
    r.tap("b3");
    assert!(root.join("b/project.json").is_file(), "{}", r.status());
    assert!(
        root.join("b/samples/kick.wav").is_file(),
        "samples come along"
    );
    assert_eq!(r.m.session.dir.as_deref(), Some(root.join("b").as_path()));

    r.shift_pad(15);
    r.turn("encoder", 2);
    r.tap("encoder");
    assert!(r.status().contains("B3 Do It"), "{}", r.status());
    r.tap("encoder");
    assert!(r.m.ui.project.confirm_new, "a push does not confirm");
    r.tap("b3");
    assert_eq!(
        r.m.session.dir.as_deref(),
        Some(root.join("untitled-1").as_path())
    );
    assert!(r.m.kit.pads[0].sample.is_none(), "a new project is empty");
    r.run(0.2);
    r.hit(0, 100);
    assert!(r.status().contains("empty"), "{}", r.status());

    r.shift_pad(15);
    let at =
        r.m.ui
            .project
            .others
            .iter()
            .position(|p| p.ends_with("first"))
            .unwrap();
    r.turn("encoder", 3 + at as i32);
    r.tap("b3");
    assert_eq!(r.m.session.dir.as_deref(), Some(first.as_path()));
    assert_eq!(r.view().pads[0].name, "kick");
    r.run(0.3);
    assert!(r.m.backlog.is_empty());
    r.hit(0, 120);
    assert!(super::peak(&r.run(0.05)) > 0.05, "the loaded kit plays");
    r.healthy();
    std::fs::remove_dir_all(&root).unwrap();
}
