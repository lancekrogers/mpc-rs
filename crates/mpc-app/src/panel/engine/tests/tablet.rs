//! What a tablet needs of the app: files through its picker and share sheet, everything kept
//! when the screen is taken away, and a sequence that plays on without the screen.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use egui::{Pos2, Rect, pos2, vec2};

use super::{RATE, Rig, peak, scratch};
use crate::host::Host;
use crate::panel::demo::DemoModel;
use crate::panel::engine::{learn, menu};
use crate::panel::layout::{Kind, Layout, MIN_HIT};
use crate::panel::{Panel, PanelApp};
use crate::session::Session;

#[derive(Default)]
struct Desk {
    asked: usize,
    waiting: Vec<PathBuf>,
    shared: Vec<PathBuf>,
}

struct FakeHost(Rc<RefCell<Desk>>);

impl Host for FakeHost {
    fn pick_audio(&self) -> Result<(), String> {
        self.0.borrow_mut().asked += 1;
        Ok(())
    }
    fn picked(&self) -> Vec<PathBuf> {
        std::mem::take(&mut self.0.borrow_mut().waiting)
    }
    fn share(&self, file: &Path) -> Result<(), String> {
        self.0.borrow_mut().shared.push(file.to_path_buf());
        Ok(())
    }
}

fn tablet(dir: &Path) -> (Rig, Rc<RefCell<Desk>>) {
    let desk = Rc::new(RefCell::new(Desk::default()));
    let mut r = Rig::project(dir, false);
    r.m.host = Some(Box::new(FakeHost(desk.clone())));
    r.m.session.save().unwrap();
    (r, desk)
}

fn choose(r: &mut Rig, name: &str) {
    let at = menu::entries(&r.m).position(|e| e.name == name).unwrap();
    menu::run(&mut r.m, at);
}

#[test]
fn chosen_files_land_in_samples_and_load_onto_the_pad() {
    let dir = scratch("tablet-import");
    let inbox = scratch("tablet-inbox");
    std::fs::create_dir_all(&inbox).unwrap();
    let (mut r, desk) = tablet(&dir);
    choose(&mut r, "Import audio from Files");
    assert_eq!(desk.borrow().asked, 1);
    let kick = include_bytes!("../../../../../../kits/basic/samples/kick.wav");
    for _ in 0..2 {
        let from = inbox.join("boom.wav");
        std::fs::write(&from, kick).unwrap();
        desk.borrow_mut().waiting.push(from.clone());
        r.run(0.05);
        assert!(
            !from.exists(),
            "the copy the system made is not left behind"
        );
    }
    assert!(dir.join("samples/boom.wav").is_file());
    assert!(dir.join("samples/boom-2.wav").is_file(), "kept beside");
    assert!(
        r.status().contains("boom-2.wav is in samples/"),
        "{}",
        r.status()
    );
    r.tap("encoder");
    let on = r.m.session.project.pads[0].sample.clone().unwrap();
    assert!(on.starts_with("boom"), "{on}");

    let odd = inbox.join("voice.m4a");
    std::fs::write(&odd, b"x").unwrap();
    desk.borrow_mut().waiting.push(odd);
    r.run(0.05);
    assert!(r.status().contains("voice.m4a: only WAV"), "{}", r.status());
    assert!(!dir.join("samples/voice.m4a").exists());
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&inbox);
}

#[test]
fn an_exported_song_is_offered_and_can_be_shared_again() {
    let dir = scratch("tablet-share");
    let (mut r, desk) = tablet(&dir);
    choose(&mut r, "Share the last exported song");
    assert!(
        r.status().contains("nothing exported yet"),
        "{}",
        r.status()
    );
    r.m.session.project.song = vec![0];
    super::super::song::export_audio(&mut r.m, "beat");
    r.finish_export();
    let file = dir.join("recordings/beat.wav");
    assert_eq!(desk.borrow().shared, std::slice::from_ref(&file));
    choose(&mut r, "Share the last exported song");
    assert_eq!(desk.borrow().shared, [file.clone(), file]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_computer_has_no_tablet_entries() {
    let r = Rig::bundled();
    assert_eq!(menu::entries(&r.m).count(), menu::ENTRIES.len());
}

#[test]
fn a_change_made_just_before_the_screen_goes_is_on_disk_and_held_pads_are_let_go() {
    let dir = scratch("tablet-hide");
    let (mut r, _) = tablet(&dir);
    r.m.session.project.bpm = 97.0;
    r.m.session.dirty = true;
    r.pad_down(0, 100);
    let mut app = PanelApp::new(Panel::new(r.m), |_| {});
    app.let_go().hidden();
    let (saved, _) = Session::open(&dir).unwrap();
    assert_eq!(saved.project.bpm, 97.0);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_project_behind_a_lesson_is_saved_too() {
    let dir = scratch("tablet-lesson");
    let (mut r, _) = tablet(&dir);
    r.m.ui.learn.practice = Some(scratch("tablet-practice").join("practice"));
    r.m.session.project.bpm = 88.0;
    r.m.session.dirty = true;
    learn::start(&mut r.m, 0);
    assert!(learn::active(&r.m));
    r.m.hidden();
    assert!(learn::active(&r.m), "the lesson goes on");
    let (saved, _) = Session::open(&dir).unwrap();
    assert_eq!(saved.project.bpm, 88.0);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_sequence_plays_on_with_no_screen_to_tick_the_app() {
    let dir = scratch("tablet-behind");
    let (s, kit) = Session::open(&dir).unwrap();
    let mut r = Rig::with(s, kit, false);
    r.tap("play");
    r.run(0.1);
    assert!(r.m.running());
    let second = RATE as usize;
    for at in 0..20 {
        let out = r.m.backend().unwrap().pull(second);
        assert!(peak(&out) > 0.01, "silent in second {at}");
    }
}

/// Screen sizes in points, and what the system covers at the top and bottom.
const SCREENS: [(&str, [f32; 2]); 6] = [
    ("mini", [1133.0, 744.0]),
    ("mini upright", [744.0, 1133.0]),
    ("11-inch", [1210.0, 834.0]),
    ("11-inch upright", [834.0, 1210.0]),
    ("13-inch", [1376.0, 1032.0]),
    ("13-inch upright", [1032.0, 1376.0]),
];
const COVERED: [f32; 2] = [32.0, 25.0];

#[test]
fn the_panel_fits_every_ipad_inside_the_safe_area() {
    let out = std::env::var_os("MPC_PANEL_PNG_DIR").map(PathBuf::from);
    for (name, [w, h]) in SCREENS {
        let safe = Rect::from_min_max(pos2(0.0, COVERED[0]), pos2(w, h - COVERED[1]));
        let mut panel = Panel::new(DemoModel::with_drum_names());
        let mut stage = crate::panel::render::Stage::new([w, h], 2.0, 1.0);
        stage.covered = COVERED;
        stage.frame(Vec::new(), 0.02, |ui| {
            panel.show(ui);
        });
        let l: &Layout = panel.drawn_layout().unwrap();
        assert_eq!(l.screen, safe, "{name}");
        for c in &l.controls {
            assert!(
                safe.contains_rect(c.hit.shrink(0.1)),
                "{name}: {} {:?}",
                c.id,
                c.hit
            );
            let least = c.hit.width().min(c.hit.height());
            assert!(least >= MIN_HIT - 0.1, "{name}: {} is {least}", c.id);
            if let Kind::Pad(_) = c.kind {
                let least = c.rect.width().min(c.rect.height());
                assert!(least >= 70.0, "{name}: {} is {least}", c.id);
            }
        }
        let used = l
            .controls
            .iter()
            .fold(Rect::NOTHING, |r, c| r.union(c.rect));
        assert!(
            used.width() > safe.width() * 0.8 || used.height() > safe.height() * 0.8,
            "{name}: {used:?}"
        );
        let canvas = stage.canvas_in(Rect::from_min_size(Pos2::ZERO, vec2(w, h)));
        assert_eq!(
            canvas.rgb(4, 4),
            canvas.rgb(4, 2 * h as usize - 4),
            "{name}"
        );
        assert_ne!(canvas.rgb(4, 4), [0, 0, 0], "{name}: the edges are painted");
        if let Some(d) = &out {
            canvas.write_png(&d.join(format!("ipad-{}.png", name.replace(' ', "-"))));
        }
    }
}
