//! Song playback through the callback path: play, edits to the song list while it plays,
//! entries switching at their ends, stop and continue. Nothing may allocate or free.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::sync::Arc;

use mpc_audio::{Command, NullBackend};
use mpc_core::project::{BpmMode, NoteEvent, Project};
use mpc_core::{Kit, PadParams, Player, Sample};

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
    let noise: Vec<f32> = (0..4_000u32)
        .map(|i| ((i * 7919 % 2003) as f32 / 1001.5) - 1.0)
        .collect();
    let mut kit = Kit {
        samples: vec![Arc::new(Sample::mono(44_100, noise))],
        sample_names: vec!["n".into()],
        ..Kit::default()
    };
    for (p, pad) in kit.pads.iter_mut().enumerate().take(4) {
        *pad = PadParams {
            sample: Some(0),
            semi: p as f64,
            note_on: p == 3,
            ..PadParams::default()
        };
    }
    kit
}

/// Three short sequences at their own tempos, played as a song of five entries.
fn project() -> Project {
    let mut p = Project::new("t");
    p.bpm_mode = BpmMode::Seq;
    p.time_sig = [1, 4];
    for (i, bpm) in [(0, 290.0), (1, 241.5), (2, 300.0)] {
        let s = &mut p.sequences[i];
        s.bars = 1;
        s.bpm = bpm;
        for k in 0..4u32 {
            s.insert(NoteEvent::new(k * 240, (k + i as u32) as u8 % 4, 100, 400));
        }
    }
    p.song = vec![0, 1, 0, 2, 2];
    p
}

#[test]
fn song_playback_does_not_allocate() {
    assert!(
        counted(|| drop(std::hint::black_box(vec![1u8; 8]))) > 0,
        "counter works"
    );
    let (mut ctl, mut null) = NullBackend::new(Player::new(kit(), &project(), 48_000), 2);
    let mut out = vec![0.0f32; 1024 * 2];
    null.pull_into(&mut out);
    let edits = [vec![2, 1], vec![0, 1, 2, 1, 0, 2], vec![]];
    let mut edits = edits.into_iter();
    let mut entries = Vec::with_capacity(128);

    let n = counted(|| {
        ctl.send(Command::PlaySong { from: 1 });
        for round in 0..120 {
            if round % 30 == 29
                && let Some(song) = edits.next()
            {
                ctl.send(Command::Song(song));
            }
            if round == 100 {
                ctl.send(Command::Stop);
                ctl.send(Command::Play { cont: true });
            }
            if round == 110 {
                ctl.send(Command::Select(2));
            }
            null.pull_into(&mut out[..600]);
            null.pull_into(&mut out);
            if entries.len() < entries.capacity() {
                entries.push(ctl.status().song_pos());
            }
        }
        ctl.send(Command::Stop);
        null.pull_into(&mut out);
    });
    assert_eq!(n, 0, "allocations in the song path");
    assert_eq!(ctl.status().leaked(), 0);
    assert_eq!(ctl.status().song_pos(), None);
    assert!(
        entries.iter().filter_map(|e| *e).collect::<Vec<_>>().len() > 50,
        "{entries:?}"
    );
    assert!(edits.next().is_none(), "every edit was sent");
    ctl.collect_trash();
}

#[test]
fn the_song_position_is_published() {
    let (mut ctl, mut null) = NullBackend::new(Player::new(kit(), &project(), 48_000), 2);
    let mut out = vec![0.0f32; 512 * 2];
    assert_eq!(ctl.status().song_pos(), None);
    ctl.send(Command::PlaySong { from: 3 });
    null.pull_into(&mut out);
    assert_eq!(ctl.status().song_pos(), Some(3));
    assert_eq!(ctl.status().transport().sequence, 2);
    let mut seen = vec![3];
    for _ in 0..400 {
        null.pull_into(&mut out);
        let p = ctl.status().song_pos().unwrap();
        if seen.last() != Some(&p) {
            seen.push(p);
        }
    }
    assert_eq!(
        &seen[..4],
        &[3, 4, 0, 1],
        "entries in order, then from the top"
    );
    ctl.send(Command::Song(vec![]));
    null.pull_into(&mut out);
    assert_eq!(ctl.status().song_pos(), None);
    assert!(
        ctl.status().transport().playing,
        "an emptied song keeps the sequence looping"
    );
    ctl.collect_trash();
}
