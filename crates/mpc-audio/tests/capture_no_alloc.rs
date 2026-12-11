use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::sync::Arc;

use mpc_audio::fake::FakeInputs;
use mpc_audio::{Capture, InputFeed, InputShared, InputSpec, Source, engine_pair};
use mpc_core::record::RecConfig;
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

fn tone(frames: usize, channels: usize) -> Vec<f32> {
    (0..frames * channels)
        .map(|i| ((i / channels) as f32 * 0.13).sin() * 0.5)
        .collect()
}

#[test]
fn the_input_callback_does_not_allocate_even_when_the_ring_is_full() {
    let (tx, _rx) = rtrb::RingBuffer::new(4_096);
    let shared = Arc::new(InputShared::default());
    let mut f32_feed = InputFeed::new(tx, 2, shared.clone());
    let (tx, _rx2) = rtrb::RingBuffer::new(4_096);
    let mut i16_feed = InputFeed::new(tx, 1, shared.clone());
    let a = tone(512, 2);
    let b: Vec<i16> = tone(512, 1).iter().map(|v| (v * 30_000.0) as i16).collect();
    let n = counted(|| {
        for _ in 0..20 {
            f32_feed.write(&a);
            i16_feed.write(&b);
        }
    });
    assert_eq!(n, 0, "allocations in the input callback");
    assert!(shared.dropped_frames() > 0, "the full-ring path ran");
}

#[test]
fn the_output_tap_does_not_allocate_while_monitoring_or_resampling() {
    let (host, ctl) = FakeInputs::new(&["In"], None, 48_000, 2);
    let mut cap = Capture::new(Box::new(host), RecConfig::default());
    cap.select(&InputSpec::Name("In".into())).unwrap();
    let (_pads, mut engine) = engine_pair(Player::from_kit(Kit::default(), 44_100));
    engine.set_tap(cap.output_tap(44_100));
    cap.set_monitor(true).unwrap();
    let block = tone(480, 2);
    for _ in 0..200 {
        ctl.feed(&block);
        cap.pump();
    }
    let mut out = vec![0.0f32; 512 * 2];
    let n = counted(|| {
        for _ in 0..100 {
            engine.process(&mut out, 2);
        }
    });
    assert_eq!(n, 0, "allocations mixing the monitor");
    let st = cap.status();
    assert!(st.monitor_skipped > 0 && st.monitor_underruns > 0, "{st:?}");

    let mut kit = Kit {
        samples: vec![Arc::new(Sample::mono(44_100, tone(20_000, 1)))],
        sample_names: vec!["t".into()],
        ..Kit::default()
    };
    kit.pads[0] = PadParams {
        sample: Some(0),
        ..PadParams::default()
    };
    let (host, _ctl) = FakeInputs::new(&[], None, 48_000, 2);
    let mut cap = Capture::new(Box::new(host), RecConfig::default());
    cap.set_source(Source::Resample).unwrap();
    let (mut pads, mut engine) = engine_pair(Player::from_kit(kit, 44_100));
    engine.set_tap(cap.output_tap(44_100));
    cap.arm().unwrap();
    pads.hit(0, 100);
    let n = counted(|| {
        for _ in 0..200 {
            engine.process(&mut out, 2);
        }
    });
    assert_eq!(n, 0, "allocations feeding the resample ring");
    assert!(cap.status().resample_dropped > 0, "the full-ring path ran");
}

#[test]
fn the_output_tap_does_not_allocate_while_listening_for_recall() {
    let (host, _ctl) = FakeInputs::new(&[], None, 48_000, 2);
    let mut cap = Capture::new(Box::new(host), RecConfig::default());
    cap.set_source(Source::Resample).unwrap();
    let (_pads, mut engine) = engine_pair(Player::from_kit(Kit::default(), 44_100));
    engine.set_tap(cap.output_tap(44_100));
    cap.set_listening(true).unwrap();
    let mut out = vec![0.0f32; 512 * 2];
    let n = counted(|| {
        for _ in 0..200 {
            engine.process(&mut out, 2);
        }
    });
    assert_eq!(n, 0, "allocations feeding Recall");
    assert!(
        cap.status().resample_dropped > 0,
        "the tap fed the ring while idle"
    );
}

#[test]
fn a_feed_reading_chosen_channels_does_not_allocate() {
    let (tx, _rx) = rtrb::RingBuffer::new(4_096);
    let mut feed = InputFeed::with_channels(tx, 4, [3, 1], Arc::new(InputShared::default()));
    let data = tone(512, 4);
    let n = counted(|| {
        for _ in 0..20 {
            feed.write(&data);
        }
    });
    assert_eq!(n, 0, "allocations in the input callback");
}
