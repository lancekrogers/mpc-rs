use std::sync::Arc;

use mpc_core::params::{pan_gains, velocity_gain};
use mpc_core::{Event, Kit, MAX_VOICES, Mixer, PadParams, Sample, render_offline};

const SR: u32 = 48_000;

fn kit_of(samples: Vec<Sample>, pads: &[(usize, PadParams)]) -> Kit {
    let mut kit = Kit {
        name: "test".into(),
        sample_names: (0..samples.len()).map(|i| format!("s{i}")).collect(),
        samples: samples.into_iter().map(Arc::new).collect(),
        ..Kit::default()
    };
    for (pad, p) in pads {
        kit.pads[*pad] = p.clone();
    }
    kit
}

fn pad(sample: usize) -> PadParams {
    PadParams {
        sample: Some(sample),
        ..PadParams::default()
    }
}

fn hit(frame: usize, pad: usize, velocity: u8) -> Event {
    Event::Hit {
        frame,
        pad,
        velocity,
    }
}

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() < 1e-5
}

fn nonzero(buf: &[f32]) -> usize {
    buf.iter().filter(|x| x.abs() > 1e-9).count()
}

#[test]
fn impulses_land_on_their_hit_frames() {
    let mut imp = vec![0.0; 64];
    imp[0] = 1.0;
    let kit = kit_of(vec![Sample::mono(SR, imp)], &[(0, pad(0)), (1, pad(0))]);
    let mut m = Mixer::new(kit, SR);
    let (l, r) = render_offline(&mut m, &[hit(10, 0, 127), hit(30, 1, 127)], 100);
    for (i, (&a, &b)) in l.iter().zip(&r).enumerate() {
        let want = if i == 10 || i == 30 { 1.0 } else { 0.0 };
        assert!(close(a, want) && close(b, want), "frame {i}: {a} {b}");
    }
}

#[test]
fn overlapping_hits_sum_and_peak_where_they_overlap() {
    let kit = kit_of(
        vec![Sample::mono(SR, vec![0.5; 50])],
        &[(0, pad(0)), (5, pad(0))],
    );
    let mut m = Mixer::new(kit, SR);
    let (l, _) = render_offline(&mut m, &[hit(0, 0, 127), hit(20, 5, 127)], 100);
    assert!(l[..20].iter().all(|&x| close(x, 0.5)));
    assert!(l[20..50].iter().all(|&x| close(x, 1.0)));
    assert!(l[50..70].iter().all(|&x| close(x, 0.5)));
    assert!(l[70..].iter().all(|&x| x == 0.0));
    let peak = l.iter().cloned().fold(0.0f32, f32::max);
    let first_peak = l.iter().position(|&x| close(x, peak)).unwrap();
    assert!(close(peak, 1.0));
    assert_eq!(first_peak, 20);
}

#[test]
fn velocity_scales_level_by_the_square_law() {
    let kit = kit_of(vec![Sample::mono(SR, vec![1.0; 16])], &[(0, pad(0))]);
    let level = |vel: u8| {
        let mut m = Mixer::new(kit.clone(), SR);
        render_offline(&mut m, &[hit(0, 0, vel)], 8).0[4]
    };
    assert!(close(level(127), 1.0));
    assert!(close(level(64), (64.0f32 / 127.0).powi(2)));
    assert!(close(
        level(64) / level(127),
        velocity_gain(64.0, 127.0) as f32
    ));
    assert!(level(1) < level(32) && level(32) < level(64) && level(64) < level(100));
}

#[test]
fn pan_is_equal_power_with_unity_centre() {
    let (l, r) = pan_gains(0.0);
    assert!(close(l as f32, 1.0) && close(r as f32, 1.0));
    let mut p = pad(0);
    p.pan = 50.0;
    let kit = kit_of(vec![Sample::mono(SR, vec![0.5; 16])], &[(0, p)]);
    let mut m = Mixer::new(kit, SR);
    let (l, r) = render_offline(&mut m, &[hit(0, 0, 127)], 8);
    assert!(l[2].abs() < 1e-6);
    assert!(close(r[2], 0.5 * std::f32::consts::SQRT_2));
}

#[test]
fn a_44k_sample_lasts_its_duration_at_48k() {
    let kit = kit_of(vec![Sample::mono(44_100, vec![0.25; 4410])], &[(0, pad(0))]);
    let mut m = Mixer::new(kit, SR);
    let (l, _) = render_offline(&mut m, &[hit(0, 0, 127)], 6000);
    let n = nonzero(&l);
    assert!((4800..=4801).contains(&n), "{n} frames");
    assert!(close(l[2000], 0.25));
}

#[test]
fn semitones_change_duration() {
    let mut up = pad(0);
    up.semi = 12.0;
    let mut down = pad(0);
    down.semi = -12.0;
    let kit = kit_of(
        vec![Sample::mono(SR, vec![0.25; 1000])],
        &[(0, up), (1, down)],
    );
    let mut m = Mixer::new(kit.clone(), SR);
    assert_eq!(
        nonzero(&render_offline(&mut m, &[hit(0, 0, 127)], 3000).0),
        500
    );
    let mut m = Mixer::new(kit, SR);
    assert_eq!(
        nonzero(&render_offline(&mut m, &[hit(0, 1, 127)], 3000).0),
        2000
    );
}

#[test]
fn end_and_reverse_select_and_flip_the_region() {
    let ramp: Vec<f32> = (0..100).map(|i| i as f32 / 100.0).collect();
    let mut half = pad(0);
    half.end = 0.5;
    let mut rev = pad(0);
    rev.reverse = true;
    let kit = kit_of(vec![Sample::mono(SR, ramp)], &[(0, half), (1, rev)]);
    let mut m = Mixer::new(kit.clone(), SR);
    let (l, _) = render_offline(&mut m, &[hit(0, 0, 127)], 200);
    assert!(close(l[49], 0.49));
    assert!(l[50..].iter().all(|&x| x == 0.0));
    let mut m = Mixer::new(kit, SR);
    let (l, _) = render_offline(&mut m, &[hit(0, 1, 127)], 200);
    assert!(close(l[0], 0.99));
    assert!(close(l[98], 0.01));
    assert!(l[100..].iter().all(|&x| x == 0.0));
}

#[test]
fn the_oldest_voice_is_stolen_at_the_limit() {
    let kit = kit_of(
        vec![Sample::mono(SR, vec![0.01; 10_000])],
        &[(0, pad(0)), (1, pad(0))],
    );
    let mut m = Mixer::new(kit, SR);
    for _ in 0..MAX_VOICES {
        assert!(m.trigger(0, 100));
    }
    assert_eq!(m.active_voices(), MAX_VOICES);
    assert!(m.trigger(1, 100));
    assert_eq!(m.active_voices(), MAX_VOICES);
    assert!(m.pads_sounding()[1]);
}

#[test]
fn block_size_does_not_change_the_output() {
    let noise: Vec<f32> = (0..3000u32)
        .map(|i| ((i * 7919 % 2003) as f32 / 1001.5) - 1.0)
        .collect();
    let mut p = pad(0);
    p.semi = 3.3;
    p.pan = -20.0;
    let kit = kit_of(vec![Sample::mono(44_100, noise)], &[(0, p), (1, pad(0))]);
    let render = |block: usize| {
        let mut m = Mixer::new(kit.clone(), SR);
        m.trigger(0, 90);
        m.trigger(1, 127);
        let (mut l, mut r) = (vec![0.0; 4096], vec![0.0; 4096]);
        for (cl, cr) in l.chunks_mut(block).zip(r.chunks_mut(block)) {
            m.render(cl, cr);
        }
        (l, r)
    };
    let one = render(4096);
    assert!(nonzero(&one.0) > 3000);
    assert_eq!(one, render(64));
    assert_eq!(one, render(17));
}

#[test]
fn silent_and_empty_pads() {
    let mut mute = pad(0);
    mute.volume_db = f64::NEG_INFINITY;
    let kit = kit_of(vec![Sample::mono(SR, vec![1.0; 10])], &[(0, mute)]);
    let mut m = Mixer::new(kit, SR);
    assert!(!m.trigger(3, 127), "empty pad");
    assert!(!m.trigger(99, 127), "out of range");
    let (l, _) = render_offline(&mut m, &[hit(0, 0, 127)], 20);
    assert_eq!(nonzero(&l), 0);
}
