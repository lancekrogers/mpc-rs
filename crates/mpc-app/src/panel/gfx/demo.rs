//! A representative screen of every kind, with made-up but plausible data.

use std::sync::Arc;

use mpc_core::wav::Sample;

use super::data::*;
use super::icons::Icon;
use super::theme::Ink;

/// A decaying stereo hit with a few transients, `seconds` long at 44.1 kHz.
pub fn demo_sample(seconds: f32, hits: usize) -> Arc<Sample> {
    let rate = 44_100u32;
    let n = (seconds * rate as f32) as usize;
    let hit_len = n / hits.max(1);
    let mut l = Vec::with_capacity(n);
    let mut r = Vec::with_capacity(n);
    for i in 0..n {
        let t = (i % hit_len.max(1)) as f32 / rate as f32;
        let env = (-t * 9.0).exp();
        let f = 55.0 + 180.0 * (-t * 30.0).exp();
        let tone = (std::f32::consts::TAU * f * t).sin();
        let fizz = ((i as f32 * 0.37).sin() * (i as f32 * 0.011).cos()) * (-t * 40.0).exp();
        let v = (tone * 0.8 + fizz * 0.3) * env;
        l.push(v.clamp(-1.0, 1.0));
        r.push((v * 0.85 + fizz * 0.05).clamp(-1.0, 1.0));
    }
    Arc::new(Sample { rate, l, r })
}

pub(super) fn tabs(
    labels: [&str; 3],
    active: usize,
    pages: [u8; 3],
    page: [u8; 3],
) -> [TabCell; 3] {
    std::array::from_fn(|i| TabCell {
        label: labels[i].into(),
        active: i == active,
        pages: pages[i],
        page: page[i],
    })
}

pub(super) fn knob(label: &str, level: f32) -> Option<Knob> {
    Some(Knob::new(label, level))
}

pub(super) fn params(knobs: [Option<Knob>; 3], selected: Option<usize>, shift: bool) -> Params {
    Params {
        knobs,
        selected,
        shift,
        band: None,
    }
}

pub(super) fn status(progress: f32) -> Status {
    Status {
        progress: Some(progress),
        ..Status::default()
    }
}

pub(super) fn sample_base(wave: Arc<Sample>) -> SampleScreen {
    let loop_knob = Knob {
        ink: Ink::Blue,
        lock: Some(true),
        ..Knob::new("Loop", 0.05)
    };
    SampleScreen {
        status: status(0.14),
        tabs: tabs(["Trim", "Tune", "Filter"], 0, [3, 3, 2], [0, 0, 0]),
        pad: "A01".into(),
        name: "Kick-Round 90 MD".into(),
        icons: PadIcons::default(),
        wave: Some(wave),
        start: 0.0,
        end: 0.92,
        loop_at: Some(0.0),
        zoom: [0.0, 0.0, 0.0],
        level: 0.72,
        pan: 0.0,
        params: params(
            [knob("Start", 0.0), knob("End", 0.92), Some(loop_knob)],
            Some(2),
            true,
        ),
        ..SampleScreen::default()
    }
}

/// Every demo screen with a short name for file names and test messages.
pub fn demo() -> Vec<(&'static str, Screen)> {
    let kick = demo_sample(1.2, 2);
    let loop_wave = demo_sample(2.0, 8);
    let mut out = Vec::new();

    let mut trim = sample_base(loop_wave.clone());
    trim.start = 0.06;
    trim.end = 0.81;
    trim.loop_at = Some(0.31);
    trim.playhead = Some(0.47);
    trim.icons.looped = true;
    trim.icons.note_on = true;
    trim.status.battery = Some(0.8);
    trim.status.charging = true;
    trim.params.knobs[2].as_mut().unwrap().lock = Some(false);
    trim.params.knobs[1].as_mut().unwrap().takeover = Takeover::Down;
    out.push(("sample-trim", Screen::Sample(trim)));

    let mut zoom = sample_base(loop_wave.clone());
    zoom.tabs = tabs(
        ["Loop Lock", "Normalize", "Filter"],
        0,
        [0, 0, 2],
        [0, 0, 0],
    );
    zoom.start = 0.12;
    zoom.end = 0.505;
    zoom.loop_at = Some(0.3);
    zoom.zoom = [10.0, 75.0, 40.0];
    zoom.focus = Focus::End;
    zoom.params = params(
        [
            knob("Zoom: Start", 0.1),
            knob("Zoom: End", 0.75),
            knob("Zoom: Loop", 0.4),
        ],
        Some(1),
        false,
    );
    zoom.params.knobs[2].as_mut().unwrap().ink = Ink::Blue;
    out.push(("sample-zoom", Screen::Sample(zoom)));

    let mut env = sample_base(kick.clone());
    env.tabs = tabs(["Amp Env", "Tune", "Filter"], 0, [3, 3, 2], [2, 0, 0]);
    env.name = "Vox-Chop Zen 91V".into();
    env.overlay = Overlay::Envelope {
        attack: 0.03,
        decay: 0.2,
        from_start: false,
    };
    env.params = params(
        [
            Some(Knob {
                ink: Ink::Amber,
                ..Knob::new("Attack", 0.05)
            }),
            Some(Knob {
                ink: Ink::Green,
                ..Knob::new("Decay", 0.25)
            }),
            knob("Vel Sens", 1.0),
        ],
        Some(0),
        true,
    );
    out.push(("sample-ampenv", Screen::Sample(env)));

    let mut filt = sample_base(kick.clone());
    filt.tabs = tabs(["Trim", "Tune", "Filter"], 2, [3, 3, 2], [0, 0, 0]);
    filt.name = "Bass-Kit A1 C deep sub layer long name".into();
    filt.icons.levels = true;
    filt.overlay = Overlay::Filter {
        cutoff: 0.78,
        reso: 0.3,
        kind: FilterKind::Low,
    };
    filt.params = params(
        [
            knob("Cutoff", 0.8),
            knob("Reso", 0.1),
            Some(Knob {
                label: "LPF2".into(),
                steps: Some((7, 2)),
                ..Knob::default()
            }),
        ],
        Some(0),
        false,
    );
    out.push(("sample-filter", Screen::Sample(filt)));

    let mut mix = sample_base(kick.clone());
    mix.tabs = tabs(["Mix", "Tune", "Filter"], 0, [3, 3, 2], [1, 0, 0]);
    mix.level = 0.85;
    mix.pan = 0.4;
    mix.params = params(
        [
            Some(Knob {
                value: "-2.0dB".into(),
                ..Knob::new("Volume", 0.85)
            }),
            None,
            Some(Knob {
                value: "20R".into(),
                centred: true,
                ..Knob::new("Pan", 0.7)
            }),
        ],
        Some(0),
        true,
    );
    out.push(("sample-mix", Screen::Sample(mix)));

    let mut chop = sample_base(loop_wave.clone());
    chop.tabs = tabs(["Chop", "Tune", "Filter"], 0, [3, 3, 2], [0, 0, 0]);
    chop.start = 0.0;
    chop.end = 1.0;
    chop.loop_at = None;
    chop.slices = (0..8).map(|i| f64::from(i) / 8.0).collect();
    chop.slice = Some(2);
    chop.slice_label = Some("3".into());
    chop.focus = Focus::SliceStart;
    chop.params = params(
        [
            knob("Start", 0.25),
            knob("End", 0.375),
            Some(Knob {
                label: "Chop Type".into(),
                steps: Some((6, 1)),
                ..Knob::default()
            }),
        ],
        Some(1),
        true,
    );
    out.push(("sample-chop", Screen::Sample(chop)));

    let mut muted = sample_base(kick.clone());
    muted.muted = true;
    muted.icons.reverse = true;
    out.push(("sample-muted", Screen::Sample(muted)));

    let mut knobfx = sample_base(loop_wave.clone());
    knobfx.params = Params {
        knobs: [
            knob("Frequency", 0.9),
            knob("Resonance", 0.2),
            Some(Knob::new("-", 0.0)),
        ],
        selected: None,
        shift: false,
        band: Some(Ink::Amber),
    };
    out.push(("sample-knobfx", Screen::Sample(knobfx.clone())));

    out.push((
        "sample-empty",
        Screen::Sample(SampleScreen {
            wave: None,
            name: "(empty)".into(),
            ..sample_base(kick.clone())
        }),
    ));

    let rec_params = params(
        [
            Some(Knob {
                steps: Some((8, 0)),
                ..Knob::new("Mic", 0.0)
            }),
            knob("Free", 1.0),
            Some(Knob {
                value: "-40dB".into(),
                ..Knob::new("Thresh", 0.4)
            }),
        ],
        None,
        false,
    );
    out.push((
        "record-waiting",
        Screen::Record(RecordScreen {
            status: status(0.12),
            monitor: "Auto".into(),
            speaker_off: true,
            above_threshold: false,
            state: RecState::Waiting,
            left: Level {
                level: 0.05,
                peak: 0.12,
                clip: false,
            },
            right: Some(Level {
                level: 0.04,
                peak: 0.1,
                clip: false,
            }),
            threshold_db: -40.0,
            input: "IN: Built-in Microphone".into(),
            notice: None,
            footnote: None,
            params: rec_params.clone(),
            ..RecordScreen::default()
        }),
    ));
    out.push((
        "record-recording",
        Screen::Record(RecordScreen {
            status: status(0.4),
            monitor: "On".into(),
            above_threshold: true,
            state: RecState::Recording,
            seconds: 3.24,
            take: Some(demo_sample(0.8, 3)),
            left: Level {
                level: 0.7,
                peak: 0.93,
                clip: false,
            },
            right: Some(Level {
                level: 0.8,
                peak: 1.0,
                clip: true,
            }),
            threshold_db: -40.0,
            input: "IN: Built-in Microphone".into(),
            notice: None,
            footnote: None,
            params: rec_params,
            ..RecordScreen::default()
        }),
    ));

    let lane = |label: &str, ink: Ink, ticks: &[(u32, u8)]| Lane {
        label: label.into(),
        ink,
        notes: ticks
            .iter()
            .map(|&(tick, velocity)| Note { tick, velocity })
            .collect(),
    };
    let tpb = 384 * 4;
    let kicks: Vec<(u32, u8)> = (0..4)
        .flat_map(|b| [(b * tpb, 127), (b * tpb + 1152, 96)])
        .collect();
    let snares: Vec<(u32, u8)> = (0..8).map(|i| (i * 768 + 384, 110)).collect();
    let hats: Vec<(u32, u8)> = (0..32)
        .map(|i| (i * 192, if i % 2 == 0 { 100 } else { 52 }))
        .collect();
    let seq = SequenceScreen {
        status: Status {
            battery: Some(0.12),
            ..status(0.37)
        },
        bpm: 90.0,
        bpm_mode: "SEQ".into(),
        rec_quant: true,
        name: "Seq A01".into(),
        time_sig: "4/4".into(),
        metronome: "Rec".into(),
        count_in: true,
        transport: Transport::Playing,
        position: (2, 2, 561),
        ticks_per_bar: tpb,
        beats_per_bar: 4,
        bars: 4,
        playhead_tick: Some(tpb + 384 + 561),
        lanes: vec![
            lane("A01", Ink::Accent, &kicks),
            lane("A02", Ink::Blue, &snares),
            lane("A03", Ink::Green, &hats),
            lane("A05", Ink::Magenta, &[(tpb * 3 + 768, 80)]),
        ],
        queued: None,
        params: params(
            [
                Some(Knob {
                    label: "4 Bars".into(),
                    ..Knob::default()
                }),
                Some(Knob {
                    label: "Q 1/16".into(),
                    ..Knob::default()
                }),
                knob("RT Swing", 0.0),
            ],
            None,
            true,
        ),
    };
    out.push(("sequence", Screen::Sequence(seq.clone())));
    out.push((
        "sequence-count-in",
        Screen::Sequence(SequenceScreen {
            transport: Transport::CountIn { beat: 2, of: 4 },
            position: (1, 1, 0),
            playhead_tick: None,
            lanes: Vec::new(),
            ..seq.clone()
        }),
    ));
    out.push((
        "sequence-recording",
        Screen::Sequence(SequenceScreen {
            transport: Transport::Recording,
            bars: 16,
            lanes: seq
                .lanes
                .iter()
                .cycle()
                .take(9)
                .cloned()
                .enumerate()
                .map(|(i, mut l)| {
                    l.label = format!("A{:02}", i + 1);
                    l
                })
                .collect(),
            ..seq
        }),
    ));

    let ev = |pad: &str, time: &str, velocity: u8| StepEvent {
        pad: pad.into(),
        time: time.into(),
        velocity,
    };
    out.push((
        "step-edit",
        Screen::StepEdit(StepEditScreen {
            status: status(0.1),
            bpm: 90.0,
            name: "Seq A05".into(),
            position: (1, 3, 0),
            events: vec![
                ev("A12", "001:02:952", 127),
                ev("A01", "001:03:000", 127),
                ev("A04", "001:03:000", 100),
                ev("A10", "001:03:000", 84),
                ev("A03", "001:03:048", 61),
                ev("A07", "001:03:096", 90),
            ],
            selected: Some(2),
            top: 0,
            params: params(
                [
                    Some(Knob {
                        label: "4 Bars".into(),
                        ..Knob::default()
                    }),
                    Some(Knob {
                        label: "Q 1/16".into(),
                        ..Knob::default()
                    }),
                    Some(Knob {
                        ink: Ink::Red,
                        ..Knob::new("Velocity", 0.78)
                    }),
                ],
                None,
                true,
            ),
        }),
    ));

    super::demo_pages::push(&mut out, kick, knobfx);
    out
}
