//! Slice hits, 16 Levels and Full Level allocate nothing when a pad is played or rendered.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::sync::Arc;

use mpc_core::levels::{SixteenLevels, SixteenType};
use mpc_core::{FilterType, Kit, Mixer, PadParams, Sample, Warp};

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

#[test]
fn hits_with_slices_and_levels_do_not_allocate() {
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
            note_on: p % 2 == 0,
            looping: p % 4 == 0,
            pad_link: if p == 1 { 9 } else { 0 },
            warp: if p % 3 == 0 {
                Warp::Percent(130.0)
            } else {
                Warp::Off
            },
            filter_type: FilterType::ALL[p % 8],
            ..PadParams::default()
        };
    }
    let mut mixer = Mixer::new(kit, 48_000);
    for p in 0..16 {
        mixer.set_slices(p, &[0.0, 0.2, 0.5, 0.7]);
    }
    let mut l = vec![0.0f32; 1024];
    let mut r = vec![0.0f32; 1024];
    let n = counted(|| {
        for round in 0..30usize {
            mixer.set_full_level(round % 3 == 0);
            mixer.set_sixteen_levels(SixteenLevels {
                on: round % 2 == 1,
                kind: SixteenType::ALL[round % 3],
                pad: round % 16,
            });
            for pad in 0..16 {
                mixer.play(pad, 90, Some((pad + round) % 6), round % 4 == 0);
                if round % 2 == 1 {
                    mixer.release(pad);
                }
            }
            mixer.render(&mut l, &mut r);
        }
    });
    assert_eq!(n, 0, "allocations while playing");
    assert!(l.iter().any(|&x| x != 0.0));
}
