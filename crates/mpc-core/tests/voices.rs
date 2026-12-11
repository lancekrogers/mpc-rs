use std::sync::Arc;

use mpc_core::{Event, Kit, MAX_VOICES, Mixer, PadParams, Sample, render_offline};

const SR: u32 = 48_000;
/// 3 ms at 48 kHz.
const FADE: usize = 144;

fn kit_of(samples: Vec<Sample>, pads: &[(usize, PadParams)]) -> Kit {
    let mut kit = Kit {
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

fn flat(level: f32) -> Sample {
    Sample::mono(SR, vec![level; 48_000])
}

fn hit(frame: usize, pad: usize) -> Event {
    Event::Hit {
        frame,
        pad,
        velocity: 127,
    }
}

fn run(m: &mut Mixer, frames: usize) {
    let (mut l, mut r) = (vec![0.0; frames], vec![0.0; frames]);
    m.render(&mut l, &mut r);
}

#[test]
fn mono_retrigger_leaves_one_voice_poly_keeps_both() {
    let mono = PadParams {
        mono: true,
        ..pad(0)
    };
    let mut m = Mixer::new(kit_of(vec![flat(0.1)], &[(0, mono), (1, pad(0))]), SR);
    m.trigger(0, 100);
    run(&mut m, 100);
    m.trigger(0, 100);
    assert_eq!(m.active_voices(), 1);
    run(&mut m, FADE + 1);
    assert_eq!(m.active_voices(), 1);
    m.trigger(1, 100);
    m.trigger(1, 100);
    assert_eq!(m.active_voices(), 3);
}

#[test]
fn a_mute_group_hit_silences_the_other_pad_within_the_fade() {
    let left = PadParams {
        mute_group: 1,
        pan: -50.0,
        ..pad(0)
    };
    let right = PadParams {
        mute_group: 1,
        pan: 50.0,
        ..pad(0)
    };
    let other_group = PadParams {
        mute_group: 2,
        pan: -50.0,
        volume_db: -20.0,
        ..pad(0)
    };
    let kit = kit_of(vec![flat(0.25)], &[(0, left), (1, right), (2, other_group)]);
    let mut m = Mixer::new(kit, SR);
    let (l, r) = render_offline(&mut m, &[hit(0, 0), hit(1000, 1)], 2000);
    assert!(l[999] > 0.3);
    assert!(
        l[1000 + FADE / 2] > 0.05 && l[1000 + FADE / 2] < 0.3,
        "fading"
    );
    assert!(
        l[1000 + FADE..].iter().all(|&x| x.abs() < 1e-9),
        "cut after the fade"
    );
    assert!(r[1500] > 0.3);

    let mut m = Mixer::new(
        kit_of(
            vec![flat(0.25)],
            &[
                (
                    0,
                    PadParams {
                        mute_group: 1,
                        ..pad(0)
                    },
                ),
                (
                    2,
                    PadParams {
                        mute_group: 2,
                        ..pad(0)
                    },
                ),
            ],
        ),
        SR,
    );
    m.trigger(0, 127);
    m.trigger(2, 127);
    assert_eq!(m.active_voices(), 2, "different groups do not choke");
}

#[test]
fn sixty_four_triggers_keep_thirty_two_voices_and_the_output_bounded() {
    let loud = PadParams {
        volume_db: 6.0,
        ..pad(0)
    };
    let mut m = Mixer::new(kit_of(vec![flat(0.9)], &[(0, loud)]), SR);
    let (mut l, mut r) = (vec![0.0; 64], vec![0.0; 64]);
    for _ in 0..64 {
        m.trigger(0, 127);
        m.render(&mut l, &mut r);
        assert!(l.iter().chain(&r).all(|x| x.is_finite() && x.abs() <= 4.0));
    }
    assert_eq!(m.active_voices(), MAX_VOICES);
    let (l, r) = render_offline(&mut m, &[], 4096);
    assert!(l.iter().chain(&r).all(|x| x.is_finite() && x.abs() <= 1.0));
}

#[test]
fn nan_in_a_sample_comes_out_as_silence() {
    let mut data = vec![0.5f32; 1000];
    data[10] = f32::NAN;
    let mut m = Mixer::new(kit_of(vec![Sample::mono(SR, data)], &[(0, pad(0))]), SR);
    let (l, r) = render_offline(&mut m, &[hit(0, 0)], 400);
    assert!(l.iter().chain(&r).all(|x| x.is_finite()));
    assert!(l[100] > 0.4);
}

#[test]
fn pad_link_plays_the_linked_pad_once_without_chaining() {
    let a = PadParams {
        pad_link: 3,
        ..pad(0)
    };
    let b = PadParams {
        pad_link: 4,
        ..pad(0)
    };
    let kit = kit_of(vec![flat(0.1)], &[(0, a), (2, b), (3, pad(0))]);
    let mut m = Mixer::new(kit, SR);
    m.trigger(0, 100);
    let sounding = m.pads_sounding();
    assert!(sounding[0] && sounding[2]);
    assert!(!sounding[3], "links do not chain");
}

#[test]
fn muting_a_pad_fades_its_voices_and_stops_new_hits() {
    let mut m = Mixer::new(kit_of(vec![flat(0.2)], &[(0, pad(0))]), SR);
    m.trigger(0, 127);
    run(&mut m, 10);
    m.set_pad(
        0,
        PadParams {
            mute: true,
            ..pad(0)
        },
    );
    assert_eq!(m.active_voices(), 0);
    assert!(!m.trigger(0, 127));
    let (l, _) = render_offline(&mut m, &[], FADE + 10);
    assert!(l[0] > 0.0 && l[FADE..].iter().all(|&x| x == 0.0));
}

#[test]
fn release_ends_note_on_voices_and_leaves_one_shots() {
    let held = PadParams {
        note_on: true,
        ..pad(0)
    };
    let mut m = Mixer::new(kit_of(vec![flat(0.2)], &[(0, held), (1, pad(0))]), SR);
    let events = [
        hit(0, 0),
        hit(0, 1),
        Event::Release { frame: 500, pad: 0 },
        Event::Release { frame: 500, pad: 1 },
    ];
    let (l, _) = render_offline(&mut m, &events, 1000);
    assert!((l[400] - 0.4).abs() < 1e-3);
    assert!((l[900] - 0.2).abs() < 1e-3, "only the one-shot is left");
}

#[test]
fn kit_and_main_volume_scale_the_output() {
    let kit = kit_of(vec![flat(0.5)], &[(0, pad(0))]);
    let level = |kit_db: f64, main: f64| {
        let mut m = Mixer::new(kit.clone(), SR);
        m.set_kit_volume_db(kit_db);
        m.set_main_volume(main);
        let (l, _) = render_offline(&mut m, &[hit(0, 0)], 1024);
        l[1000]
    };
    assert!((level(0.0, 1.0) - 0.5).abs() < 1e-6);
    assert!((level(-6.0, 1.0) - 0.5 * 10f32.powf(-6.0 / 20.0)).abs() < 1e-6);
    assert!(
        (level(0.0, 0.5) - 0.125).abs() < 1e-6,
        "main volume is squared"
    );
    assert_eq!(level(f64::NEG_INFINITY, 1.0), 0.0);
}

#[test]
fn stop_all_fades_every_voice() {
    let mut m = Mixer::new(kit_of(vec![flat(0.2)], &[(0, pad(0))]), SR);
    m.trigger(0, 127);
    m.trigger(0, 127);
    run(&mut m, 10);
    m.stop_all();
    assert_eq!(m.active_voices(), 0);
    let (l, _) = render_offline(&mut m, &[], FADE + 10);
    assert!(l[0] > 0.0 && l[FADE..].iter().all(|&x| x == 0.0));
}
