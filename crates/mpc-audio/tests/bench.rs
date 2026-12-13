use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

use mpc_audio::bench::engine::{AllocCounter, EngineOpts, NotCounted, run};
use mpc_audio::bench::load::DEFAULT_KNOB_FX;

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

struct Counter;

impl AllocCounter for Counter {
    fn count(&mut self, f: &mut dyn FnMut()) -> Option<usize> {
        COUNT.with(|c| c.set(0));
        COUNTING.with(|c| c.set(true));
        f();
        COUNTING.with(|c| c.set(false));
        Some(COUNT.with(Cell::get))
    }
}

fn opts(rate: u32, block: usize) -> EngineOpts {
    EngineOpts {
        rate,
        block,
        seconds: 0.25,
        warmup_seconds: 0.25,
        knob_fx: DEFAULT_KNOB_FX.into(),
        channels: 2,
    }
}

#[test]
fn the_counter_sees_an_allocation() {
    let n = Counter.count(&mut || drop(std::hint::black_box(vec![1u8; 8])));
    assert!(n.unwrap() > 0);
}

#[test]
fn the_engine_bench_times_a_dense_session_without_allocating() {
    for (rate, block) in [(48_000, 64), (44_100, 256), (48_000, 512)] {
        let r = run(&opts(rate, block), &mut Counter).unwrap();
        let s = r.summary;
        let callbacks = (0.25 * rate as f64 / block as f64).ceil() as usize;
        assert_eq!(s.count, callbacks, "{block}");
        assert_eq!(
            r.allocations,
            Some(0),
            "allocations in the callback at {block}"
        );
        assert!(s.mean_us > 0.0 && s.p50_us > 0.0, "{s:?}");
        assert!(s.p50_us <= s.p99_us && s.p99_us <= s.p999_us && s.p999_us <= s.max_us);
        assert!(s.over_budget <= s.over_half && s.over_half <= s.count);
        assert!((s.budget_us - block as f64 * 1e6 / rate as f64).abs() < 1e-6);
        assert!(
            r.voices_min >= 16,
            "voices {}..{}",
            r.voices_min,
            r.voices_max
        );
        assert!(r.voices_max <= mpc_core::MAX_VOICES as u32);
        assert!(r.peak > 0.05, "the session made sound: {}", r.peak);
        assert_eq!((r.warp_misses, r.dropped_commands), (0, 0));
        assert_eq!(r.pad_fx_active, 4, "four Pad FX engaged");
        assert_eq!(r.flex_pad, 4, "Flex Beat on its pad");
        assert!(
            r.reduction_db > 0.5,
            "the compressor worked: {}",
            r.reduction_db
        );
    }
}

#[test]
fn a_bench_without_a_counter_says_so_and_bad_options_are_refused() {
    let r = run(&opts(48_000, 128), &mut NotCounted).unwrap();
    assert_eq!(r.allocations, None);
    assert!(run(&opts(48_000, 0), &mut NotCounted).is_err());
    let mut bad = opts(48_000, 128);
    bad.knob_fx = "Nope".into();
    assert!(run(&bad, &mut NotCounted).unwrap_err().contains("Knob FX"));
}
