//! Settings and the project outlive a restart: everything is written under scratch folders
//! and read back by a new model built the way a launch builds it.

use std::path::{Path, PathBuf};

use mpc_audio::fake::{FakeControl, FakeInputs};
use mpc_core::control::{TakeoverMode, TakeoverModes};
use mpc_core::record::RecConfig;
use serde_json::json;

use super::{Rig, peak, scratch};
use crate::capture::{INPUT_ID_KEY, Sampling};
use crate::dirs::Dirs;
use crate::panel::PanelModel;
use crate::panel::engine::record::Monitor;
use crate::panel::engine::screen::ScreenId;
use crate::startup::{self, FIRST_PROJECT, Launch, Open};

pub(super) const LISTING: [(&str, &str); 2] = [("usb:1", "USB A"), ("usb:2", "USB B")];

fn host(listing: &[(&str, &str)]) -> (Sampling, FakeControl) {
    let (host, ctl) = FakeInputs::new(&[], Some(listing[0].0), 48_000, 1);
    ctl.set_listing(listing);
    (Sampling::new(Box::new(host), RecConfig::default()), ctl)
}

fn launch(root: &Path, open: &Open, read_only: bool) -> Launch {
    startup::open(open, read_only, Some(&Dirs::under(root))).unwrap()
}

/// A launch as `main` makes it: the input restored, then the model over the null backend.
pub(super) fn start(
    root: &Path,
    open: &Open,
    read_only: bool,
    listing: &[(&str, &str)],
) -> (Rig, FakeControl) {
    let mut l = launch(root, open, read_only);
    let (mut sampling, ctl) = host(listing);
    if let Some(note) = startup::restore_input(&mut sampling, None, &l) {
        l.session.message = note;
    }
    let Launch {
        session,
        kit,
        machine,
    } = l;
    let mut r = Rig::with(session, kit, false);
    r.m = r.m.with_machine(machine).with_sampling(sampling);
    (r, ctl)
}

fn quit(mut r: Rig) {
    r.m.closing();
}

fn files(root: &Path) -> Vec<PathBuf> {
    fn walk(d: &Path, out: &mut Vec<PathBuf>) {
        if let Ok(rd) = std::fs::read_dir(d) {
            for e in rd.flatten() {
                let p = e.path();
                if p.is_dir() {
                    walk(&p, out);
                }
                out.push(p);
            }
        }
    }
    let mut out = Vec::new();
    walk(root, &mut out);
    out
}

#[test]
fn the_input_and_device_settings_come_back_after_a_restart_without_opening_anything() {
    let root = scratch("persist-input");
    let (mut r, ctl) = start(&root, &Open::Default, false, &LISTING);
    let usb2 = r.m.sampling.as_ref().unwrap().devices().unwrap()[1].clone();
    super::super::settings::choose(&mut r.m, &usb2);
    let calib = json!({"calibrations": [{"device": "event9", "width": 1280}]});
    r.m.set_setting(crate::touch::saved::KEY, Some(calib.clone()));
    let modes = TakeoverModes {
        params: TakeoverMode::Instant,
        knob_fx: TakeoverMode::Pickup,
        fader: TakeoverMode::Scaled,
    };
    super::super::takeover::set_modes(&mut r.m, modes);
    for _ in 0..3 {
        super::super::record::rec_gain_step(&mut r.m, 1);
    }
    super::super::record::set_monitor(&mut r.m, Monitor::Auto);
    r.m.ui.record.threshold_db = -40.0;
    quit(r);
    assert!(ctl.opened().is_empty());

    let (r, ctl) = start(&root, &Open::Default, false, &LISTING);
    let s = r.m.sampling.as_ref().unwrap();
    assert_eq!(s.selected_device().unwrap().id, "usb:2");
    assert!(ctl.opened().is_empty(), "restoring opens no device");
    let app = r.m.session.project.app.clone().unwrap();
    assert_eq!(app[crate::touch::saved::KEY], calib);
    assert_eq!(app[crate::capture::REC_GAIN_KEY], 3.0);
    assert_eq!(r.m.ui.takeover.panel.modes, modes);
    assert_eq!(r.m.ui.record.monitor, Monitor::Auto);
    assert_eq!(r.m.ui.record.threshold_db, -40.0);
    let file: serde_json::Value =
        serde_json::from_slice(&std::fs::read(Dirs::under(&root).settings_file()).unwrap())
            .unwrap();
    assert_eq!(file["inputId"], "usb:2");
    assert_eq!(file["inputLabel"], "USB B");
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn a_missing_saved_input_falls_back_to_the_default_visibly_and_is_kept() {
    let root = scratch("persist-missing");
    let (mut r, _) = start(&root, &Open::Default, false, &LISTING);
    let usb2 = r.m.sampling.as_ref().unwrap().devices().unwrap()[1].clone();
    super::super::settings::choose(&mut r.m, &usb2);
    quit(r);

    let (r, ctl) = start(&root, &Open::Default, false, &LISTING[..1]);
    let s = r.m.sampling.as_ref().unwrap();
    assert_eq!(s.selected_device().unwrap().id, "usb:1");
    assert!(
        r.status().contains("USB B not found") && r.status().contains("default"),
        "{}",
        r.status()
    );
    assert!(ctl.opened().is_empty());
    quit(r);
    let (r, _) = start(&root, &Open::Default, false, &LISTING);
    assert_eq!(
        r.m.session.project.app.as_ref().unwrap()[INPUT_ID_KEY],
        "usb:2",
        "the saved input is not forgotten"
    );
    assert_eq!(
        r.m.sampling.as_ref().unwrap().selected_device().unwrap().id,
        "usb:2"
    );
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn the_first_launch_makes_a_project_that_plays_and_a_relaunch_reopens_it_with_its_takes() {
    let root = scratch("persist-first");
    let (mut r, ctl) = start(&root, &Open::Default, false, &[("in", "In")]);
    let dir = Dirs::under(&root).projects().join(FIRST_PROJECT);
    assert!(dir.join("project.json").is_file(), "written at once");
    assert_eq!(r.view().project, FIRST_PROJECT);
    assert!(r.view().badges.is_empty(), "{:?}", r.view().badges);
    r.tap("play");
    assert!(peak(&r.run(2.0)) > 0.05, "PLAY makes music at once");
    r.tap("stop");
    r.run(0.1);

    r.tap("seq");
    r.hit(8, 100);
    r.tap("seqrecord");
    r.tap("play");
    r.run(0.2);
    r.hit(0, 100);
    r.run(0.3);
    r.hit(2, 90);
    r.run(0.2);
    r.tap("stop");
    r.run(0.1);
    assert!(!r.m.session.project.sequences[8].events.is_empty());
    let recorded = r.m.session.project.sequences[8].events.clone();

    r.tap("samplerecord");
    r.hit(12, 100);
    let data: Vec<f32> = (0..9_600).map(|i| 0.5 * (i as f32 * 0.05).sin()).collect();
    for block in data.chunks(480) {
        assert!(ctl.feed(block));
    }
    let until = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while r.m.sampling.as_ref().unwrap().status().recorded_frames < 9_600
        && std::time::Instant::now() < until
    {
        std::thread::sleep(std::time::Duration::from_millis(2));
        r.run(0.005);
    }
    r.hit(12, 100);
    let until = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while r.m.kit.pads[12].sample == r.m.kit.pads[0].sample && std::time::Instant::now() < until {
        std::thread::sleep(std::time::Duration::from_millis(2));
        r.run(0.005);
    }
    let take = r.m.session.project.pads[12].sample.clone().unwrap();
    quit(r);

    let (r, _) = start(&root, &Open::Default, false, &[("in", "In")]);
    assert_eq!(r.m.session.dir.as_deref(), Some(dir.as_path()));
    assert_eq!(r.m.session.project.sequences[8].events, recorded);
    assert_eq!(r.m.session.project.pads[12].sample.as_ref(), Some(&take));
    assert!(r.m.kit.missing.is_empty(), "{:?}", r.m.kit.missing);
    assert_eq!(r.m.screen, ScreenId::Sample);
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn read_only_and_no_project_write_nothing_anywhere() {
    for (name, open, ro) in [
        ("ro-default", Open::Default, true),
        ("no-project", Open::Nothing, false),
        ("no-project-ro", Open::Nothing, true),
    ] {
        let root = scratch(&format!("persist-{name}"));
        let (mut r, _) = start(&root, &open, ro, &LISTING);
        let usb2 = r.m.sampling.as_ref().unwrap().devices().unwrap()[1].clone();
        super::super::settings::choose(&mut r.m, &usb2);
        super::super::record::rec_gain_step(&mut r.m, 1);
        r.tap("seq");
        r.tap("seqrecord");
        r.tap("play");
        r.hit(0, 100);
        r.run(0.5);
        r.tap("stop");
        r.run(3.0);
        quit(r);
        assert!(files(&root).is_empty(), "{name}: {:?}", files(&root));
        let (r, _) = start(&root, &open, ro, &LISTING);
        if open == Open::Nothing && !ro {
            assert!(r.view().badges.iter().any(|b| b.contains("not saved")));
        }
        quit(r);
        assert!(files(&root).is_empty(), "{name}: {:?}", files(&root));
    }
}

#[test]
fn a_project_given_on_the_command_line_becomes_the_one_a_plain_launch_reopens() {
    let root = scratch("persist-given");
    let given = root.join("elsewhere").join("beats");
    let (mut r, _) = start(&root, &Open::Dir(given.clone()), false, &LISTING);
    r.m.save_now();
    quit(r);
    let (r, _) = start(&root, &Open::Default, false, &LISTING);
    assert_eq!(r.m.session.dir.as_deref(), Some(given.as_path()));
    quit(r);
    let (r, _) = start(&root, &Open::Kit(given.clone()), false, &LISTING);
    quit(r);
    let (r, _) = start(&root, &Open::Default, false, &LISTING);
    assert_eq!(
        r.m.session.dir.as_deref(),
        Some(given.as_path()),
        "a --kit run does not change it"
    );
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn midi_ports_given_once_are_used_again_and_off_forgets_them() {
    let root = scratch("persist-midi");
    let mut l = launch(&root, &Open::Default, false);
    let given = crate::midi::MidiArgs {
        port: crate::midi::Port::Named("Pads".into()),
        out: Some("Synth".into()),
        ..Default::default()
    };
    startup::midi_ports(given, true, true, &mut l.machine);
    let mut l = launch(&root, &Open::Default, false);
    let back = startup::midi_ports(Default::default(), false, false, &mut l.machine);
    assert_eq!(back.port, crate::midi::Port::Named("Pads".into()));
    assert_eq!(back.out.as_deref(), Some("Synth"));
    startup::midi_ports(Default::default(), true, false, &mut l.machine);
    let mut l = launch(&root, &Open::Default, false);
    let back = startup::midi_ports(Default::default(), false, false, &mut l.machine);
    assert_eq!(back.port, crate::midi::Port::Off);
    assert_eq!(back.out.as_deref(), Some("Synth"));
    std::fs::remove_dir_all(&root).unwrap();
}
