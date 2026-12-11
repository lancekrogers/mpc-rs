//! Chop points, Full Level and 16 Levels reach the mixer through the engine: from the project
//! the player is built with, and from commands when they change.

use std::sync::Arc;

use mpc_audio::{Command, NullBackend};
use mpc_core::levels::{SixteenLevels, SixteenType};
use mpc_core::project::Project;
use mpc_core::{Kit, PadParams, Player, Sample};

const RATE: u32 = 44_100;
const FRAMES: usize = 4000;

fn kit() -> Kit {
    let mut kit = Kit {
        samples: vec![Arc::new(Sample::mono(RATE, vec![0.5; FRAMES]))],
        sample_names: vec!["dc".into()],
        ..Kit::default()
    };
    for pad in kit.pads.iter_mut().take(2) {
        *pad = PadParams {
            sample: Some(0),
            vel_sens: 127.0,
            ..PadParams::default()
        };
    }
    kit
}

fn engine(setup: impl FnOnce(&mut Project)) -> (mpc_audio::Controller, NullBackend) {
    engine_from(Project::new("t"), setup)
}

fn engine_from(
    mut p: Project,
    setup: impl FnOnce(&mut Project),
) -> (mpc_audio::Controller, NullBackend) {
    setup(&mut p);
    NullBackend::new(Player::new(kit(), &p, RATE), 1)
}

fn sounding(out: &[f32]) -> usize {
    out.iter().filter(|v| v.abs() > 1e-4).count()
}

#[test]
fn a_projects_chop_points_play_as_slices() {
    let (mut ctl, mut null) = engine(|p| p.pads[0].chop.points = vec![0.0, 0.25, 0.5, 0.75]);
    ctl.send(Command::HitSlice {
        pad: 0,
        velocity: 127,
        slice: Some(3),
    });
    let n = sounding(&null.pull(6144));
    assert!(n.abs_diff(FRAMES / 4) <= 2, "slice 4 sounds {n} frames");
    ctl.hit(0, 127);
    let n = sounding(&null.pull(6144));
    assert!(n.abs_diff(FRAMES) <= 2, "the whole pad sounds {n} frames");
}

#[test]
fn changed_chop_points_reach_the_mixer() {
    let (mut ctl, mut null) = engine(|_| {});
    ctl.send(Command::slices(0, &[0.0, 0.5]));
    ctl.send(Command::HitSlice {
        pad: 0,
        velocity: 127,
        slice: Some(1),
    });
    let n = sounding(&null.pull(6144));
    assert!(
        n.abs_diff(FRAMES / 2) <= 2,
        "slice 2 of 2 sounds {n} frames"
    );
}

#[test]
fn full_level_and_sixteen_levels_load_with_the_project_and_change_by_command() {
    let p = Project::from_json(r#"{"version": 3, "fullLevel": true}"#).unwrap();
    let (mut ctl, mut null) = engine_from(p, |_| {});
    ctl.hit(0, 20);
    let out = null.pull(512);
    assert!(
        (out[300] - 0.5).abs() < 1e-3,
        "Full Level plays at 127: {}",
        out[300]
    );

    ctl.send(Command::StopAll);
    null.pull(8192);
    ctl.send(Command::Levels {
        full: false,
        sixteen: SixteenLevels {
            on: true,
            kind: SixteenType::Velocity,
            pad: 0,
        },
    });
    ctl.hit(1, 127);
    let out = null.pull(512);
    let want = 0.5 * (16.0f32 / 127.0).powi(2);
    assert!(
        (out[300] - want).abs() < 1e-3,
        "pad 2 plays pad 1 at the 16 Levels velocity: {} want {want}",
        out[300]
    );
}
