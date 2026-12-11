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
