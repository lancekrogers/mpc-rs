//! Every list screen moves the same way: the ENCODER turns clockwise down the list, + and the
//! Up arrow move up, − and the Down arrow move down (guide p.17), and the ends hold.

use super::EngineModel;
use super::screen::ScreenId;
use super::tests::Rig;
use crate::panel::model::PanelAction;

fn arrow(r: &mut Rig, steps: i32) {
    r.act(PanelAction::Turn {
        control: "arrows",
        steps,
        shift: false,
    });
}

/// Checks a list at row 0 with at least two rows and `n` rows in all.
fn moves(r: &mut Rig, name: &str, at: fn(&EngineModel) -> usize, n: usize) {
    assert_eq!(at(&r.m), 0, "{name} starts at row 0");
    arrow(r, -1);
    assert_eq!(at(&r.m), 1, "{name}: Down from row 0");
    arrow(r, 1);
    assert_eq!(at(&r.m), 0, "{name}: Up from row 1");
    r.tap("minus");
    assert_eq!(at(&r.m), 1, "{name}: − moves down");
    r.tap("plus");
    assert_eq!(at(&r.m), 0, "{name}: + moves up");
    r.tap("plus");
    assert_eq!(at(&r.m), 0, "{name}: the top holds");
    r.turn("encoder", 1);
    assert_eq!(at(&r.m), 1, "{name}: the encoder turns down the list");
    r.turn("encoder", -1);
    assert_eq!(at(&r.m), 0, "{name}: and back up");
    r.turn("encoder", n as i32 + 5);
    assert_eq!(at(&r.m), n - 1, "{name}: the bottom holds");
    arrow(r, -1);
    assert_eq!(at(&r.m), n - 1, "{name}: Down at the bottom holds");
}

#[test]
fn sample_select_moves_down_on_down_and_up_on_up() {
    let mut r = Rig::bundled();
    r.tap("sampleselect");
    assert_eq!(r.m.screen, ScreenId::Browser);
    r.m.ui.menus.at = 0;
    let n = super::browser::browser_rows(&r.m).0.len();
    assert!(n >= 2);
    moves(&mut r, "SAMPLE SELECT", |m| m.ui.menus.at, n);
}

#[test]
fn the_fader_menu_project_menu_and_fx_select_move_alike() {
    let mut r = Rig::bundled();
    r.shift_pad(8);
    assert_eq!(r.m.screen, ScreenId::Fader);
    r.m.ui.menus.fader_target = 0;
    moves(
        &mut r,
        "FADER",
        |m| m.ui.menus.fader_target,
        super::menus::FADER_TARGETS.len(),
    );
    r.tap("b1");

    let mut r = Rig::bundled();
    r.shift_pad(15);
    assert_eq!(r.m.screen, ScreenId::Project);
    let n = super::project::rows(&r.m).len();
    moves(&mut r, "PROJECT", |m| m.ui.project.at, n);

    let mut r = Rig::bundled();
    r.shift_tap("knobfx");
    assert_eq!(r.m.screen, ScreenId::FxSelect);
    r.m.ui.fx.at = 0;
    let n = mpc_core::fx::knob::knob_fx_names().len();
    moves(&mut r, "FX SELECT", |m| m.ui.fx.at, n);
}

#[test]
fn the_song_list_moves_alike() {
    let mut r = Rig::bundled();
    r.shift_pad(11);
    assert_eq!(r.m.screen, ScreenId::Song);
    for pad in [0, 1, 2] {
        r.hit(pad, 100);
        r.tap("b3");
    }
    r.m.ui.song.cursor = 0;
    moves(&mut r, "SONG", |m| m.ui.song.cursor, 3);
}

#[test]
fn the_settings_input_list_moves_alike() {
    let (host, ctl) = mpc_audio::fake::FakeInputs::new(&["A", "B", "C"], Some("A"), 48_000, 2);
    let _ = ctl;
    let sampling =
        crate::capture::Sampling::new(Box::new(host), mpc_core::record::RecConfig::default());
    let mut r = Rig::bundled();
    r.m = r.m.with_sampling(sampling);
    r.tap("inputpick");
    r.tap("encoder");
    r.m.ui.settings.picking = Some(0);
    moves(
        &mut r,
        "SETTINGS input",
        |m| m.ui.settings.picking.unwrap(),
        3,
    );
}

#[test]
fn the_view_marks_list_screens_and_their_kind() {
    use crate::panel::model::RowKind;
    let mut r = Rig::bundled();
    assert_eq!(r.view().rows, None, "the main screen turns values");
    r.tap("sampleselect");
    assert_eq!(r.view().rows, Some(RowKind::Pick));
    r.tap("b1");
    r.tap("inputpick");
    assert_eq!(r.view().rows, Some(RowKind::Values));
    r.tap("b1");
    r.shift_pad(7);
    assert_eq!(r.view().rows, Some(RowKind::Values), "MIDI Config");
    r.tap("b1");
    r.shift_pad(15);
    assert_eq!(r.view().rows, Some(RowKind::Pick));
}
