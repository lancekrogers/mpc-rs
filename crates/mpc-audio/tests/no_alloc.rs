use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::sync::Arc;

use mpc_audio::{Command, NullBackend, write_converted};
use mpc_core::project::{AutoEvent, AutoParam, BpmMode, Metronome, NoteEvent, Project};
use mpc_core::seq::{SeqConfig, SeqData};
use mpc_core::timing::Division;
use mpc_core::{
    FilterType, Kit, KitChange, Mixer, PadParams, Player, Sample, Warp, WarpMode, WarpSet,
};

struct Counting;

thread_local! {
    static COUNTING: Cell<bool> = const { Cell::new(false) };
    static COUNT: Cell<usize> = const { Cell::new(0) };
}

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        if COUNTING.with(Cell::get) {
            COUNT.with(|c| c.set(c.get() + 1));
        }
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        if COUNTING.with(Cell::get) {
            COUNT.with(|c| c.set(c.get() + 1));
        }
        unsafe { System.dealloc(ptr, layout) }
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        if COUNTING.with(Cell::get) {
            COUNT.with(|c| c.set(c.get() + 1));
        }
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

#[global_allocator]
static ALLOC: Counting = Counting;

fn counted(f: impl FnOnce()) -> usize {
    COUNT.with(|c| c.set(0));
    COUNTING.with(|c| c.set(true));
    f();
    COUNTING.with(|c| c.set(false));
    COUNT.with(Cell::get)
}

fn kit() -> Kit {
    let noise: Vec<f32> = (0..20_000u32)
        .map(|i| ((i * 7919 % 2003) as f32 / 1001.5) - 1.0)
        .collect();
    let mut kit = Kit {
        samples: vec![Arc::new(Sample::mono(44_100, noise))],
        sample_names: vec!["n".into()],
        ..Kit::default()
    };
    for (p, pad) in kit.pads.iter_mut().enumerate().take(16) {
        *pad = PadParams {
            sample: Some(0),
            semi: p as f64 - 8.0,
            filter_type: FilterType::ALL[p % 8],
            cutoff: 60.0,
            reso: 80.0,
            fenv_depth: 40.0,
            fenv_decay: 50.0,
            amp_attack: (p % 3) as f64 * 20.0,
            note_on: p % 2 == 0,
            looping: p % 4 == 0,
            mono: p % 5 == 0,
            mute_group: (p % 3) as u8,
            pad_link: if p == 1 { 9 } else { 0 },
            offset: if p == 6 { 0.01 } else { 0.0 },
            warp: match p % 4 {
                1 => Warp::Percent(150.0),
                3 => Warp::Seq,
                _ => Warp::Off,
            },
            warp_mode: if p == 7 {
                WarpMode::Pitch
            } else {
                WarpMode::Stretch
            },
            ..PadParams::default()
        };
    }
    kit
}

/// Two short sequences at their own tempos (SEQ BPM mode), Note On lengths, automation,
/// swing, count-in and the metronome.
fn project() -> Project {
    let mut p = Project::new("t");
    p.bpm_mode = BpmMode::Seq;
    p.time_sig = [2, 4];
    p.count_in = true;
    p.metronome = Metronome::On;
    p.rt_swing = 62.0;
    for (i, bpm) in [(0, 280.0), (1, 233.5)] {
        let s = &mut p.sequences[i];
        s.bars = 1;
        s.bpm = bpm;
        for k in 0..16u32 {
            s.insert(NoteEvent::new(k * 120, (k % 16) as u8, 90, 60 + k * 40));
        }
        for (k, param) in [AutoParam::Volume, AutoParam::Pan, AutoParam::Cutoff]
            .into_iter()
            .enumerate()
        {
            s.automation.push(AutoEvent {
                tick: k as u32 * 500,
                pad: 2,
                param,
                value: -6.0 + k as f64,
                extra: None,
            });
        }
    }
    p
}

#[test]
fn the_callback_path_does_not_allocate() {
    assert!(
        counted(|| drop(std::hint::black_box(vec![1u8; 8]))) > 0,
        "counter works"
    );
    let (mut ctl, mut null) = NullBackend::new(Player::from_kit(kit(), 48_000), 2);
    let mut out = vec![0.0f32; 4096 * 2];
    let mut scratch = vec![0.0f32; 256 * 2];
    let mut data = vec![0i16; 1000 * 2];
    null.pull_into(&mut out);

    let n = counted(|| {
        for round in 0..50 {
            for pad in 0..16 {
                ctl.hit(pad, (round * 7 % 127) as u8 + 1);
                if round % 2 == 1 {
                    ctl.release(pad);
                }
            }
            null.pull_into(&mut out[..512]);
            null.pull_into(&mut out);
        }
    });
    assert_eq!(n, 0, "allocations in the callback path");
    assert!(out.iter().any(|&x| x != 0.0));

    let (mut ctl, mut engine) = mpc_audio::engine_pair(Player::from_kit(Kit::default(), 48_000));
    ctl.hit(0, 100);
    let n = counted(|| write_converted(&mut engine, &mut scratch, &mut data, 2));
    assert_eq!(n, 0, "allocations converting to i16");
}

#[test]
fn the_sequencer_path_does_not_allocate() {
    let p = project();
    let player = Player::new(kit(), &p, 48_000);
    let tempos = [player.mixer().tempos(), &[150.0]].concat();
    let warps = Box::new(WarpSet::build(player.mixer().kit(), &tempos));
    let mut cfg = player.seq().config().clone();
    cfg.rec_quantize = true;
    cfg.q = Division::Q8T;
    let cfg = Box::new(SeqConfig { bpm: 150.0, ..cfg });
    let mut replacement = p.sequences[1].clone();
    replacement.events.truncate(5);
    let seq = Box::new(SeqData::from_sequence(&replacement));
    let (mut ctl, mut null) = NullBackend::new(player, 2);
    null.engine_mut().set_latency(300);
    let mut out = vec![0.0f32; 4096 * 2];
    null.pull_into(&mut out);
    ctl.send(Command::Warps(warps));
    ctl.send(Command::SetSequence {
        index: 1,
        data: seq,
        seen: Some(0),
    });
    ctl.send(Command::Configure(cfg));

    let n = counted(|| {
        ctl.send(Command::NoteRepeat {
            on: false,
            division: Division::Q16,
        });
        ctl.send(Command::Record(Some(true)));
        ctl.send(Command::Play { cont: false });
        for round in 0..60 {
            if round == 20 {
                ctl.send(Command::Select(1));
                ctl.send(Command::EraseHold { pad: 3, on: true });
            }
            if round == 30 {
                ctl.send(Command::NoteRepeat {
                    on: true,
                    division: Division::Q32,
                });
                ctl.send(Command::Bpm(150.0));
            }
            if round == 40 {
                ctl.send(Command::Stop);
                ctl.send(Command::Locate {
                    tick: Some(480.0),
                    delta: None,
                });
                ctl.send(Command::Play { cont: true });
                ctl.send(Command::Recall);
            }
            if round % 10 == 5 {
                ctl.send(Command::MainVolume(0.5 + round as f64 / 200.0));
                ctl.send(Command::KitVolume(-(round as f64) / 10.0));
                ctl.send(Command::Automate {
                    pad: 2,
                    param: AutoParam::Cutoff,
                    value: round as f64,
                });
            }
            for pad in 0..16 {
                ctl.hit(pad, 40 + pad as u8);
                if (round + pad) % 3 == 0 {
                    ctl.release(pad);
                }
            }
            null.pull_into(&mut out[..700]);
            null.pull_into(&mut out);
        }
        ctl.send(Command::Stop);
        null.pull_into(&mut out);
    });
    assert_eq!(n, 0, "allocations in the sequencer path");
    let mut recorded = 0;
    ctl.drain(|_| recorded += 1);
    let s = ctl.status();
    assert!(recorded > 0, "hits were recorded");
    assert_eq!(s.leaked(), 0);
    assert_eq!(s.warp_misses(), 0, "every tempo had its renders");
    assert_eq!(s.rec_offset(), 300);
    let (l, r) = s.take_peaks();
    assert!(l > 0.0 && r > 0.0, "peaks are published");
    assert_eq!(s.take_peaks(), (0.0, 0.0), "and reset when read");
}

#[test]
fn effects_on_the_render_path_do_not_allocate() {
    use mpc_core::fx::FxCommand;
    use mpc_core::fx::compressor::CompressorPatch;
    use mpc_core::fx::flex_beat::FlexMode;
    use mpc_core::fx::settings::FxSettings;

    let noise: Vec<f32> = (0..20_000u32)
        .map(|i| ((i * 7919 % 2003) as f32 / 1001.5) - 1.0)
        .collect();
    let mut kit = Kit {
        samples: vec![Arc::new(Sample::mono(44_100, noise))],
        sample_names: vec!["n".into()],
        ..Kit::default()
    };
    for pad in kit.pads.iter_mut().take(16) {
        *pad = PadParams {
            sample: Some(0),
            ..PadParams::default()
        };
    }
    let names = mpc_core::fx::knob::knob_fx_names();
    let mut mixers: Vec<Mixer> = names
        .iter()
        .map(|name| {
            let mut m = Mixer::new(kit.clone(), 48_000);
            let mut s = FxSettings::default();
            s.knob_fx.on = true;
            s.knob_fx.kind = name.to_string();
            s.knob_fx.params = mpc_core::fx::knob::knob_fx_defaults(name).unwrap();
            s.knob_fx.pads = [true; mpc_core::PAD_COUNT];
            s.compressor.bypass = false;
            s.compressor.color = true;
            s.compressor.amount = 0.5;
            m.install_fx().apply_settings(&s);
            m
        })
        .collect();
    let (mut l, mut r) = (vec![0.0f32; 1000], vec![0.0f32; 1000]);
    let n = counted(|| {
        for (k, m) in mixers.iter_mut().enumerate() {
            for round in 0..12usize {
                let fx = m.fx_mut().unwrap();
                let pad = (round + k) % 16;
                fx.apply(FxCommand::PadFxDown { pad, pressure: 0.8 });
                fx.apply(FxCommand::PadFxPressure { pad, pressure: 0.5 });
                fx.apply(FxCommand::PadFxParam {
                    pad,
                    index: round % 3,
                    value: 0.3,
                });
                fx.apply(FxCommand::KnobFxParam {
                    index: round % 6,
                    value: 0.7,
                });
                fx.apply(FxCommand::KnobFxOn(round % 5 != 3));
                fx.apply(FxCommand::KnobFxBypass(round % 7 == 6));
                fx.apply(FxCommand::KnobFxPad { pad, on: None });
                fx.apply(FxCommand::FlexPad((round + k) % 16));
                fx.apply(FxCommand::FlexMode(if round % 2 == 0 {
                    FlexMode::Loop
                } else {
                    FlexMode::OneShot
                }));
                fx.apply(FxCommand::PadFxLatch(round % 4 == 1));
                fx.apply(FxCommand::Compressor(CompressorPatch {
                    in_boost: Some(0.1),
                    ..CompressorPatch::default()
                }));
                fx.set_transport(round % 3 == 0, round as f64 * 240.0);
                m.trigger(round % 16, 110);
                m.render(&mut l[..333], &mut r[..333]);
                m.render(&mut l, &mut r);
                if round % 4 == 3 {
                    m.fx_mut().unwrap().apply(FxCommand::PadFxUp { pad });
                    m.release(round % 16);
                }
            }
        }
    });
    assert_eq!(n, 0, "allocations with effects on");
    assert!(l.iter().all(|x| x.is_finite()));

    let mut project = mpc_core::project::Project::new("fx");
    project.sequences[0].bars = 1;
    for k in 0..8u32 {
        project.sequences[0].insert(NoteEvent::new(k * 480, (k % 16) as u8, 100, 240));
    }
    let mut player = Player::new(kit, &project, 48_000);
    player.install_fx(&project);
    let (mut ctl, mut null) = NullBackend::new(player, 2);
    let mut out = vec![0.0f32; 700 * 2];
    let mut knobs: Vec<Box<mpc_core::fx::knob::KnobFx>> = names
        .iter()
        .take(8)
        .map(|n| Box::new(mpc_core::fx::knob::KnobFx::loaded(48_000.0, n, true, false).unwrap()))
        .collect();
    ctl.send(Command::Fx(FxCommand::KnobFxAll(true)));
    ctl.send(Command::Play { cont: false });
    null.pull_into(&mut out);
    let n = counted(|| {
        for round in 0..8 {
            for pad in 0..16 {
                ctl.hit(pad, 100);
                ctl.send(Command::Fx(FxCommand::PadFxDown { pad, pressure: 0.5 }));
                null.pull_into(&mut out[..2 * 97]);
                ctl.send(Command::Fx(FxCommand::PadFxUp { pad }));
            }
            ctl.send(Command::KnobFx(knobs.pop().unwrap()));
            ctl.send(Command::Fx(FxCommand::KnobFxParam {
                index: round % 6,
                value: 0.7,
            }));
            ctl.send(Command::Fx(FxCommand::FlexPad(round)));
            null.pull_into(&mut out);
        }
    });
    assert_eq!(n, 0, "allocations in the callback with effects installed");
    assert_eq!(ctl.status().leaked(), 0);
    ctl.collect_trash();
}

#[test]
fn swapping_samples_pads_and_slices_does_not_allocate() {
    let k = kit();
    let player = Player::from_kit(k.clone(), 48_000);
    let tempos = player.mixer().tempos().to_vec();
    let (mut ctl, mut null) = NullBackend::new(player, 2);
    let mut out = vec![0.0f32; 700 * 2];
    let changes: Vec<Box<KitChange>> = (0..6)
        .map(|round| {
            let mut next = k.clone();
            let n = 4000 + round * 300;
            next.samples
                .push(Arc::new(Sample::mono(44_100, vec![0.3; n])));
            next.sample_names.push(format!("take{round}"));
            next.pads[round].sample = Some(next.samples.len() - 1);
            if round % 2 == 1 {
                next.samples[0] = Arc::new(Sample::mono(44_100, vec![0.1; 9000]));
            }
            Box::new(KitChange {
                samples: next.samples.clone(),
                names: next.sample_names.clone(),
                pads: vec![(round, next.pads[round].clone())],
                warps: Some(Box::new(WarpSet::build(&next, &tempos))),
            })
        })
        .collect();
    null.pull_into(&mut out);

    let mut changes = changes.into_iter();
    let n = counted(|| {
        for round in 0..6 {
            for pad in 0..16 {
                ctl.hit(pad, 100);
            }
            null.pull_into(&mut out);
            ctl.send(Command::Kit(changes.next().unwrap()));
            ctl.send(Command::slices(round, &[0.0, 0.3, 0.6]));
            ctl.send(Command::Levels {
                full: round % 2 == 0,
                sixteen: mpc_core::levels::SixteenLevels {
                    on: round % 3 == 0,
                    ..Default::default()
                },
            });
            ctl.send(Command::HitSlice {
                pad: round as u8,
                velocity: 90,
                slice: Some(2),
            });
            null.pull_into(&mut out);
            null.pull_into(&mut out[..202]);
        }
    });
    assert_eq!(n, 0, "allocations or frees swapping the kit");
    assert_eq!(ctl.status().leaked(), 0, "every replaced kit came back");
    ctl.collect_trash();
    assert!(out.iter().any(|&x| x != 0.0));
}

#[test]
fn sending_midi_clock_does_not_allocate() {
    let (mut ctl, mut null) = NullBackend::new(Player::from_kit(kit(), 48_000), 2);
    let (clock, mut feed) = mpc_audio::clock_pair(48_000);
    clock.shared().set_enabled(true);
    null.engine_mut().set_clock_out(clock);
    null.engine_mut().set_latency(300);
    let mut out = vec![0.0f32; 4096 * 2];
    null.pull_into(&mut out);
    let n = counted(|| {
        for round in 0..40 {
            match round % 10 {
                2 => {
                    ctl.send(Command::Play { cont: false });
                }
                5 => {
                    ctl.send(Command::Bpm(97.5));
                }
                7 => {
                    ctl.send(Command::Stop);
                }
                9 => {
                    ctl.send(Command::Play { cont: true });
                }
                _ => {}
            }
            null.pull_into(&mut out[..700]);
            null.pull_into(&mut out);
            while feed.rx.pop().is_ok() {}
        }
    });
    assert_eq!(n, 0, "allocations sending clock");
    assert_eq!(feed.shared.dropped(), 0);
}

#[test]
fn sending_sequenced_pad_notes_does_not_allocate() {
    let p = project();
    let (mut ctl, mut null) = NullBackend::new(Player::new(kit(), &p, 48_000), 2);
    let (clock, mut feed) = mpc_audio::clock_pair(48_000);
    clock.shared().set_pad_notes(Some(mpc_audio::PadNotes {
        channel: 3,
        mode: mpc_core::midi_sync::PadMidiOut::Always,
    }));
    for pad in 0..16 {
        clock.shared().set_pad_note(pad, Some(36 + pad as u8));
    }
    null.engine_mut().set_clock_out(clock);
    null.engine_mut().set_latency(300);
    let mut out = vec![0.0f32; 4096 * 2];
    null.pull_into(&mut out);
    let mut notes = 0;
    let n = counted(|| {
        ctl.send(Command::Play { cont: false });
        for _ in 0..40 {
            null.pull_into(&mut out);
            while let Ok(m) = feed.rx.pop() {
                notes += usize::from(m.bytes[0] == 0x93);
            }
        }
        ctl.send(Command::Stop);
        null.pull_into(&mut out);
    });
    assert_eq!(n, 0, "allocations sending pad notes");
    assert!(notes >= 16, "{notes} notes");
    assert_eq!(feed.shared.dropped(), 0);
}

#[test]
fn sending_time_code_does_not_allocate() {
    let (mut ctl, mut null) = NullBackend::new(Player::from_kit(kit(), 48_000), 2);
    let (clock, mut feed) = mpc_audio::clock_pair(48_000);
    clock.shared().set_mtc(true);
    null.engine_mut().set_clock_out(clock);
    let mut out = vec![0.0f32; 4096 * 2];
    null.pull_into(&mut out);
    let mut quarters = 0;
    let n = counted(|| {
        ctl.send(Command::Play { cont: false });
        for round in 0..40 {
            if round == 20 {
                ctl.send(Command::Stop);
            }
            if round == 25 {
                ctl.send(Command::Play { cont: true });
            }
            null.pull_into(&mut out);
            while let Ok(m) = feed.rx.pop() {
                quarters += usize::from(m.bytes[0] == 0xF1);
            }
        }
    });
    assert_eq!(n, 0, "allocations sending time code");
    assert!(quarters > 300, "{quarters}");
    assert_eq!(feed.shared.dropped(), 0);
}

#[test]
fn previews_start_replace_stop_and_run_out_without_allocating() {
    use mpc_audio::PreviewClip;
    let player = Player::from_kit(kit(), 48_000);
    let (mut ctl, mut null) = NullBackend::new(player, 2);
    let mut out = vec![0.0f32; 512 * 2];
    let tone: Vec<f32> = (0..3000).map(|i| (i as f32 * 0.05).sin() * 0.5).collect();
    let clips: Vec<Box<PreviewClip>> = (0..4)
        .map(|k| {
            Box::new(PreviewClip::new(
                &tone,
                &tone,
                44_100,
                48_000,
                1500 + k * 700,
            ))
        })
        .collect();
    null.pull_into(&mut out);
    let mut clips = clips.into_iter();
    let n = counted(|| {
        for round in 0..4 {
            ctl.send(Command::Preview(clips.next()));
            null.pull_into(&mut out);
            if round == 2 {
                ctl.send(Command::Preview(None));
            }
            ctl.send(Command::MainVolume(0.5));
            for _ in 0..8 {
                null.pull_into(&mut out);
            }
        }
        ctl.send(Command::StopAll);
        null.pull_into(&mut out);
    });
    assert_eq!(n, 0, "allocations or frees around the preview voice");
    assert_eq!(ctl.status().leaked(), 0, "every clip came back");
    assert!(!ctl.status().previewing());
    ctl.collect_trash();
}
