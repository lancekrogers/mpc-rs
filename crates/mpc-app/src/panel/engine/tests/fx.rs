use super::{Rig, peak, scratch};
use crate::panel::engine::screen::ScreenId;
use crate::session::Session;

fn bundled_fx() -> Rig {
    let (mut s, kit) = Session::bundled().unwrap();
    s.project.bpm = 120.0;
    Rig::with(s, kit, true)
}

fn tail(r: &mut Rig) -> f32 {
    r.run(0.6);
    r.hit(1, 127);
    r.run(0.25);
    peak(&r.run(0.5))
}

#[test]
fn knob_fx_engages_from_any_screen_and_k1_k3_edit_it() {
    let mut r = bundled_fx();
    let dry = tail(&mut r);
    r.shift_tap("knobfx");
    assert_eq!(r.m.screen, ScreenId::FxSelect);
    let names = mpc_core::fx::knob::knob_fx_names();
    let at = names.iter().position(|n| n.contains("Reverb")).unwrap();
    r.turn("encoder", at as i32);
    r.tap("encoder");
    assert!(r.m.session.fx.knob_fx.kind.contains("Reverb"));
    r.tap("b2");
    r.tap("sample");
    r.tap("knobfx");
    assert!(r.m.session.fx.knob_fx.on);
    assert_eq!(r.view().light("knobfx"), crate::panel::model::Light::Lit);
    let label = r.view().dials["k1"].label.clone();
    assert_ne!(label, "START", "K1 belongs to the effect");
    r.turn("k3", 30);
    let wet = tail(&mut r);
    assert!(wet > dry * 1.5 + 0.001, "reverb tail: dry {dry} wet {wet}");
    r.tap("knobfx");
    assert!(!r.m.session.fx.knob_fx.on);
    r.healthy();
}

#[test]
fn pad_fx_holds_compressor_and_flex_beat_reach_the_engine_and_save() {
    let dir = scratch("fx");
    let mut r = Rig::project(&dir, true);
    r.tap("seq");
    r.tap("padfx");
    assert_eq!(r.m.screen, ScreenId::PadFx);
    let c = r.pad_down(3, 120);
    assert!(r.m.ui.fx.held.contains(&3));
    assert!(r.view().pads[3].flash > 0.0);
    r.turn("k1", 10);
    r.pad_up(3, c);
    assert!(r.m.ui.fx.held.is_empty());
    r.tap("b1");
    assert!(
        r.m.ui.fx.latched.contains_key(&3),
        "B1 latches the pad touched last"
    );
    assert!(!r.m.session.fx.pad_fx.latch, "no global latch");
    r.shift_tap("padfx");
    assert_eq!(r.m.screen, ScreenId::FlexBeat);
    r.hit(4, 100);
    r.turn("k1", 1);
    assert_eq!(
        r.m.session.fx.flex_beat.mode,
        mpc_core::fx::flex_beat::FlexMode::Loop
    );
    r.shift_pad(4);
    assert_eq!(r.m.screen, ScreenId::Compressor);
    r.tap("b3");
    assert!(!r.m.session.fx.compressor.bypass);
    r.turn("k3", 50);
    r.m.closing();
    let (again, _) = Session::open(&dir).unwrap();
    assert!(!again.fx.compressor.bypass, "effect settings are saved");
    assert!(!again.fx.pad_fx.latch);
    r.healthy();
    std::fs::remove_dir_all(&dir).unwrap();
}
