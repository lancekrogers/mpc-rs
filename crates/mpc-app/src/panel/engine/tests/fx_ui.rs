//! Flex Beat, Knob FX selection and the Compressor controls.

use mpc_core::fx::FxCommand;
use mpc_core::fx::knob::knob_fx_names;
use mpc_core::fx::knob::specs::knob_fx_specs;

use super::{Rig, peak, scratch};
use crate::panel::engine::screen::ScreenId;
use crate::panel::gfx;
use crate::panel::model::{Light, PanelAction, Tone};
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

fn turn_shift(r: &mut Rig, control: &'static str, steps: i32) {
    r.act(PanelAction::Turn {
        control,
        steps,
        shift: true,
    });
}

/// A long spin in chunks the audio thread keeps up with.
fn spin(r: &mut Rig, control: &'static str, steps: i32, shift: bool) {
    let mut left = steps;
    while left != 0 {
        let n = left.clamp(-30, 30);
        r.act(PanelAction::Turn {
            control,
            steps: n,
            shift,
        });
        r.run(0.01);
        left -= n;
    }
}

fn shifted_dial(r: &mut Rig, id: &str) -> crate::panel::model::DialLook {
    r.press("shift");
    let d = r.view().dials[id].clone();
    r.now += 1.0;
    r.release("shift");
    d
}

fn load(r: &mut Rig, name: &str) {
    r.shift_tap("knobfx");
    assert_eq!(r.m.screen, ScreenId::FxSelect);
    let at = knob_fx_names().iter().position(|n| *n == name).unwrap();
    r.turn("encoder", at as i32 - r.m.ui.fx.at as i32);
    r.tap("encoder");
    assert_eq!(r.m.session.fx.knob_fx.kind, name);
}

fn grid(r: &Rig) -> gfx::GridScreen {
    match r.view().gfx {
        Some(gfx::Screen::Grid(g)) => g,
        other => panic!("expected a grid, got {other:?}"),
    }
}

#[test]
fn entering_flex_beat_selects_pad_1_empty() {
    let mut r = bundled_fx();
    r.shift_tap("padfx");
    assert_eq!(r.m.screen, ScreenId::FlexBeat);
    assert_eq!(r.m.ui.fx.flex_pad, 0);
    let g = grid(&r);
    assert_eq!(g.cells[0].label, "Empty");
    assert_eq!(g.cells[0].state, gfx::CellState::On, "pad 1 is the pick");
    assert!(g.cells[1..].iter().all(|c| c.state == gfx::CellState::Off));
    assert!(r.view().pads[0].selected && r.view().pads[0].name == "Empty");
    assert!(
        r.m.sent_fx.contains(&FxCommand::FlexPad(0)),
        "the engine is told: {:?}",
        r.m.sent_fx
    );
    r.hit(5, 100);
    assert_eq!(r.m.ui.fx.flex_pad, 5);
    assert!(grid(&r).cells[5].state == gfx::CellState::On);
    r.tap("sample");
    r.shift_tap("padfx");
    assert_eq!(r.m.ui.fx.flex_pad, 0, "every entry starts on Empty");
    assert!(grid(&r).cells[0].state == gfx::CellState::On);
    assert!(grid(&r).cells[5].state == gfx::CellState::Off);
    r.run(0.1);
    r.healthy();
}

#[test]
fn flex_beat_k3_sets_the_mix_from_0_to_100_percent() {
    let mut r = bundled_fx();
    r.shift_tap("padfx");
    assert_eq!(r.view().dials["k3"].label, "MIX");
    let start = r.m.session.fx.flex_beat.mix;
    assert_eq!(
        r.view().dials["k3"].display,
        format!("{:.0}%", start * 100.0)
    );
    r.turn("k3", -30);
    let down = r.m.session.fx.flex_beat.mix;
    assert!(
        (down - (start - 0.30).max(0.0)).abs() < 1e-9,
        "{start} -> {down}"
    );
    assert_eq!(
        r.view().dials["k3"].display,
        format!("{:.0}%", down * 100.0)
    );
    assert!(
        r.m.sent_fx
            .iter()
            .any(|c| matches!(c, FxCommand::FlexMix(v) if (*v - down).abs() < 1e-9)),
        "{:?}",
        r.m.sent_fx
    );
    spin(&mut r, "k3", -200, false);
    assert_eq!(r.m.session.fx.flex_beat.mix, 0.0);
    assert_eq!(r.view().dials["k3"].display, "0%");
    spin(&mut r, "k3", 200, false);
    assert_eq!(r.m.session.fx.flex_beat.mix, 1.0);
    assert_eq!(r.view().dials["k3"].display, "100%");
    assert!((r.view().dials["k3"].value - 1.0).abs() < 1e-6);
    r.set("k3", 0.5);
    assert_eq!(r.m.session.fx.flex_beat.mix, 0.5, "a drag sets it too");
    assert!(r.m.session.dirty);
    r.run(0.1);
    r.healthy();
}

#[test]
fn shift_k1_to_k3_edit_the_knob_fx_shift_parameters() {
    let mut r = bundled_fx();
    let name = knob_fx_names()
        .into_iter()
        .find(|n| {
            knob_fx_specs()
                .iter()
                .find(|s| s.name == *n)
                .is_some_and(|s| (3..6).all(|i| s.params.get(i).is_some_and(|p| p.is_some())))
        })
        .expect("an effect with six parameters");
    load(&mut r, name);
    r.tap("knobfx");
    assert!(r.m.session.fx.knob_fx.on);
    let before = r.m.session.fx.knob_fx.params;
    for (k, control) in ["k1", "k2", "k3"].into_iter().enumerate() {
        let plain = r.view().dials[control].label.clone();
        turn_shift(&mut r, control, 7);
        let after = r.m.session.fx.knob_fx.params;
        assert!(
            (after[3 + k] - (before[3 + k] + 0.07).min(1.0)).abs() < 1e-9,
            "SHIFT+K{} moves parameter {}: {:?} -> {:?}",
            k + 1,
            4 + k,
            before,
            after
        );
        for i in 0..3 {
            assert_eq!(after[i], before[i], "the plain knobs are not touched");
        }
        let shifted = shifted_dial(&mut r, control);
        assert_ne!(
            shifted.label, plain,
            "the display shows the SHIFT parameter"
        );
    }
    let sent: Vec<usize> =
        r.m.sent_fx
            .iter()
            .filter_map(|c| match c {
                FxCommand::KnobFxParam { index, .. } => Some(*index),
                _ => None,
            })
            .collect();
    assert!(
        [3, 4, 5].iter().all(|i| sent.contains(i)),
        "the engine got each: {sent:?}"
    );
    r.run(0.1);
    r.healthy();
}

#[test]
fn fx_select_pads_choose_which_pads_feed_knob_fx() {
    let mut r = bundled_fx();
    let dry = tail(&mut r);
    load(&mut r, "Reverb Medium");
    assert!(r.m.session.fx.knob_fx.pads.iter().all(|p| !*p));
    r.tap("knobfx");
    r.turn("k3", 40);
    r.tap("sample");
    let unfed = tail(&mut r);
    assert!(
        unfed < dry * 1.2 + 0.001,
        "no pad feeds it: {unfed} vs {dry}"
    );

    r.shift_tap("knobfx");
    r.hit(1, 100);
    assert!(r.m.session.fx.knob_fx.pads[1] && !r.m.session.fx.knob_fx.pads[0]);
    assert!(
        r.status().contains("now goes through the knob effect"),
        "{}",
        r.status()
    );
    r.tap("sample");
    let fed = tail(&mut r);
    assert!(fed > dry * 1.5 + 0.001, "pad 2 feeds it: {fed} vs {dry}");

    r.shift_tap("knobfx");
    r.hit(1, 100);
    assert!(!r.m.session.fx.knob_fx.pads[1]);
    assert!(
        r.status()
            .contains("no longer goes through the knob effect"),
        "{}",
        r.status()
    );
    r.tap("sample");
    let again = tail(&mut r);
    assert!(again < dry * 1.2 + 0.001, "{again}");
    r.shift_tap("knobfx");
    r.press("padbank");
    r.hit(1, 100);
    r.release("padbank");
    assert_eq!(r.m.bank, 1);
    r.hit(1, 100);
    assert!(
        r.m.session.fx.knob_fx.pads[17] && !r.m.session.fx.knob_fx.pads[1],
        "the pads of bank B are pads 17-32"
    );
    r.healthy();
}

#[test]
fn fx_select_lights_the_pads_that_feed_knob_fx() {
    let mut r = bundled_fx();
    r.shift_tap("knobfx");
    for i in 0..16 {
        let p = &r.view().pads[i];
        assert!(!p.lit && p.color == Tone::Faint, "pad {i} is dim");
    }
    r.hit(2, 100);
    r.hit(9, 100);
    let v = r.view();
    for (i, p) in v.pads.iter().enumerate() {
        let on = i == 2 || i == 9;
        assert_eq!(p.lit, on, "pad {}", i + 1);
        assert_eq!(p.color, if on { Tone::Green } else { Tone::Faint });
    }
    r.hit(2, 100);
    assert!(!r.view().pads[2].lit && r.view().pads[9].lit);
    r.tap("b2");
    assert!(
        (0..16).all(|i| r.view().pads[i].lit),
        "ALL PADS lights them"
    );
    assert_eq!(r.view().light("b2"), Light::Lit);
    r.set("mainvolume", 0.5);
    assert!((0..16).all(|i| r.view().pads[i].lit));
}

#[test]
fn fx_select_b3_bypasses_the_knob_fx_and_back() {
    let mut r = bundled_fx();
    let dry = tail(&mut r);
    load(&mut r, "Reverb Medium");
    r.tap("b2");
    r.tap("knobfx");
    r.turn("k3", 40);
    assert!(!r.m.session.fx.knob_fx.bypass);
    assert_eq!(r.tab(2), "BYPASS");
    assert_ne!(r.view().light("b3"), Light::Lit);
    r.tap("b3");
    assert!(r.m.session.fx.knob_fx.bypass);
    assert!(r.status().contains("bypassed"), "{}", r.status());
    assert_eq!(r.view().light("b3"), Light::Lit);
    assert!(r.m.session.fx.knob_fx.on, "still engaged");
    r.tap("sample");
    let bypassed = tail(&mut r);
    assert!(
        bypassed < dry * 1.2 + 0.001,
        "bypassed is dry: {bypassed} vs {dry}"
    );
    r.shift_tap("knobfx");
    r.tap("b3");
    assert!(!r.m.session.fx.knob_fx.bypass);
    assert!(r.status().contains("engaged"), "{}", r.status());
    r.tap("sample");
    let wet = tail(&mut r);
    assert!(wet > dry * 1.5 + 0.001, "{wet} vs {dry}");
    r.healthy();
}

fn compressor_rig() -> Rig {
    let dir = scratch("comp-ui");
    let mut r = Rig::project(&dir, true);
    r.shift_pad(4);
    assert_eq!(r.m.screen, ScreenId::Compressor);
    r
}

#[test]
fn compressor_k1_sets_attack_and_k2_the_release_in_milliseconds() {
    let mut r = compressor_rig();
    assert_eq!(r.view().dials["k1"].label, "Attack");
    assert_eq!(r.view().dials["k2"].label, "Release");
    let c = r.m.session.fx.compressor;
    r.turn("k1", 10);
    let up = r.m.session.fx.compressor.attack;
    assert!(
        (up - (c.attack + 0.10)).abs() < 1e-9,
        "{} -> {up}",
        c.attack
    );
    assert!(r.view().dials["k1"].display.ends_with("ms"));
    let shown = r.view().dials["k1"].display.clone();
    r.turn("k1", 5);
    assert_ne!(r.view().dials["k1"].display, shown, "the display follows");
    spin(&mut r, "k1", -300, false);
    assert_eq!(r.view().dials["k1"].display, "0.100 ms");
    spin(&mut r, "k1", 300, false);
    assert_eq!(r.view().dials["k1"].display, "150.000 ms");
    assert_eq!(r.m.session.fx.compressor.attack, 1.0);

    spin(&mut r, "k2", -300, false);
    assert_eq!(r.m.session.fx.compressor.release, 0.0);
    assert_eq!(r.view().dials["k2"].display, "3.0 ms");
    spin(&mut r, "k2", 300, false);
    assert_eq!(r.view().dials["k2"].display, "300.0 ms");
    r.turn("k2", -50);
    let half = r.m.session.fx.compressor.release;
    assert!((half - 0.5).abs() < 1e-9, "{half}");
    assert_eq!(r.m.session.fx.compressor.attack, 1.0, "separate knobs");
    assert!(
        r.m.sent_fx.iter().any(|c| matches!(
            c,
            FxCommand::Compressor(p) if p.release == Some(half)
        )),
        "the engine is told"
    );
    assert!(r.m.session.dirty);
    r.run(0.1);
    r.healthy();
}

#[test]
fn compressor_settings_are_kept_with_the_project() {
    let dir = scratch("comp-keep");
    let mut r = Rig::project(&dir, true);
    r.shift_pad(4);
    r.turn("k1", -10);
    r.turn("k2", 20);
    turn_shift(&mut r, "k3", 40);
    r.tap("b1");
    let want = r.m.session.fx.compressor;
    assert!(want.color);
    r.m.closing();
    let (again, _) = Session::open(&dir).unwrap();
    assert_eq!(again.fx.compressor, want);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn compressor_shift_k3_sets_the_input_boost() {
    let mut r = compressor_rig();
    assert_eq!(r.m.session.fx.compressor.in_boost, 0.0);
    assert_eq!(r.view().dials["k3"].label, "Amount");
    turn_shift(&mut r, "k3", 25);
    let c = r.m.session.fx.compressor;
    assert!((c.in_boost - 0.25).abs() < 1e-9, "{}", c.in_boost);
    assert_eq!(c.amount, 0.0, "plain K3 is the Amount");
    let k = shifted_dial(&mut r, "k3");
    assert_eq!(k.label, "In Boost");
    assert!(
        k.display.ends_with("dB") && k.display != "0.0 dB",
        "{}",
        k.display
    );
    spin(&mut r, "k3", 500, true);
    assert_eq!(r.m.session.fx.compressor.in_boost, 1.0);
    let top = shifted_dial(&mut r, "k3").display;
    spin(&mut r, "k3", -500, true);
    assert_eq!(r.m.session.fx.compressor.in_boost, 0.0);
    assert_eq!(shifted_dial(&mut r, "k3").display, "0.0 dB");
    assert_ne!(top, "0.0 dB");
    r.run(0.1);
    r.healthy();
}

#[test]
fn compressor_b1_toggles_color() {
    let mut r = compressor_rig();
    assert!(!r.m.session.fx.compressor.color);
    assert_eq!(r.tab(0), "");
    let screen = |r: &Rig| match r.view().gfx {
        Some(gfx::Screen::Compressor(c)) => c,
        other => panic!("the Compressor draws its own screen, got {other:?}"),
    };
    assert!(!screen(&r).color);
    assert_ne!(r.view().light("b1"), Light::Lit);
    r.tap("b1");
    assert!(r.m.session.fx.compressor.color);
    assert!(screen(&r).color);
    assert_eq!(r.view().light("b1"), Light::Lit);
    assert!(r.status().contains("color on"), "{}", r.status());
    assert!(
        r.m.sent_fx.iter().any(|c| matches!(
            c,
            FxCommand::Compressor(p) if p.color == Some(true)
        )),
        "the engine is told"
    );
    r.tap("b1");
    assert!(!r.m.session.fx.compressor.color);
    assert!(!screen(&r).color);
    assert!(r.status().contains("color off"), "{}", r.status());
    assert!(r.m.session.fx.compressor.bypass, "color is not the bypass");
    r.run(0.1);
    r.healthy();
}
