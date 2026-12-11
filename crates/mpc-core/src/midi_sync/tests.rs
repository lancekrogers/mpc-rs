use super::*;
use crate::midi::Channel;

/// Deterministic jitter in -1..1.
struct Lcg(u64);

impl Lcg {
    fn next(&mut self) -> f64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        ((self.0 >> 11) as f64 / (1u64 << 53) as f64) * 2.0 - 1.0
    }
}

fn pulses(
    f: &mut ClockFollower,
    bpm: f64,
    from_us: f64,
    n: usize,
    jitter_us: f64,
    rng: &mut Lcg,
    out: &mut Vec<SyncAction>,
) -> f64 {
    let step = 60e6 / (bpm * PULSES_PER_QUARTER as f64);
    let mut t = from_us;
    for _ in 0..n {
        let at = (t + jitter_us * rng.next()).max(0.0) as u64;
        f.feed(at, &[0xF8], |a| out.push(a));
        t += step;
    }
    t
}

#[test]
fn settings_use_the_guides_names_and_values_and_survive_a_round_trip() {
    let s = MidiSettings {
        port: MidiPort::Usb,
        in_channel: Channel::Only(9),
        out_channel: 15,
        pad_in: false,
        pad_out: PadMidiOut::Empty,
        sync_in: SyncMode::MidiClock,
        sync_out: SyncMode::Mtc,
        thru: true,
        program_change: ProgramChange::Sequence,
    };
    let v = s.to_json();
    assert_eq!(v["MIDI Port"], "USB");
    assert_eq!(v["MIDI In Channel"], "10");
    assert_eq!(v["MIDI Out Channel"], "16");
    assert_eq!(v["Pad MIDI Out"], "Empty");
    assert_eq!(v["MIDI Sync In"], "Midi Clock");
    assert_eq!(v["Receive Program Change"], "Sequence");
    assert_eq!(MidiSettings::from_json(&v), s);
    let d = MidiSettings::default();
    assert_eq!(d.to_json()["MIDI In Channel"], "All");
    let odd = serde_json::json!({"MIDI Out Channel": "17", "MIDI Thru": "maybe", "MIDI Sync Out": "Midi Clock"});
    let r = MidiSettings::from_json(&odd);
    assert_eq!(
        (r.out_channel, r.thru, r.sync_out),
        (0, false, SyncMode::MidiClock)
    );
    assert_eq!(MidiSettings::from_json(&serde_json::json!(3)), d);
    assert!(SyncMode::MidiClock.clock() && !SyncMode::Mtc.clock());
}

#[test]
fn the_tempo_of_a_jittery_clock_is_found_and_sent_rarely() {
    let mut f = ClockFollower::default();
    let mut rng = Lcg(7);
    let mut out = Vec::new();
    f.feed(0, &[0xFA], |a| out.push(a));
    assert!(out.is_empty(), "Start waits for the downbeat pulse");
    let t = pulses(
        &mut f,
        123.4,
        1_000.0,
        MIN_PULSES - 1,
        1_000.0,
        &mut rng,
        &mut out,
    );
    assert_eq!(out, vec![SyncAction::Start], "no tempo before a beat");
    out.clear();
    let t = pulses(&mut f, 123.4, t, 1, 1_000.0, &mut rng, &mut out);
    let SyncAction::Bpm(first) = out[0] else {
        panic!("{out:?}")
    };
    assert!(
        (first - 123.4).abs() < 1.5,
        "after one beat with 1 ms jitter: {first}"
    );
    let t = pulses(&mut f, 123.4, t, 2_000, 1_000.0, &mut rng, &mut out);
    let fit = f.bpm().unwrap();
    assert!((fit - 123.4).abs() < 0.05, "four-beat fit: {fit}");
    assert!(
        out.iter().all(
            |a| matches!(a, SyncAction::Bpm(b) if ((b * 10.0).round() - b * 10.0).abs() < 1e-9)
        ),
        "tempos in steps of 0.1"
    );
    let sent = out
        .iter()
        .filter(|a| matches!(a, SyncAction::Bpm(_)))
        .count();
    assert!(sent < 40, "{sent} tempo messages over 2000 pulses");
    out.clear();
    pulses(&mut f, 140.0, t, FIT_PULSES, 0.0, &mut rng, &mut out);
    assert!(
        (f.bpm().unwrap() - 140.0).abs() < 1e-4,
        "whole microseconds only"
    );
    assert!(
        matches!(out.last(), Some(SyncAction::Bpm(b)) if (b - 140.0).abs() < BPM_HYSTERESIS + 1e-9)
    );
}

#[test]
fn transport_messages_and_song_position_become_actions() {
    let mut f = ClockFollower::default();
    let mut out = Vec::new();
    f.feed(0, &[0x90, 0xF8, 36, 100], |a| out.push(a));
    f.feed(10, &[0xF2, 20, 1], |a| out.push(a));
    let tick = (20 + 128) as f64 * 240.0;
    assert_eq!(out, vec![SyncAction::Locate(tick)]);
    out.clear();
    f.feed(20, &[0xFB], |a| out.push(a));
    assert_eq!(out, vec![SyncAction::Locate(tick)]);
    assert!(f.running());
    f.feed(30, &[0xF8], |a| out.push(a));
    assert_eq!(out, vec![SyncAction::Locate(tick), SyncAction::Continue]);
    assert_eq!(
        f.master_tick(),
        tick,
        "the first pulse is the position itself"
    );
    f.feed(40, &[0xF8, 0xF8], |a| out.push(a));
    assert_eq!(f.master_tick(), tick + 80.0);
    out.clear();
    f.feed(50, &[0xFC], |a| out.push(a));
    assert_eq!(out, vec![SyncAction::Stop]);
    assert!(!f.running() && f.phase_error(0.0, 3840.0).is_none());

    f.feed(60, &[0xFB, 0xF8], |a| out.push(a));
    assert!(
        f.phase_error(0.0, 3840.0).is_none(),
        "continue without a position"
    );
    f.feed(70, &[0xF0, 0xF2, 1, 2, 0xF7], |_| panic!("inside SysEx"));
    out.clear();
    f.feed(80, &[0xFA, 0xFC, 0xF8], |a| out.push(a));
    assert_eq!(
        out,
        vec![SyncAction::Stop],
        "a Start stopped before its pulse never plays"
    );
}

#[test]
fn the_phase_error_wraps_at_the_sequence_length() {
    let mut f = ClockFollower::default();
    f.feed(0, &[0xFA], |_| {});
    for i in 0..97 {
        f.feed(i * 20_833, &[0xF8], |_| {});
    }
    assert_eq!(f.master_tick(), 96.0 * 40.0);
    assert_eq!(f.phase_error(3850.0, 3840.0), Some(10.0));
    assert_eq!(f.phase_error(3830.0, 3840.0), Some(-10.0));
    assert_eq!(f.phase_error(5.0, 3840.0), Some(5.0));
    assert_eq!(f.phase_error(3835.0, 3840.0), Some(-5.0));
}

fn run(
    clock: &mut ClockGen,
    t: BlockTransport,
    blocks: usize,
    size: usize,
    base: &mut u64,
) -> Vec<(u64, Vec<u8>)> {
    let mut out = Vec::new();
    for _ in 0..blocks {
        clock.block(t, size, |f, m| out.push((*base + f as u64, m.to_vec())));
        *base += size as u64;
    }
    out
}

#[test]
fn clock_out_lands_on_exact_frames_whatever_the_block_size() {
    let play = BlockTransport {
        playing: true,
        count_in: false,
        tick: 0.0,
        bpm: 120.0,
    };
    let mut all = Vec::new();
    for size in [1usize, 100, 256, 2048] {
        let mut g = ClockGen::new(48_000);
        let mut base = 0;
        let got = run(&mut g, play, 48_000 * 2 / size, size, &mut base);
        let frames: Vec<u64> = got
            .iter()
            .filter(|(_, m)| m == &[0xF8])
            .map(|(f, _)| *f)
            .collect();
        assert_eq!(got[0], (0, vec![0xFA]), "{size}");
        assert_eq!(
            &frames[..3],
            &[0, 1000, 2000],
            "{size}: 120 BPM at 48 kHz is 1000 frames"
        );
        all.push(frames);
    }
    let n = all.iter().map(Vec::len).min().unwrap();
    assert!(all.iter().all(|f| f[..n] == all[0][..n]));

    let mut g = ClockGen::new(44_100);
    let mut base = 0;
    let t = BlockTransport { bpm: 133.7, ..play };
    let got = run(&mut g, t, 44_100 * 600 / 256, 256, &mut base);
    let pulses: Vec<u64> = got
        .iter()
        .filter(|(_, m)| m == &[0xF8])
        .map(|(f, _)| *f)
        .collect();
    let step = 44_100.0 * 60.0 / (133.7 * 24.0);
    let last = pulses.len() - 1;
    assert_eq!(
        pulses[last],
        (last as f64 * step).ceil() as u64,
        "no drift over 10 minutes"
    );
}

#[test]
fn start_stop_continue_and_count_in() {
    let mut g = ClockGen::new(48_000);
    let mut base = 0;
    let stopped = BlockTransport {
        playing: false,
        count_in: false,
        tick: 0.0,
        bpm: 120.0,
    };
    let idle = run(&mut g, stopped, 8, 256, &mut base);
    assert!(
        idle.iter().all(|(_, m)| m == &[0xF8]) && idle.len() == 3,
        "clock runs while stopped"
    );
    let counting = BlockTransport {
        playing: true,
        count_in: true,
        ..stopped
    };
    assert!(
        run(&mut g, counting, 4, 256, &mut base)
            .iter()
            .all(|(_, m)| m == &[0xF8])
    );
    let playing = BlockTransport {
        count_in: false,
        ..counting
    };
    let start = run(&mut g, playing, 1, 256, &mut base);
    assert_eq!(start[0].1, vec![0xFA]);
    assert_eq!(start[1], (start[0].0, vec![0xF8]), "a pulse with Start");
    let stop = run(&mut g, stopped, 1, 256, &mut base);
    assert_eq!(stop[0].1, vec![0xFC]);
    let cont = BlockTransport {
        tick: 1000.0,
        ..playing
    };
    let c = run(&mut g, cont, 1, 256, &mut base);
    assert_eq!(c[0].1, vec![0xF2, 4, 0], "sixteenth 4");
    assert_eq!(c[1].1, vec![0xFB]);
}

#[test]
fn time_code_encodes_and_decodes_hours_minutes_seconds_and_frames() {
    let secs = 3723.0 + 16.0 / 30.0;
    assert_eq!(
        full_frame(secs),
        [0xF0, 0x7F, 0x7F, 0x01, 0x01, 0x60 | 1, 2, 3, 16, 0xF7]
    );
    let q0 = (secs * 120.0).round() as u64;
    let group: Vec<u8> = (q0..q0 + 8).flat_map(quarter_frame).collect();
    assert_eq!(
        group,
        [
            0xF1, 0x00, 0xF1, 0x11, 0xF1, 0x23, 0xF1, 0x30, 0xF1, 0x42, 0xF1, 0x50, 0xF1, 0x61,
            0xF1, 0x76
        ]
    );
    let mut f = MtcFollower::default();
    let mut got = Vec::new();
    f.feed(0, &full_frame(secs), |a| got.push(a));
    f.feed(10, &group, |a| got.push(a));
    let MtcAction::Start(at) = got[1] else {
        panic!("{got:?}")
    };
    assert_eq!(got[0], MtcAction::Locate(secs));
    assert!((at - (secs + 1.75 / 30.0)).abs() < 1e-9, "{at}");
    f.idle(10 + MTC_GAP_US + 1, |a| got.push(a));
    assert_eq!(got.last(), Some(&MtcAction::Stop));
    assert!(!f.running());
}

#[test]
fn time_code_sent_from_the_audio_clock_is_followed_back_to_the_same_position() {
    let rate = 48_000u32;
    let mut g = MtcGen::new(rate);
    let mut f = MtcFollower::default();
    let mut actions = Vec::new();
    let bpm = 120.0;
    let mut tick = 1920.0;
    let mut frame = 0u64;
    let mut quarters = 0;
    for _ in 0..200 {
        let t = BlockTransport {
            playing: true,
            count_in: false,
            tick,
            bpm,
        };
        let mut msgs: Vec<(u64, Vec<u8>)> = Vec::new();
        g.block(t, 512, |at, m| msgs.push((frame + at as u64, m.to_vec())));
        for (at, m) in msgs {
            quarters += usize::from(m[0] == 0xF1);
            let us = at * 1_000_000 / rate as u64;
            let heard = seconds_at(1920.0, bpm) + at as f64 / rate as f64;
            f.feed(us, &m, |a| actions.push((heard, a)));
        }
        frame += 512;
        tick += 512.0 * bpm * 960.0 / (60.0 * rate as f64);
    }
    let secs = 200.0 * 512.0 / rate as f64;
    assert!((quarters as f64 - secs * 120.0).abs() <= 1.0, "{quarters}");
    assert!(matches!(actions[0].1, MtcAction::Locate(s) if (s - 1.0).abs() < 1e-9));
    assert!(matches!(actions[1].1, MtcAction::Start(_)));
    for (heard, a) in &actions[1..] {
        let (MtcAction::Start(s) | MtcAction::Position(s)) = *a else {
            panic!("{a:?}")
        };
        assert!((s - heard).abs() < 0.5 / 120.0, "{s} heard at {heard}");
    }
    assert!(actions.len() > 20);

    let stop = BlockTransport {
        playing: false,
        count_in: false,
        tick,
        bpm,
    };
    let mut after = 0;
    g.block(stop, 512, |_, _| after += 1);
    assert_eq!(after, 0, "nothing is sent while stopped");
}

#[test]
fn time_code_in_reads_the_masters_frame_rate() {
    let group = |rate: u8, h: u8, m: u8, s: u8, f: u8| -> Vec<u8> {
        let nibbles = [
            f & 15,
            f >> 4,
            s & 15,
            s >> 4,
            m & 15,
            m >> 4,
            h & 15,
            (h >> 4) | rate << 1,
        ];
        nibbles
            .iter()
            .enumerate()
            .flat_map(|(i, n)| [0xF1, (i as u8) << 4 | n])
            .collect()
    };
    let start = |bytes: &[u8]| {
        let mut f = MtcFollower::default();
        let mut got = None;
        f.feed(0, bytes, |a| got = Some(a));
        match got {
            Some(MtcAction::Start(s)) => s,
            other => panic!("{other:?}"),
        }
    };
    let at_25 = start(&group(1, 0, 0, 10, 12));
    assert!((at_25 - (10.0 + 13.75 / 25.0)).abs() < 1e-9, "{at_25}");
    let at_24 = start(&group(0, 0, 0, 10, 12));
    assert!((at_24 - (10.0 + 13.75 / 24.0)).abs() < 1e-9, "{at_24}");
    let drop = start(&group(2, 0, 1, 0, 2));
    let want = (1800.0 + 1.75) * 1001.0 / 30_000.0;
    assert!(
        (drop - want).abs() < 1e-9,
        "29.97 drop-frame skips frames 0 and 1: {drop}"
    );

    let mut f = MtcFollower::default();
    let mut got = None;
    f.feed(
        0,
        &[0xF0, 0x7F, 0x7F, 0x01, 0x01, 1 << 5, 0, 10, 12, 0xF7],
        |a| got = Some(a),
    );
    assert_eq!(got, Some(MtcAction::Locate(10.0 + 12.0 / 25.0)));
}
