//! A project file saved from the panel with every key the panel adds (MIDI rows, takeover
//! modes, input channels, touch calibration) keeps the keys it does not know.
//! `MPC_RS_PANEL_SAVE_DIR` leaves the result there for `scripts/golden/panel-save.mts`.

use std::path::{Path, PathBuf};

use mpc_core::record::RecConfig;
use serde_json::{Value, json};

use super::{Rig, scratch};
use crate::capture::Sampling;
use crate::panel::PanelModel;
use crate::panel::engine::midi_config;
use crate::session::Session;
use crate::touch::fit::Affine;
use crate::touch::saved::{self, Geometry};
use mpc_audio::InputSpec;
use mpc_audio::fake::FakeInputs;

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/projects/starter-beat/project.json")
}

#[test]
fn a_project_saved_from_the_panel_keeps_unknown_keys() {
    let dir = std::env::var_os("MPC_RS_PANEL_SAVE_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| scratch("panel-save"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut raw: Value = serde_json::from_slice(&std::fs::read(fixture()).unwrap()).unwrap();
    raw["zzFuture"] = json!({"kept": true, "list": [1, 2, 3]});
    raw["app"]["zzOther"] = json!("left alone");
    std::fs::write(dir.join("project.json"), raw.to_string()).unwrap();

    let (s, kit) = Session::open(&dir).unwrap();
    let (host, _ctl) = FakeInputs::new(&["Test In"], None, 48_000, 2);
    let mut sampling = Sampling::new(Box::new(host), RecConfig::default());
    sampling.select(&InputSpec::Index(0)).unwrap();
    let mut r = Rig::with(s, kit, false);
    r.m = r.m.with_sampling(sampling);

    r.shift_pad(7);
    let rows = midi_config::rows(&r.m);
    let at = |name: &str| rows.iter().position(|(l, _)| l == name).unwrap() as i32;
    r.turn("encoder", at("MIDI Sync Out"));
    r.tap("plus");
    r.turn("encoder", at("Fader Takeover") - at("MIDI Sync Out"));
    r.tap("minus");
    r.tap("b1");
    r.tap("samplerecord");
    r.turn("k1", 1);
    let g = Geometry::new("test touchscreen", egui::vec2(1280.0, 800.0), 1.5, true);
    let map = Affine {
        row_x: [1280.0, 0.0, 0.0],
        row_y: [0.0, 800.0, 0.0],
    };
    r.m.set_setting(saved::KEY, Some(saved::put(None, &g, &map, 0.4)));
    r.m.closing();

    let saved: Value =
        serde_json::from_slice(&std::fs::read(dir.join("project.json")).unwrap()).unwrap();
    assert_eq!(saved["zzFuture"], raw["zzFuture"]);
    assert_eq!(saved["app"]["zzOther"], "left alone");
    assert_eq!(saved["app"]["midi"]["MIDI Sync Out"], "Midi Clock");
    assert!(saved["takeover"].is_object(), "{}", saved["takeover"]);
    assert_eq!(saved["record"]["channels"], "1");
    assert!(saved::find(saved["app"].get(saved::KEY), &g).is_some());
    if std::env::var_os("MPC_RS_PANEL_SAVE_DIR").is_none() {
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
