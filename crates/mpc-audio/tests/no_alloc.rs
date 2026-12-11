use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::sync::Arc;

use mpc_audio::{NullBackend, write_converted};
use mpc_core::{Kit, Mixer, PadParams, Sample};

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
fn the_callback_path_does_not_allocate() {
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
            semi: p as f32 - 8.0,
            ..PadParams::default()
        };
    }
    assert!(
        counted(|| drop(std::hint::black_box(vec![1u8; 8]))) > 0,
        "counter works"
    );
    let (mut ctl, mut null) = NullBackend::new(Mixer::new(kit, 48_000), 2);
    let mut out = vec![0.0f32; 4096 * 2];
    let mut scratch = vec![0.0f32; 256 * 2];
    let mut data = vec![0i16; 1000 * 2];
    null.pull_into(&mut out);

    let n = counted(|| {
        for round in 0..50 {
            for pad in 0..16 {
                ctl.hit(pad, (round * 7 % 127) as u8 + 1);
            }
            null.pull_into(&mut out[..512]);
            null.pull_into(&mut out);
        }
    });
    assert_eq!(n, 0, "allocations in the callback path");
    assert!(out.iter().any(|&x| x != 0.0));

    let (mut ctl, mut engine) = mpc_audio::engine_pair(Mixer::new(Kit::default(), 48_000));
    ctl.hit(0, 100);
    let n = counted(|| write_converted(&mut engine, &mut scratch, &mut data, 2));
    assert_eq!(n, 0, "allocations converting to i16");
}
