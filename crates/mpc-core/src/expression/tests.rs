use super::*;
use crate::midi::{Channel, Held, MidiEvent, MidiMap};

const DEV: u64 = 7;

fn key(id: u64) -> ContactKey {
    ContactKey { device: DEV, id }
}

fn at(time: f64, up: f32) -> Sample {
    Sample {
        time,
        up,
        ..Sample::default()
    }
}

fn force(time: f64, up: f32, f: f64) -> Sample {
    Sample {
        force: Some(f),
        ..at(time, up)
    }
}

fn area(time: f64, up: f32, a: f64) -> Sample {
    Sample {
        area: Some(a),
        ..at(time, up)
    }
}

/// Taps that teach the device a range for whatever `s` measures.
fn teach(e: &mut ExpressionEngine, s: impl Fn(f64) -> Sample) {
    for (i, m) in [0.1, 0.5, 0.2, 0.4, 0.3, 0.45].into_iter().enumerate() {
        let k = key(1000 + i as u64);
        e.down(k, 0, s(m));
        e.up(k);
    }
}

fn engine(mode: TouchVelocity) -> ExpressionEngine {
    ExpressionEngine::new(Settings {
        touch: mode,
        ..Settings::default()
    })
}

#[test]
fn by_default_every_touch_is_full() {
    let mut e = ExpressionEngine::default();
    for up in [-1.0, 0.0, 0.3, 1.0, 2.0] {
        let h = e.down(key(1), 3, force(0.0, up, 0.01));
        assert_eq!((h.velocity, h.source), (127, VelocitySource::Full));
    }
}

#[test]
fn by_position_velocity_is_the_height_on_the_pad_from_the_floor() {
    let mut e = engine(TouchVelocity::Position);
    for i in 0..=200 {
        let up = i as f32 / 200.0 * 1.2 - 0.1;
        let h = e.down(key(1), 3, at(0.0, up));
        let n = up.clamp(0.0, 1.0);
        let want = (f32::from(AUDIBLE_FLOOR) + n * f32::from(127 - AUDIBLE_FLOOR)).round() as u8;
        assert_eq!(h.velocity, want, "{up}");
        assert_eq!(h.source, VelocitySource::Position);
    }
    assert_eq!(e.down(key(1), 0, at(0.0, 0.0)).velocity, AUDIBLE_FLOOR);
    assert_eq!(e.down(key(1), 0, at(0.0, 1.0)).velocity, 127);
}

#[test]
fn force_is_used_once_the_device_has_proven_a_range() {
    let mut e = engine(TouchVelocity::Pressure);
    let first = e.down(key(1), 0, force(0.0, 0.9, 0.2));
    assert_eq!(first.source, VelocitySource::Position, "not learned yet");
    assert!(first.fallback);
    e.up(key(1));
    teach(&mut e, |f| force(0.0, 0.5, f));
    let soft = e.down(key(2), 0, force(0.0, 0.9, 0.15));
    let hard = e.down(key(3), 1, force(0.0, 0.1, 0.45));
    assert_eq!(soft.source, VelocitySource::Force);
    assert!(!soft.fallback);
    assert!(hard.velocity > soft.velocity + 40, "{soft:?} {hard:?}");
    let light = e.down(key(4), 1, force(0.0, 0.1, 0.05));
    assert_eq!(light.velocity, AUDIBLE_FLOOR);
    let r = e.last.unwrap();
    assert_eq!(
        (r.source, r.force, r.area),
        (VelocitySource::Force, Some(0.05), None)
    );
    assert!(r.learned.unwrap().1);
}

#[test]
fn contact_size_stands_in_when_there_is_no_force() {
    let mut e = engine(TouchVelocity::Pressure);
    teach(&mut e, |a| area(0.0, 0.5, a));
    let small = e.down(key(1), 0, area(0.0, 0.5, 0.12));
    let big = e.down(key(2), 0, area(0.0, 0.5, 0.48));
    assert_eq!(small.source, VelocitySource::Area);
    assert!(big.velocity > small.velocity);
}

#[test]
fn a_force_that_never_varies_falls_through_to_size() {
    let mut e = engine(TouchVelocity::Pressure);
    teach(&mut e, |a| Sample {
        force: Some(1.0),
        ..area(0.0, 0.5, a)
    });
    let h = e.down(
        key(1),
        0,
        Sample {
            force: Some(1.0),
            ..area(0.0, 0.5, 0.45)
        },
    );
    assert_eq!(h.source, VelocitySource::Area);
}

/// The screen that played nothing: touch-down pressure about 10 of 255 every time (or the
/// last lift's 0), contact size 0-3 of 255.
#[test]
fn a_screen_whose_touch_down_readings_carry_nothing_plays_by_position() {
    let mut e = engine(TouchVelocity::Pressure);
    let forces = [
        10.0, 0.0, 10.0, 10.0, 0.0, 10.0, 10.0, 10.0, 0.0, 10.0, 10.0, 10.0,
    ];
    let majors = [2.0, 1.0, 3.0, 2.0, 1.0, 0.0, 3.0, 2.0, 1.0, 2.0, 3.0, 1.0];
    for (i, (f, a)) in forces.iter().zip(majors).enumerate() {
        let s = Sample {
            force: Some(f / 255.0),
            area: Some(a / 255.0),
            ..at(0.0, 0.5)
        };
        let h = e.down(key(i as u64), 0, s);
        e.up(key(i as u64));
        assert_eq!(h.source, VelocitySource::Position, "tap {i}");
        assert!(h.fallback);
        assert_eq!(h.velocity, 84, "tap {i}: half way up the pad");
    }
}

#[test]
fn no_touch_ever_plays_below_the_audible_floor() {
    let values = [
        None,
        Some(f64::NAN),
        Some(f64::INFINITY),
        Some(f64::NEG_INFINITY),
        Some(-1.0),
        Some(0.0),
        Some(1e-9),
        Some(0.04),
        Some(0.5),
        Some(1.0),
        Some(7.0),
    ];
    let ups = [
        f32::NAN,
        f32::NEG_INFINITY,
        -3.0,
        0.0,
        0.001,
        0.5,
        1.0,
        4.0,
        f32::INFINITY,
    ];
    for mode in TouchVelocity::ALL {
        for curve in [
            VelocityCurve::Linear,
            VelocityCurve::Soft,
            VelocityCurve::Hard,
        ] {
            for sensitivity in [0.0, 0.5, 1.0, 3.0, f64::NAN] {
                let mut e = ExpressionEngine::new(Settings {
                    curve,
                    sensitivity,
                    full_level: false,
                    touch: mode,
                });
                let mut id = 0;
                for &f in &values {
                    for &a in &values {
                        for &up in &ups {
                            id += 1;
                            let s = Sample {
                                time: 0.0,
                                up,
                                force: f,
                                area: a,
                            };
                            let h = e.down(key(id), 0, s);
                            assert!(
                                h.velocity >= AUDIBLE_FLOOR && h.velocity <= 127,
                                "{mode:?} {curve:?} {sensitivity} {s:?}: {h:?}"
                            );
                            assert!((0.0..=1.0).contains(&h.pressure), "{s:?}: {h:?}");
                            if mode == TouchVelocity::Full {
                                assert_eq!(h.pressure, 1.0, "full amount: {s:?}");
                            }
                            e.up(key(id));
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn each_device_learns_its_own_range() {
    let mut e = engine(TouchVelocity::Pressure);
    teach(&mut e, |f| force(0.0, 0.5, f));
    let other = ContactKey { device: 9, id: 1 };
    assert_eq!(
        e.down(other, 0, force(0.0, 0.5, 0.3)).source,
        VelocitySource::Position
    );
    assert!(proven(&e.ranges(DEV).unwrap().hit_force));
    assert!(!e.ranges(9).unwrap().hit_force.trusted());
}

#[test]
fn curve_sensitivity_and_full_level() {
    let mut e = engine(TouchVelocity::Position);
    let lin = e.down(key(1), 0, at(0.0, 0.25)).velocity;
    e.settings.curve = VelocityCurve::Soft;
    let soft = e.down(key(1), 0, at(0.0, 0.25)).velocity;
    e.settings.curve = VelocityCurve::Hard;
    let hard = e.down(key(1), 0, at(0.0, 0.25)).velocity;
    assert!(soft > lin && lin > hard, "{soft} {lin} {hard}");
    assert!(hard >= AUDIBLE_FLOOR);
    e.settings.curve = VelocityCurve::Linear;
    e.settings.sensitivity = 2.0;
    assert_eq!(e.down(key(1), 0, at(0.0, 0.25)).velocity, 84);
    assert_eq!(e.down(key(1), 0, at(0.0, 0.75)).velocity, 127);
    e.settings.full_level = true;
    assert_eq!(e.down(key(1), 0, at(0.0, 0.0)).velocity, 127);
    assert_eq!(e.fixed_velocity(100), 127);
    e.settings.full_level = false;
    assert_eq!(
        e.fixed_velocity(0),
        1,
        "keys and MIDI keep their own velocity"
    );
    let k = e.press(key(2), 4, 100, VelocitySource::Key, 0.0);
    assert_eq!((k.velocity, k.pressure), (100, 1.0));
    e.settings.touch = TouchVelocity::Full;
    let k = e.press(key(2), 4, 30, VelocitySource::Midi, 0.0);
    assert_eq!(k.velocity, 30, "Full is for touches only");
}

#[test]
fn the_modes_round_trip_by_key() {
    for t in TouchVelocity::ALL {
        assert_eq!(TouchVelocity::parse(t.key()), Some(t));
    }
    assert_eq!(TouchVelocity::parse("loud"), None);
    assert_eq!(TouchVelocity::default(), TouchVelocity::Full);
}

#[test]
fn a_full_touch_holds_a_full_amount_and_a_pressure_touch_slides_until_proven() {
    let mut e = engine(TouchVelocity::Full);
    let h = e.down(key(1), 2, area(0.0, 0.1, 0.004));
    assert_eq!(h.pressure, 1.0);
    assert_eq!(e.moved(key(1), area(0.1, 0.9, 0.004)), None);
    let mut e = engine(TouchVelocity::Pressure);
    for i in 0..8 {
        let a = [0.004, 0.012][i % 2];
        let h = e.down(key(10 + i as u64), 2, area(0.0, 0.7, a));
        assert!((h.pressure - 0.7).abs() < 1e-6, "by height: {h:?}");
        e.up(key(10 + i as u64));
    }
    let k = key(99);
    e.down(k, 2, area(0.0, 0.7, 0.004));
    let u = e.moved(k, area(0.1, 0.2, 0.004)).unwrap();
    assert!((u.pressure - 0.2).abs() < 1e-6, "follows the finger: {u:?}");
}

#[test]
fn sliding_up_raises_the_pressure_from_where_it_went_down() {
    let mut e = engine(TouchVelocity::Position);
    let h = e.down(key(1), 5, at(0.0, 0.3));
    assert!((h.pressure - 0.3).abs() < 1e-6);
    let u = e.moved(key(1), at(0.1, 0.8)).unwrap();
    assert_eq!(u.pad, 5);
    assert!(
        (u.pressure - 0.8).abs() < 1e-6,
        "100 ms is many time constants"
    );
    let u = e.moved(key(1), at(0.2, 1.7)).unwrap();
    assert!((u.pressure - 1.0).abs() < 1e-6, "clamped");
    assert_eq!(e.moved(key(2), at(0.2, 0.5)), None, "not held");
}

#[test]
fn smoothing_has_a_five_millisecond_time_constant() {
    let mut e = engine(TouchVelocity::Position);
    e.down(key(1), 0, at(0.0, 0.0));
    let u = e.moved(key(1), at(PRESSURE_TAU, 1.0)).unwrap();
    assert!((u.pressure - (1.0 - (-1.0f64).exp())).abs() < 1e-9, "{u:?}");
    let mut got = Vec::new();
    e.tick(0.1, |u| got.push(u));
    assert!((got[0].pressure - 1.0).abs() < 1e-9, "settles: {got:?}");
}

#[test]
fn readings_at_one_instant_replace_each_other() {
    let mut e = engine(TouchVelocity::Position);
    e.down(key(1), 0, at(0.0, 0.0));
    e.moved(key(1), at(0.0, 0.9));
    e.moved(key(1), at(0.0, 0.4));
    assert!(
        (e.pressure_on(0).unwrap() - 0.4).abs() < 1e-6,
        "a move in the down's frame"
    );
    let a = e.moved(key(1), at(0.1, 1.0)).unwrap().pressure;
    e.moved(key(1), at(0.1, 0.6));
    assert!((a - 1.0).abs() < 1e-6);
    assert!(
        (e.pressure_on(0).unwrap() - 0.6).abs() < 1e-6,
        "the frame's last reading"
    );
}

#[test]
fn updates_are_rate_limited_and_the_rest_flushed_by_tick() {
    let mut e = engine(TouchVelocity::Position);
    e.down(key(1), 2, at(0.0, 0.0));
    let first = e.moved(key(1), at(0.010, 0.5));
    assert!(first.is_some());
    assert_eq!(e.moved(key(1), at(0.011, 0.9)), None, "inside the interval");
    assert_eq!(e.moved(key(1), at(0.012, 0.9)), None);
    let mut got = Vec::new();
    e.tick(0.012, |u| got.push(u));
    assert!(got.is_empty());
    e.tick(0.050, |u| got.push(u));
    assert_eq!(got.len(), 1);
    assert!((got[0].pressure - 0.9).abs() < 1e-6, "{got:?}");
    got.clear();
    e.tick(0.100, |u| got.push(u));
    assert!(got.is_empty(), "nothing new");
    assert_eq!(
        e.moved(key(1), at(0.2, 0.9005)),
        None,
        "inside the deadband"
    );
    assert_eq!(e.up(key(1)), Some(2));
    assert_eq!(e.up(key(1)), None);
    e.tick(0.3, |_| panic!("released contacts send nothing"));
}

#[test]
fn force_pressure_follows_the_held_range_once_learned() {
    let mut e = engine(TouchVelocity::Pressure);
    teach(&mut e, |f| force(0.0, 0.5, f));
    for i in 0..4 {
        let k = key(50 + i);
        e.down(k, 0, force(0.0, 0.5, 0.3));
        e.moved(k, force(0.1, 0.5, 0.6 + 0.1 * i as f64));
        e.moved(k, force(0.2, 0.5, 0.3));
        e.up(k);
    }
    let r = e.ranges(DEV).unwrap();
    assert!(r.hold_force.trusted(), "{r:?}");
    e.down(key(1), 9, force(0.0, 0.5, 0.3));
    let soft = e.moved(key(1), force(0.1, 0.0, 0.35)).unwrap().pressure;
    let firm = e.moved(key(1), force(0.2, 0.0, 0.8)).unwrap().pressure;
    assert!(firm > soft + 0.3, "{soft} {firm}");
    assert_eq!(
        e.moved(key(1), at(0.3, 1.0)),
        None,
        "a reading without force"
    );
}

#[test]
fn pressure_reaches_pad_fx_as_commands() {
    let mut e = engine(TouchVelocity::Position);
    let h = e.down(key(1), 3, at(0.0, 0.5));
    assert_eq!(
        h.pad_fx_down(),
        FxCommand::PadFxDown {
            pad: 3,
            pressure: 0.5
        }
    );
    let u = e.moved(key(1), at(0.1, 0.75)).unwrap();
    assert_eq!(
        u.pad_fx(),
        FxCommand::PadFxPressure {
            pad: 3,
            pressure: u.pressure
        }
    );
    assert_eq!(e.pressure_on(3), Some(u.pressure));
    assert_eq!(e.held().collect::<Vec<_>>(), vec![(key(1), 3)]);
}

fn note_on(channel: u8, note: u8) -> MidiEvent {
    MidiEvent::NoteOn {
        channel,
        note,
        velocity: 100,
    }
}

#[test]
fn poly_aftertouch_presses_the_pad_its_note_hit() {
    let map = MidiMap::default();
    let mut held = Held::default();
    map.apply(&mut held, &note_on(0, 36));
    map.apply(&mut held, &note_on(0, 40));
    let mut got = Vec::new();
    let at = MidiEvent::PolyAftertouch {
        channel: 0,
        note: 40,
        pressure: 127,
    };
    aftertouch(&map, &held, &at, |p, v| got.push((p, v)));
    assert_eq!(got, vec![(4, 1.0)]);
    got.clear();
    let loose = MidiEvent::PolyAftertouch {
        channel: 0,
        note: 41,
        pressure: 64,
    };
    aftertouch(&map, &held, &loose, |p, v| got.push((p, v)));
    assert!(got.is_empty(), "no note held there");
}

#[test]
fn channel_aftertouch_presses_every_pad_held_on_the_channel_once() {
    let mut map = MidiMap::default();
    let mut held = Held::default();
    map.apply(&mut held, &note_on(0, 36));
    map.apply(&mut held, &note_on(0, 37));
    map.apply(&mut held, &note_on(1, 38));
    held.press(0, 60, 0);
    let mut got = Vec::new();
    let at = MidiEvent::ChannelAftertouch {
        channel: 0,
        pressure: 0,
    };
    aftertouch(&map, &held, &at, |p, v| got.push((p, v)));
    assert_eq!(got, vec![(0, 0.0), (1, 0.0)]);
    map.channel = Channel::Only(1);
    got.clear();
    aftertouch(&map, &held, &at, |p, v| got.push((p, v)));
    assert!(got.is_empty(), "filtered by channel");
}

#[test]
fn midi_pressure_shares_the_limiter() {
    let mut e = ExpressionEngine::default();
    let k = ContactKey {
        device: MIDI_DEVICE,
        id: 4,
    };
    let h = e.press(k, 4, 64, VelocitySource::Midi, 0.0);
    assert!((h.pressure - 64.0 / 127.0).abs() < 1e-12);
    let u = e.pressure(k, 1.0, 1.0).unwrap();
    assert_eq!(u.pad, 4);
    assert!((u.pressure - 1.0).abs() < 1e-9);
    assert_eq!(e.pressure(k, 0.2, 1.001), None);
    let mut got = Vec::new();
    e.tick(1.1, |u| got.push(u));
    assert!((got[0].pressure - 0.2).abs() < 1e-9);
    assert_eq!(
        e.pressure(
            ContactKey {
                device: MIDI_DEVICE,
                id: 5
            },
            1.0,
            2.0
        ),
        None
    );
}
