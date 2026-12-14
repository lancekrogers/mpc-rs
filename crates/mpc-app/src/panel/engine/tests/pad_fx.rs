//! Pad FX by touch, mouse and key, B1's per-pad latch, the guide's four-at-once order, and
//! Knob FX on the pads it is given. Each effect is judged by the rendered audio.

use egui::{Event, Key, Modifiers, PointerButton, Pos2};
use mpc_core::expression::{TouchVelocity, proven};
use mpc_core::fx::pad_fx::PadFxState;

use super::sheets::Hands;
use super::touch_hits::{Order, TouchRig, tap_events};
use super::{Rig, peak};
use crate::panel::engine::pad_fx::{AMOUNT_FLOOR, amount};
use crate::panel::model::PanelAction;
use crate::session::Session;

/// Pad 3, Flanger: heard plainly on the bundled sequence.
const FX: usize = 2;

fn fx_rig() -> Rig {
    let (mut s, kit) = Session::bundled().unwrap();
    s.project.bpm = 120.0;
    Rig::with(s, kit, true)
}

/// How far `wet` is from `dry`, as a share of the dry signal.
fn change(dry: &[f32], wet: &[f32]) -> f64 {
    let diff: f64 = dry
        .iter()
        .zip(wet)
        .map(|(a, b)| f64::from((a - b).abs()))
        .sum();
    let base: f64 = dry.iter().map(|a| f64::from(a.abs())).sum();
    diff / base.max(1e-9)
}

fn state(r: &mut Rig) -> PadFxState {
    let b = r.m.backend().unwrap();
    b.engine().player().mixer().fx().unwrap().pad_fx().state()
}

fn playing_pad_fx(r: &mut Rig) {
    r.tap("padfx");
    r.tap("play");
    r.run(0.5);
}

/// The captured screen's taps first teach the device (six of them, past the fourth that
/// used to make contact size the measure), then one finger holds the effect's pad.
fn touch_render(mode: TouchVelocity, engage: bool) -> (Vec<f32>, TouchRig, Vec<f64>) {
    let mut t = TouchRig::with(fx_rig());
    t.r.m.ui.touch_velocity = mode;
    let at = t.device_point(t.pad(0));
    for i in 0..6 {
        t.feed(&tap_events(100 + i as i32, at, i, Order::SameFrame));
        t.r.run(0.1);
    }
    t.r.run(1.0);
    playing_pad_fx(&mut t.r);
    let ev = tap_events(300, t.device_point(t.pad(FX)), 1, Order::SameFrame);
    let (held, lift) = ev.split_at(ev.len() - 4);
    let mut amounts = Vec::new();
    if engage {
        for frame in held.split_inclusive(|e| e.0 == 0) {
            t.feed(frame);
            t.r.run(0.02);
            amounts.push(t.r.m.ui.fx.amount[FX]);
        }
    }
    let out = t.r.run(0.8);
    if engage {
        t.feed(lift);
    }
    (out, t, amounts)
}

#[test]
fn a_finger_on_the_captured_screen_engages_an_audible_effect_in_every_mode() {
    for mode in TouchVelocity::ALL {
        let (dry, _, _) = touch_render(mode, false);
        let (wet, mut t, amounts) = touch_render(mode, true);
        let (first, last) = (amounts[0], *amounts.last().unwrap());
        match mode {
            TouchVelocity::Full => assert!(amounts.iter().all(|&a| a == 1.0), "{amounts:?}"),
            TouchVelocity::Position => {
                assert!(
                    amounts.iter().all(|&a| (a - amount(0.5)).abs() < 0.02),
                    "{amounts:?}"
                )
            }
            TouchVelocity::Pressure => {
                assert!(
                    first < 0.4 && last > 0.8,
                    "the held force ramp drives it once learned: {amounts:?}"
                );
                let dev = crate::expressive::DIRECT_DEVICE;
                let r = t.input.expr.engine.ranges(dev).unwrap();
                assert!(proven(&r.hold_force), "{r:?}");
                assert!(!proven(&r.hit_force) && !proven(&r.hit_area) && !proven(&r.hold_area));
                assert!(t.r.m.ui.touch_fell_back, "velocity still by position");
            }
        }
        let c = change(&dry, &wet);
        assert!(c > 0.05, "{mode:?}: the effect is heard ({c})");
        assert!(t.r.m.ui.fx.held.is_empty(), "let go with the finger");
        t.r.run(0.01);
        assert!(state(&mut t.r).engaged.is_empty());
    }
}

fn feed(h: &mut Hands, events: &[Event]) {
    let v = h.view();
    for a in h.input.handle(events, &h.layout, &v) {
        h.r.act(a);
    }
}

fn button(pos: Pos2, pressed: bool) -> Event {
    Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    }
}

fn mouse_render(engage: bool) -> (Vec<f32>, Hands) {
    let mut h = Hands::with(fx_rig(), [1280.0, 800.0]);
    playing_pad_fx(&mut h.r);
    let rect = h.layout.pad_rect(FX);
    let low = Pos2::new(rect.center().x, rect.bottom() - 1.0);
    let high = Pos2::new(rect.center().x, rect.top() + 1.0);
    let mut out = Vec::new();
    if engage {
        feed(&mut h, &[Event::PointerMoved(low), button(low, true)]);
        let a = h.r.m.ui.fx.amount[FX];
        assert!((AMOUNT_FLOOR..AMOUNT_FLOOR + 0.05).contains(&a), "low: {a}");
    }
    out.extend(h.r.run(0.1));
    if engage {
        h.input.tick(h.r.now);
        feed(&mut h, &[Event::PointerMoved(high)]);
        let a = h.r.m.ui.fx.amount[FX];
        assert!(a > 0.95, "dragged up: {a}");
    }
    out.extend(h.r.run(0.7));
    if engage {
        feed(&mut h, &[button(high, false)]);
    }
    (out, h)
}

#[test]
fn a_mouse_click_engages_low_on_the_pad_and_a_drag_up_raises_the_amount() {
    let (dry, _) = mouse_render(false);
    let (wet, h) = mouse_render(true);
    assert!(change(&dry, &wet) > 0.05);
    assert!(h.r.m.ui.fx.held.is_empty());
}

#[test]
fn a_key_engages_the_effect_at_full_amount() {
    let render = |engage: bool| {
        let mut h = Hands::with(fx_rig(), [1280.0, 800.0]);
        playing_pad_fx(&mut h.r);
        let key = |pressed| Event::Key {
            key: Key::C,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: Modifiers::NONE,
        };
        if engage {
            feed(&mut h, &[key(true)]);
            assert_eq!(h.r.m.ui.fx.amount[FX], 1.0);
        }
        let out = h.r.run(0.8);
        if engage {
            feed(&mut h, &[key(false)]);
        }
        out
    };
    assert!(change(&render(false), &render(true)) > 0.05);
}

#[test]
fn b1_latches_the_pad_touched_last_and_b1_again_lets_only_that_one_go() {
    let mut dry = fx_rig();
    playing_pad_fx(&mut dry);
    let mut r = fx_rig();
    playing_pad_fx(&mut r);
    r.tap("b1");
    assert!(r.status().contains("Tap a pad first"), "{}", r.status());
    r.act(PanelAction::Pressure {
        pad: FX,
        pressure: 0.5,
    });
    r.hit(FX, 100);
    assert_eq!(r.view().pads[FX].level, None, "let go: off");
    assert_eq!(r.tab(0), "LATCH");
    r.tap("b1");
    assert_eq!(r.m.ui.fx.latched.get(&FX), Some(&amount(0.5)));
    assert_eq!(r.tab(0), "UNLATCH");
    assert_eq!(r.view().pads[FX].level, Some(amount(0.5) as f32));
    assert!(
        r.status().contains("Flanger latched at 60%"),
        "{}",
        r.status()
    );
    assert!(r.view().coach.unwrap().contains("Flanger 60%"));
    assert!(
        change(&dry.run(0.8), &r.run(0.8)) > 0.05,
        "heard after release"
    );
    assert_eq!(state(&mut r).latched, vec![FX]);

    let c = r.pad_down(9, 100);
    r.tap("b1");
    r.pad_up(9, c);
    r.run(0.01);
    assert_eq!(state(&mut r).latched, vec![FX, 9], "held, then B1");
    r.hit(FX, 100);
    r.run(0.01);
    assert_eq!(
        state(&mut r).latched,
        vec![FX, 9],
        "a tap on a latched pad only selects it"
    );
    r.tap("b1");
    r.run(0.01);
    assert_eq!(state(&mut r).latched, vec![9], "only the selected one goes");
    assert!(r.status().contains("Flanger unlatched"), "{}", r.status());
    r.tap("sample");
    r.run(0.01);
    assert_eq!(
        state(&mut r).latched,
        vec![9],
        "latched effects stay on across pages"
    );
    r.healthy();
}

#[test]
fn a_fifth_effect_bypasses_the_first_until_it_is_let_go() {
    let mut r = fx_rig();
    playing_pad_fx(&mut r);
    for pad in [0, 3, 5, 9] {
        r.hit(pad, 100);
        r.tap("b1");
    }
    r.run(0.01);
    assert_eq!(state(&mut r).active, vec![0, 3, 5, 9]);
    let c = r.pad_down(12, 100);
    r.run(0.01);
    assert_eq!(
        state(&mut r).active,
        vec![3, 5, 9, 12],
        "the first engaged is bypassed"
    );
    assert!(r.view().pads[0].muted, "and shown bypassed");
    let line = r.view().coach.unwrap();
    assert!(
        line.contains(&format!("Half Speed {:.0}% bypassed", AMOUNT_FLOOR * 100.0)),
        "{line}"
    );
    r.pad_up(12, c);
    r.run(0.01);
    assert_eq!(state(&mut r).active, vec![0, 3, 5, 9], "it comes back");
    assert!(!r.view().pads[0].muted);
}

#[test]
fn pad_fx_says_to_press_play_first() {
    let mut r = fx_rig();
    r.tap("padfx");
    let line = r.view().coach.unwrap();
    assert!(
        line.starts_with("PLAY first - effects act on what is playing"),
        "{line}"
    );
    r.tap("play");
    r.run(0.05);
    assert_eq!(
        r.view().coach.unwrap(),
        "Hold a pad for its effect; B1 keeps it on"
    );
    r.shift_tap("padfx");
    r.tap("stop");
    r.run(0.05);
    assert!(
        r.view()
            .coach
            .unwrap()
            .starts_with("PLAY first - Flex Beat")
    );
}

fn knob_tail(chosen: &[usize], hit: usize) -> f32 {
    let mut r = fx_rig();
    r.shift_tap("knobfx");
    for &p in chosen {
        r.hit(p, 100);
    }
    r.tap("sample");
    r.tap("knobfx");
    r.turn("k3", 40);
    r.run(0.6);
    r.hit(hit, 127);
    r.run(0.25);
    peak(&r.run(0.5))
}

#[test]
fn knob_fx_changes_only_the_pads_chosen_for_it() {
    let dry = knob_tail(&[], 1);
    let wet = knob_tail(&[1], 1);
    assert!(wet > dry * 1.5 + 0.001, "delay tail on pad 2: {dry} {wet}");
    let other = knob_tail(&[1], 0);
    let other_dry = knob_tail(&[], 0);
    assert!((other - other_dry).abs() < 1e-6, "pad 1 is not chosen");
}

#[test]
fn knob_fx_with_no_pads_chosen_says_so() {
    let mut r = fx_rig();
    r.tap("knobfx");
    assert!(
        r.status().contains("no pads go through it"),
        "{}",
        r.status()
    );
    r.tap("knobfx");
    r.shift_tap("knobfx");
    assert!(
        r.view()
            .coach
            .unwrap()
            .starts_with("Turn to choose the effect")
    );
    r.tap("b2");
    r.tap("sample");
    r.tap("knobfx");
    assert!(r.status().contains("K1-K3 change it"), "{}", r.status());
}

#[test]
fn a_project_with_the_old_global_latch_keeps_it_on_file_and_presses_do_not_stick() {
    let dir = super::scratch("padfx-latch");
    let mut r = Rig::project(&dir, true);
    r.m.session.fx.pad_fx.latch = true;
    r.m.session.dirty = true;
    r.m.closing();
    let mut r = Rig::project(&dir, true);
    assert!(r.m.session.fx.pad_fx.latch);
    r.run(0.1);
    r.tap("padfx");
    r.hit(FX, 100);
    r.run(0.01);
    assert!(
        state(&mut r).engaged.is_empty(),
        "a press and release does not stick"
    );
    r.m.session.dirty = true;
    r.m.closing();
    let (again, _) = Session::open(&dir).unwrap();
    assert!(again.fx.pad_fx.latch, "the file keeps its flag");
    std::fs::remove_dir_all(&dir).unwrap();
}
