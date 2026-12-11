use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::sync::Arc;

use mpc_audio::{Command, NullBackend, write_converted};
use mpc_core::project::{AutoEvent, AutoParam, BpmMode, Metronome, NoteEvent, Project};
use mpc_core::seq::{SeqConfig, SeqData};
use mpc_core::timing::Division;
use mpc_core::{FilterType, Kit, PadParams, Player, Sample, Warp, WarpMode, WarpSet};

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
    for p in 0..16 {
        kit.pads[p] = PadParams {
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
}
