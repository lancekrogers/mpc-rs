use std::sync::Arc;

use mpc_audio::{COMMAND_CAPACITY, Command, MAX_BLOCK, NullBackend, engine_pair, write_converted};
use mpc_core::BLOCK;
use mpc_core::{Kit, PadParams, Player, Sample};

const SR: u32 = 48_000;

fn impulse_kit() -> Kit {
    let mut imp = vec![0.0; 32];
    imp[0] = 1.0;
    let mut kit = Kit {
        samples: vec![
            Arc::new(Sample::mono(SR, imp)),
            Arc::new(Sample::mono(SR, vec![0.5; 10_000])),
        ],
        sample_names: vec!["imp".into(), "flat".into()],
        ..Kit::default()
    };
    kit.pads[0] = PadParams {
        sample: Some(0),
        ..PadParams::default()
    };
    kit.pads[1] = PadParams {
        sample: Some(1),
        pan: 50.0,
        ..PadParams::default()
    };
    kit
}

#[test]
fn a_queued_hit_sounds_at_the_start_of_the_next_block() {
    let (mut ctl, mut null) = NullBackend::new(Player::from_kit(impulse_kit(), SR), 2);
    assert!(null.pull(64).iter().all(|&x| x == 0.0));
    assert!(ctl.hit(0, 127));
    let out = null.pull(BLOCK - 64);
    assert!(out.iter().all(|&x| x == 0.0), "not inside a started block");
    let out = null.pull(64);
    assert!((out[0] - 1.0).abs() < 1e-6 && (out[1] - 1.0).abs() < 1e-6);
    assert!(out[2..].iter().all(|&x| x == 0.0));
    assert_eq!(ctl.status().callbacks(), 3);
    assert_eq!(ctl.status().frames(), BLOCK as u64 + 64);
    assert_eq!(ctl.status().last_callback_frames(), 64);
}

#[test]
fn odd_device_buffers_hear_what_whole_blocks_render() {
    let sizes = [333, 700, 1, 255, 300, 64, 512, 97];
    let hit = |ctl: &mut mpc_audio::Controller, call: usize| match call % 3 {
        0 => ctl.hit(call % 2, 60 + call as u8),
        1 => ctl.release(1),
        _ => ctl.send(Command::StopAll),
    };
    let (mut ctl, mut null) = NullBackend::new(Player::from_kit(impulse_kit(), SR), 2);
    let mut got = Vec::new();
    let mut applied_at = Vec::new();
    for (call, size) in sizes.iter().cycle().take(40).enumerate() {
        hit(&mut ctl, call);
        applied_at.push((got.len() / 2).div_ceil(BLOCK));
        got.extend(null.pull(*size));
    }
    let (mut ctl, mut null) = NullBackend::new(Player::from_kit(impulse_kit(), SR), 2);
    let mut want = Vec::new();
    let mut call = 0;
    for block in 0..(got.len() / 2).div_ceil(BLOCK) {
        while call < applied_at.len() && applied_at[call] == block {
            hit(&mut ctl, call);
            call += 1;
        }
        want.extend(null.pull(BLOCK));
    }
    want.truncate(got.len());
    assert!(got.iter().any(|&x| x != 0.0));
    assert!(got == want, "commands apply at the next 256-frame block");
}

#[test]
fn interleaves_for_one_two_and_six_channels() {
    for channels in [1usize, 2, 6] {
        let (mut ctl, mut null) = NullBackend::new(Player::from_kit(impulse_kit(), SR), channels);
        ctl.hit(1, 127);
        let out = null.pull(16);
        assert_eq!(out.len(), 16 * channels);
        let frame = &out[4 * channels..5 * channels];
        match channels {
            1 => assert!((frame[0] - 0.5 * 0.5 * std::f32::consts::SQRT_2).abs() < 1e-6),
            _ => {
                assert!(frame[0].abs() < 1e-6, "hard right pan leaves left silent");
                assert!((frame[1] - 0.5 * std::f32::consts::SQRT_2).abs() < 1e-6);
                assert!(frame[2..].iter().all(|&x| x == 0.0));
            }
        }
    }
}

#[test]
fn voice_count_and_stop_all_reach_the_status() {
    let (mut ctl, mut null) = NullBackend::new(Player::from_kit(impulse_kit(), SR), 2);
    ctl.hit(1, 100);
    ctl.hit(1, 100);
    null.pull(32);
    assert_eq!(ctl.status().active_voices(), 2);
    ctl.send(Command::StopAll);
    null.pull(BLOCK);
    assert_eq!(ctl.status().active_voices(), 0);
}

#[test]
fn a_full_queue_drops_and_counts() {
    let (mut ctl, _engine) = engine_pair(Player::from_kit(impulse_kit(), SR));
    for _ in 0..COMMAND_CAPACITY {
        assert!(ctl.hit(0, 100));
    }
    assert!(!ctl.hit(0, 100));
    assert_eq!(ctl.status().dropped_commands(), 1);
}

#[test]
fn device_buffers_larger_than_a_block_render_in_chunks() {
    let (mut ctl, mut engine) = engine_pair(Player::from_kit(impulse_kit(), SR));
    ctl.hit(1, 127);
    let frames = MAX_BLOCK * 2 + 100;
    let mut out = vec![0.0f32; frames * 2];
    engine.process(&mut out, 2);
    assert!(out.chunks(2).take(10_000.min(frames)).all(|f| f[1] > 0.0));

    let (mut ctl, mut engine) = engine_pair(Player::from_kit(impulse_kit(), SR));
    ctl.hit(1, 127);
    let mut scratch = vec![0.0f32; 64 * 2];
    let mut data = vec![0i16; 300 * 2];
    write_converted(&mut engine, &mut scratch, &mut data, 2);
    assert!(data.chunks(2).all(|f| f[0] == 0 && f[1] > 20_000));
    assert_eq!(ctl.status().frames(), 300);
    assert_eq!(
        ctl.status().callbacks(),
        1,
        "one device callback, however it is chunked"
    );
    assert_eq!(ctl.status().last_callback_frames(), 300);
}
