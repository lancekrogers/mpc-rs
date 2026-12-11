//! Effects through the engine: commands and a Knob FX swap land at the same 256-frame block
//! boundary, and sound the same, as changing the effects in place between whole blocks.

use std::sync::Arc;

use mpc_audio::{Command, Controller, NullBackend};
use mpc_core::fx::FxCommand;
use mpc_core::fx::knob::KnobFx;
use mpc_core::fx::settings::FxSettings;
use mpc_core::{BLOCK, Kit, PAD_COUNT, PadParams, Player, Sample};

const RATE: u32 = 48_000;

fn player() -> Player {
    let noise: Vec<f32> = (0..30_000u32)
        .map(|i| ((i * 7919 % 2003) as f32 / 1001.5) - 1.0)
        .collect();
    let mut kit = Kit {
        samples: vec![Arc::new(Sample::mono(44_100, noise))],
        sample_names: vec!["n".into()],
        ..Kit::default()
    };
    for pad in kit.pads.iter_mut().take(4) {
        *pad = PadParams {
            sample: Some(0),
            ..PadParams::default()
        };
    }
    let mut p = Player::from_kit(kit, RATE);
    let mut s = FxSettings::default();
    s.knob_fx.on = true;
    s.knob_fx.pads = [true; PAD_COUNT];
    s.compressor.bypass = false;
    p.mixer_mut().install_fx().apply_settings(&s);
    p
}

enum Step {
    Hit(usize),
    Fx(FxCommand),
    Knob(&'static str),
}

fn steps() -> Vec<Step> {
    vec![
        Step::Hit(0),
        Step::Hit(1),
        Step::Knob("Reverb Large"),
        Step::Fx(FxCommand::KnobFxParam {
            index: 1,
            value: 0.8,
        }),
        Step::Hit(2),
        Step::Fx(FxCommand::KnobFxPad {
            pad: 2,
            on: Some(false),
        }),
        Step::Knob("Tape Delay"),
        Step::Hit(3),
        Step::Fx(FxCommand::KnobFxBypass(true)),
        Step::Hit(0),
        Step::Fx(FxCommand::KnobFxBypass(false)),
        Step::Fx(FxCommand::KnobFxOn(false)),
        Step::Knob("Pumper"),
        Step::Hit(1),
        Step::Fx(FxCommand::KnobFxOn(true)),
        Step::Knob("Flanger"),
        Step::Fx(FxCommand::KnobFxOn(false)),
        Step::Fx(FxCommand::KnobFxOn(true)),
        Step::Hit(2),
    ]
}

/// Sends as the app does: the effect settings mirrored, a new Knob FX built from them.
fn send(ctl: &mut Controller, mirror: &mut FxSettings, step: &Step) {
    match step {
        Step::Hit(pad) => ctl.hit(*pad, 110),
        Step::Fx(c) => {
            mirror.apply(c);
            ctl.send(Command::Fx(*c))
        }
        Step::Knob(name) => {
            assert!(mirror.set_knob_type(name));
            let k = KnobFx::loaded(RATE as f64, name, mirror.knob_fx.on, mirror.knob_fx.bypass)
                .unwrap();
            ctl.send(Command::KnobFx(Box::new(k)))
        }
    };
}

fn apply(p: &mut Player, step: &Step) {
    match step {
        Step::Hit(pad) => p.hit(*pad, 110),
        Step::Fx(c) => p.mixer_mut().fx_mut().unwrap().apply(*c),
        Step::Knob(name) => assert!(p.mixer_mut().fx_mut().unwrap().load_knob_fx(name)),
    }
}

#[test]
fn a_knob_fx_swap_and_effect_commands_match_changes_in_place_at_the_block() {
    let steps = steps();
    let sizes = [333, 700, 1, 255, 300, 64, 512, 97, 1000];
    let start = player();
    let mut mirror = start.mixer().fx().unwrap().settings();
    let (mut ctl, mut null) = NullBackend::new(start, 2);
    let mut got = Vec::new();
    let mut at = Vec::new();
    for (i, step) in steps.iter().enumerate() {
        send(&mut ctl, &mut mirror, step);
        at.push((got.len() / 2).div_ceil(BLOCK));
        got.extend(null.pull(sizes[i % sizes.len()]));
        ctl.collect_trash();
    }
    got.extend(null.pull(20_000));
    assert_eq!(ctl.status().leaked(), 0);

    let mut p = player();
    let (mut l, mut r) = ([0.0f32; BLOCK], [0.0f32; BLOCK]);
    let mut want = Vec::new();
    let mut next = 0;
    for block in 0..(got.len() / 2).div_ceil(BLOCK) {
        while next < steps.len() && at[next] == block {
            apply(&mut p, &steps[next]);
            next += 1;
        }
        p.render(&mut l, &mut r);
        want.extend(l.iter().zip(&r).flat_map(|(a, b)| [*a, *b]));
    }
    want.truncate(got.len());
    assert_eq!(mirror, p.mixer().fx().unwrap().settings());
    assert!(got.iter().any(|&x| x != 0.0));
    let first = got.iter().zip(&want).position(|(a, b)| a != b);
    assert_eq!(first, None, "first difference at sample {first:?}");
}

#[test]
fn a_swap_with_no_effects_installed_comes_straight_back() {
    let (mut ctl, mut null) = NullBackend::new(Player::from_kit(Kit::default(), RATE), 2);
    let k = KnobFx::loaded(RATE as f64, "Delay", true, false).unwrap();
    ctl.send(Command::KnobFx(Box::new(k)));
    ctl.send(Command::Fx(FxCommand::KnobFxOn(true)));
    null.pull(BLOCK);
    assert_eq!(ctl.status().leaked(), 0);
    ctl.collect_trash();
}
