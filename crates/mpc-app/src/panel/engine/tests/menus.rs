use super::{Rig, peak, scratch};
use crate::panel::engine::screen::ScreenId;
use crate::panel::gfx;
use crate::panel::model::PanelAction;

#[test]
fn the_fader_moves_its_target_and_turns_off() {
    let mut r = Rig::bundled();
    r.act(PanelAction::Set {
        control: "fader",
        value: 0.5,
    });
    let db = r.m.pad(0).volume_db;
    assert!((-36.0..-32.0).contains(&db), "{db}");
    r.shift_pad(8);
    assert_eq!(r.m.screen, ScreenId::Fader);
    r.turn("encoder", 1);
    r.tap("encoder");
    assert!(r.status().contains("PAN"), "{}", r.status());
    r.turn("fader", 10);
    assert_eq!(r.m.pad(0).pan, 10.0);
    assert_eq!(r.view().dials["fader"].label, "PAN");
    r.shift_pad(8);
    r.tap("b3");
    r.turn("fader", 5);
    assert_eq!(r.m.pad(0).pan, 10.0);
    assert!(r.status().contains("fader is off"), "{}", r.status());
}

#[test]
fn sample_select_puts_a_project_sample_on_the_pad() {
    let dir = scratch("browse");
    let mut r = Rig::project(&dir, false);
    r.m.session.save().unwrap();
    std::fs::copy(dir.join("samples/kick.wav"), dir.join("samples/extra.wav")).unwrap();
    r.press("sample");
    r.hit(10, 100);
    r.release("sample");
    assert_eq!(r.m.sel, 10);
    r.tap("sampleselect");
    assert_eq!(r.m.screen, ScreenId::Browser);
    let Some(gfx::Screen::List(list)) = r.view().gfx else {
        panic!("SAMPLE SELECT is a list");
    };
    let rows: Vec<String> = list.rows.into_iter().map(|x| x.label).collect();
    let at = rows.iter().position(|x| x.contains("extra")).unwrap();
    r.turn("encoder", at as i32);
    r.tap("encoder");
    assert!(r.status().contains("loaded"), "{}", r.status());
    r.run(0.1);
    r.hit(10, 120);
    assert!(peak(&r.run(0.05)) > 0.05);
    r.tap("b1");
    assert_eq!(r.m.screen, ScreenId::Sample);
    r.healthy();
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn midi_config_shows_the_port_state() {
    let mut r = Rig::bundled();
    r.shift_pad(7);
    assert_eq!(r.m.screen, ScreenId::MidiConfig);
    assert!(r.text().contains("MIDI"), "{}", r.text());
}

#[test]
fn sample_select_imports_flac_ogg_and_mp3_onto_the_pad() {
    let dir = scratch("import");
    let mut r = Rig::project(&dir, false);
    r.m.session.save().unwrap();
    let fixtures = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/import");
    for f in ["tone-96k-24.flac", "tone-48k.ogg", "tone-44k.mp3"] {
        std::fs::copy(fixtures.join(f), dir.join("samples").join(f)).unwrap();
    }
    for (pad, f, format) in [
        (3, "tone-96k-24", "FLAC"),
        (4, "tone-48k", "Ogg"),
        (5, "tone-44k", "MP3"),
    ] {
        r.press("sample");
        r.hit(pad, 100);
        r.release("sample");
        r.tap("sampleselect");
        let Some(gfx::Screen::List(list)) = r.view().gfx else {
            panic!("SAMPLE SELECT is a list");
        };
        let at = list
            .rows
            .iter()
            .position(|x| x.label.contains(f) && !x.label.ends_with(".wav"))
            .unwrap_or_else(|| panic!("{f} listed"));
        let from = r.m.ui.menus.at as i32;
        r.turn("encoder", at as i32 - from);
        r.tap("encoder");
        assert!(r.status().contains(format), "{}", r.status());
        assert!(
            r.status().contains(&format!("./samples/{f}")),
            "{}",
            r.status()
        );
        r.run(0.05);
        r.hit(pad, 120);
        assert!(peak(&r.run(0.05)) > 0.05, "{f} plays");
        if r.m.screen == ScreenId::Browser {
            r.tap("b1");
        }
    }
    r.m.session.save().unwrap();
    let saved = std::fs::read_to_string(dir.join("project.json")).unwrap();
    assert!(saved.contains("tone-44k"));
    r.healthy();
    std::fs::remove_dir_all(&dir).unwrap();
}
