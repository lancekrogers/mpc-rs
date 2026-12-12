//! Pressure into Pad FX, and K1-K3 and the fader meeting their parameters by takeover.

use mpc_core::control::{NEAR, fader_led};
use mpc_core::fx::FxCommand;

use super::Rig;
use crate::panel::gfx::{self, Takeover};
use crate::panel::model::PanelAction;

fn knob_arrow(r: &Rig, k: usize) -> Takeover {
    let Some(gfx::Screen::Sample(s)) = r.view().gfx else {
        panic!("Sample Mode draws the waveform");
    };
    s.params.knobs[k].as_ref().expect("a knob").takeover
}

#[test]
fn pad_fx_takes_the_press_pressure_and_follows_it_until_release() {
    let mut r = Rig::bundled();
    r.tap("padfx");
    r.m.sent_fx.clear();
    r.act(PanelAction::Pressure {
        pad: 2,
        pressure: 0.3,
    });
    let c = r.pad_down(2, 90);
    r.act(PanelAction::Pressure {
        pad: 2,
        pressure: 0.8,
    });
    r.pad_up(2, c);
    let amount = crate::panel::engine::pad_fx::amount;
    let near = |a: f64, b: f64| (a - amount(b)).abs() < 1e-6;
    let sent = &r.m.sent_fx;
    assert!(
        matches!(sent[0], FxCommand::PadFxDown { pad: 2, pressure } if near(pressure, 0.3)),
        "{sent:?}"
    );
    assert!(
        matches!(sent[1], FxCommand::PadFxPressure { pad: 2, pressure } if near(pressure, 0.8)),
        "{sent:?}"
    );
    assert_eq!(sent[2], FxCommand::PadFxUp { pad: 2 });
    r.act(PanelAction::Pressure {
        pad: 2,
        pressure: 0.5,
    });
    assert_eq!(r.m.sent_fx.len(), 3, "no pressure for a pad that is up");
}

#[test]
fn a_knob_keeps_its_position_on_a_new_page_and_meets_the_parameter_scaled() {
    let mut r = Rig::bundled();
    r.hit(0, 100);
    assert_eq!(r.knob(0), 0.0, "TRIM: K1 is START");
    r.set("k1", 0.4);
    assert!(
        (r.knob(0) - 0.4).abs() < 0.01,
        "a fresh knob holds its parameter"
    );
    assert_eq!(knob_arrow(&r, 0), Takeover::Caught);
    r.tap("b2");
    let param = r.knob(0);
    assert!(
        (param - 0.4).abs() > NEAR as f32,
        "TUNE's K1 is elsewhere: {param}"
    );
    let drawn = r.view().dial("k1").value;
    assert!(
        (drawn - 0.4).abs() < 1e-6,
        "the knob stays where it was: {drawn}"
    );
    let want = if param > 0.4 {
        Takeover::Up
    } else {
        Takeover::Down
    };
    assert_eq!(knob_arrow(&r, 0), want, "the arrow says which way to turn");
    let to = if param > 0.4 { 0.45 } else { 0.35 };
    r.set("k1", to);
    let moved = r.knob(0);
    assert!(
        (moved - param).abs() > 1e-6 && (moved - to).abs() > NEAR as f32,
        "scaled: the parameter moves with the knob, without jumping to it ({param} -> {moved})"
    );
    let end = if param > 0.4 { 1.0 } else { 0.0 };
    r.set("k1", end);
    assert!(
        (r.knob(0) - end).abs() < 0.02,
        "they meet at the end: {}",
        r.knob(0)
    );
    assert_eq!(knob_arrow(&r, 0), Takeover::Caught);
}

#[test]
fn the_fader_picks_up_a_new_pad_only_when_it_passes_its_value() {
    let mut r = Rig::bundled();
    r.m.ui.menus.fader_on = true;
    r.hit(0, 100);
    let vol = |r: &Rig| r.view().dial("fader").value;
    r.set("fader", 0.2);
    let first = r.m.pad(0).volume_db;
    r.hit(1, 100);
    let p1 = r.m.pad(1).volume_db;
    let shown = super::super::takeover::fader_light(&r.m);
    let param = r.m.ui.takeover.panel.get(mpc_core::control::Control::Fader);
    assert!(param.position().is_some());
    assert!(
        (vol(&r) - 0.2).abs() < 1e-6,
        "the handle stays put on the new pad"
    );
    let target = super::super::menus::FADER_TARGETS[0].knob(&r.m).meter as f64;
    assert!(
        (shown as f64 - fader_led(target, false)).abs() < 1e-6,
        "LED follows the parameter"
    );
    let short = if target > 0.2 { 0.21 } else { 0.19 };
    r.set("fader", short as f32);
    assert_eq!(
        r.m.pad(1).volume_db,
        p1,
        "pickup: nothing until the fader reaches it"
    );
    r.set(
        "fader",
        target as f32 + if target > 0.2 { 0.01 } else { -0.01 },
    );
    assert_ne!(
        r.m.pad(1).volume_db,
        p1,
        "picked up once it passed the value"
    );
    assert_eq!(r.m.pad(0).volume_db, first);
}

#[test]
fn midi_config_sets_the_takeover_modes_and_the_project_keeps_them() {
    use mpc_core::control::{TakeoverMode, TakeoverModes};
    let mut r = Rig::bundled();
    r.shift_pad(7);
    r.turn("encoder", 10);
    r.tap("minus");
    assert_eq!(r.m.ui.takeover.panel.modes.params, TakeoverMode::Pickup);
    r.turn("encoder", 2);
    r.tap("plus");
    let stored = TakeoverModes::from_project(&r.m.session.project);
    assert_eq!(stored.params, TakeoverMode::Pickup);
    assert_eq!(stored.fader, TakeoverMode::Scaled);
    assert!(r.m.session.dirty);
    assert!(r.text().contains("Fader Takeover"), "{}", r.text());
}
