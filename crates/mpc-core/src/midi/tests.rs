use super::*;

fn parse(bytes: &[u8]) -> Vec<MidiEvent> {
    let mut p = Parser::new();
    let mut out = Vec::new();
    p.feed(bytes, |e| out.push(e));
    out
}

fn on(channel: u8, note: u8, velocity: u8) -> MidiEvent {
    MidiEvent::NoteOn {
        channel,
        note,
        velocity,
    }
}

fn off(channel: u8, note: u8, velocity: u8) -> MidiEvent {
    MidiEvent::NoteOff {
        channel,
        note,
        velocity,
    }
}

#[test]
fn channel_messages_parse() {
    let got = parse(&[
        0x92, 36, 100, 0x82, 36, 64, 0xA1, 37, 90, 0xB0, 1, 127, 0xC3, 5, 0xD4, 70, 0xE0, 0x00,
        0x40,
    ]);
    assert_eq!(
        got,
        vec![
            on(2, 36, 100),
            off(2, 36, 64),
            MidiEvent::PolyAftertouch {
                channel: 1,
                note: 37,
                pressure: 90
            },
            MidiEvent::ControlChange {
                channel: 0,
                controller: 1,
                value: 127
            },
            MidiEvent::ProgramChange {
                channel: 3,
                program: 5
            },
            MidiEvent::ChannelAftertouch {
                channel: 4,
                pressure: 70
            },
            MidiEvent::PitchBend {
                channel: 0,
                value: 8192
            },
        ]
    );
}

#[test]
fn note_on_with_velocity_zero_is_a_note_off() {
    assert_eq!(parse(&[0x90, 40, 0]), vec![off(0, 40, 0)]);
}

#[test]
fn running_status_carries_across_messages_and_calls() {
    assert_eq!(
        parse(&[0x99, 36, 90, 38, 80, 36, 0]),
        vec![on(9, 36, 90), on(9, 38, 80), off(9, 36, 0)]
    );
    let mut p = Parser::new();
    let mut out = Vec::new();
    p.feed(&[0x90, 36], |e| out.push(e));
    p.feed(&[100, 37, 50], |e| out.push(e));
    assert_eq!(out, vec![on(0, 36, 100), on(0, 37, 50)]);
    let pc = parse(&[0xC0, 1, 2, 3]);
    assert_eq!(pc.len(), 3);
}

#[test]
fn real_time_bytes_inside_a_message_keep_running_status() {
    assert_eq!(
        parse(&[0x90, 0xF8, 36, 0xFA, 100, 0xFC, 37, 0xFB, 60, 0xFE]),
        vec![
            MidiEvent::Clock,
            MidiEvent::Start,
            on(0, 36, 100),
            MidiEvent::Stop,
            MidiEvent::Continue,
            on(0, 37, 60),
            MidiEvent::ActiveSensing,
        ]
    );
    assert_eq!(parse(&[0xF9, 0xFD]), vec![]);
}

#[test]
fn sysex_and_system_common_cancel_running_status() {
    assert_eq!(
        parse(&[
            0x90, 36, 100, 0xF0, 0x7E, 1, 2, 0xF8, 0xF7, 37, 50, 0x91, 38, 70
        ]),
        vec![on(0, 36, 100), MidiEvent::Clock, on(1, 38, 70)]
    );
    assert_eq!(
        parse(&[0x90, 36, 100, 0xF2, 1, 2, 37, 50]),
        vec![on(0, 36, 100)]
    );
    assert_eq!(parse(&[0x90, 36, 100, 0xF6, 37, 50]), vec![on(0, 36, 100)]);
}

#[test]
fn stray_and_cut_data_is_dropped() {
    assert_eq!(parse(&[1, 2, 3]), vec![]);
    assert_eq!(parse(&[0x90, 36, 0x80, 36, 0]), vec![off(0, 36, 0)]);
    let mut p = Parser::new();
    assert_eq!(p.push(0x90), None);
    assert_eq!(p.push(36), None);
    p.reset();
    assert_eq!(p.push(100), None);
    assert_eq!(
        parse(&[0x90, 36, 0xFF, 100, 0x90, 1, 2]),
        vec![MidiEvent::Reset, on(0, 1, 2)]
    );
}

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
}

#[test]
fn random_bytes_never_panic_and_stay_in_range() {
    let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
    let mut map = MidiMap::default();
    let mut held = Held::default();
    for round in 0..2_000 {
        map.bank = (round % 9) as u8;
        map.channel = if round % 3 == 0 {
            Channel::Only((round % 17) as u8)
        } else {
            Channel::Omni
        };
        let mut p = Parser::new();
        let len = rng.next() % 64;
        let bytes: Vec<u8> = (0..len)
            .map(|_| {
                let r = rng.next();
                if r.is_multiple_of(4) {
                    0x80 | (r >> 8) as u8
                } else {
                    (r >> 8) as u8
                }
            })
            .collect();
        p.feed(&bytes, |e| {
            if let Some(ch) = e.channel() {
                assert!(ch < 16);
            }
            match map.apply(&mut held, &e) {
                Some(PadEvent::Hit { pad, velocity }) => {
                    assert!((pad as usize) < crate::PAD_COUNT);
                    assert!((1..=127).contains(&velocity), "{e:?}");
                }
                Some(PadEvent::Release { pad }) => assert!((pad as usize) < crate::PAD_COUNT),
                None => {}
            }
        });
    }
    held.release_all(|pad| assert!((pad as usize) < crate::PAD_COUNT));
    assert!(!held.any());
}

#[test]
fn the_default_map_puts_note_36_on_pad_1() {
    let map = MidiMap::default();
    assert_eq!(map.pad_for(0, 36), Some(0));
    assert_eq!(map.pad_for(9, 51), Some(15));
    assert_eq!(map.pad_for(0, 35), None);
    assert_eq!(map.pad_for(0, 52), None);
    let b = MidiMap {
        bank: 2,
        ..MidiMap::default()
    };
    assert_eq!(b.pad_for(0, 36), Some(32));
    assert_eq!(b.pad_for(0, 51), Some(47));
    let h = MidiMap {
        bank: 7,
        ..MidiMap::default()
    };
    assert_eq!(h.pad_for(0, 51), Some(127));
    let bad = MidiMap {
        bank: 8,
        ..MidiMap::default()
    };
    assert_eq!(bad.pad_for(0, 36), None);
}

#[test]
fn a_configured_map_and_learn() {
    let mut notes = NoteMap::from_base(120);
    assert_eq!(notes.get(127), Some(7));
    assert_eq!(notes.notes_for(8).count(), 0);
    notes.set(60, Some(3));
    assert_eq!(notes.notes_for(3).collect::<Vec<_>>(), vec![60, 123]);
    notes.learn(61, 3);
    assert_eq!(notes.notes_for(3).collect::<Vec<_>>(), vec![61]);
    notes.set(62, Some(16));
    notes.learn(200, 1);
    notes.learn(62, 16);
    assert_eq!(notes.get(62), None);
    notes.set(61, None);
    assert_eq!(notes.get(61), None);
    assert_eq!(NoteMap::empty().notes_for(0).count(), 0);
}

#[test]
fn the_channel_filter() {
    let map = MidiMap {
        channel: Channel::Only(9),
        ..MidiMap::default()
    };
    let mut held = Held::default();
    assert_eq!(map.apply(&mut held, &on(0, 36, 100)), None);
    assert_eq!(
        map.apply(&mut held, &on(9, 36, 100)),
        Some(PadEvent::Hit {
            pad: 0,
            velocity: 100
        })
    );
    assert_eq!(map.apply(&mut held, &off(0, 36, 0)), None);
    assert_eq!(
        map.apply(&mut held, &off(9, 36, 0)),
        Some(PadEvent::Release { pad: 0 })
    );
}

#[test]
fn a_note_off_releases_the_pad_its_note_on_hit() {
    let mut map = MidiMap::default();
    let mut held = Held::default();
    map.apply(&mut held, &on(0, 40, 90));
    map.bank = 1;
    map.notes.learn(40, 9);
    assert_eq!(
        map.apply(&mut held, &off(0, 40, 0)),
        Some(PadEvent::Release { pad: 4 })
    );
    assert_eq!(map.apply(&mut held, &off(0, 40, 0)), None);
}

#[test]
fn release_all_lifts_each_pad_once() {
    let map = MidiMap::default();
    let mut held = Held::default();
    map.apply(&mut held, &on(0, 36, 90));
    map.apply(&mut held, &on(1, 36, 90));
    map.apply(&mut held, &on(0, 38, 90));
    let mut pads = Vec::new();
    held.release_all(|p| pads.push(p));
    assert_eq!(pads, vec![0, 2]);
    assert!(!held.any());
}

#[test]
fn velocity_curves_and_full_level() {
    use VelocityCurve::*;
    for c in [Linear, Soft, Hard] {
        assert_eq!(curve_velocity(c, 0), 0);
        assert_eq!(curve_velocity(c, 127), 127);
        assert_eq!(curve_velocity(c, 200), 127);
        let mut last = 0;
        for v in 1..=127 {
            let out = curve_velocity(c, v);
            assert!(out >= 1 && out >= last, "{c:?} {v}");
            last = out;
        }
        assert_eq!(VelocityCurve::from_name(c.name()), Some(c));
    }
    assert_eq!(curve_velocity(Linear, 64), 64);
    assert_eq!(curve_velocity(Soft, 32), 64);
    assert_eq!(curve_velocity(Hard, 64), 32);
    assert_eq!(curve_velocity(Hard, 1), 1);
    assert_eq!(VelocityCurve::from_name("loud"), None);
    let full = MidiMap {
        full_level: true,
        curve: Hard,
        ..MidiMap::default()
    };
    assert_eq!(full.velocity(1), 127);
    assert_eq!(full.velocity(0), 0);
}

#[test]
fn aftertouch_cc_and_clock_pass_through_unmapped() {
    let map = MidiMap::default();
    let mut held = Held::default();
    for e in parse(&[0xA0, 36, 50, 0xD0, 9, 0xB0, 7, 100, 0xF8, 0xFA, 0xFC]) {
        assert_eq!(map.apply(&mut held, &e), None);
    }
}
