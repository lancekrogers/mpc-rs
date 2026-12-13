//! The engine bench: the device callback body, timed one callback at a time with no device.

use std::time::Instant;

use super::load;
use super::stats::{Summary, budget_us};
use crate::engine::MAX_BLOCK;
use crate::output::write_converted;

/// Counts allocations made while `f` runs on this thread; None when it cannot count.
pub trait AllocCounter {
    fn count(&mut self, f: &mut dyn FnMut()) -> Option<usize>;
}

/// For builds without a counting allocator.
pub struct NotCounted;

impl AllocCounter for NotCounted {
    fn count(&mut self, f: &mut dyn FnMut()) -> Option<usize> {
        f();
        None
    }
}

#[derive(Debug, Clone)]
pub struct EngineOpts {
    pub rate: u32,
    pub block: usize,
    pub seconds: f64,
    /// Rendered first and not timed, so the session is already dense.
    pub warmup_seconds: f64,
    pub knob_fx: String,
    pub channels: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EngineReport {
    pub rate: u32,
    pub block: usize,
    pub summary: Summary,
    /// Allocations and frees inside the timed callbacks; None when not counted.
    pub allocations: Option<usize>,
    pub voices_min: u32,
    pub voices_mean: f64,
    pub voices_max: u32,
    /// Loudest rendered sample: the load made sound.
    pub peak: f32,
    pub warp_misses: u64,
    pub dropped_commands: u64,
    /// Pad FX engaged at the end, the Flex Beat pad selected, and the compressor's
    /// deepest gain reduction: the effects were running.
    pub pad_fx_active: usize,
    pub flex_pad: usize,
    pub reduction_db: f64,
}

/// Renders `seconds` of the loaded session in `block`-frame callbacks and times each one.
pub fn run(opts: &EngineOpts, counter: &mut dyn AllocCounter) -> Result<EngineReport, String> {
    if opts.block == 0 || opts.block > MAX_BLOCK * 4 {
        return Err(format!("block must be 1 to {}", MAX_BLOCK * 4));
    }
    let channels = opts.channels.max(1);
    let (mut driver, mut engine) = load::build(opts.rate, &opts.knob_fx)?;
    let mut scratch = vec![0.0f32; MAX_BLOCK * channels];
    let mut data = vec![0.0f32; opts.block * channels];
    let callbacks = |s: f64| (s * opts.rate as f64 / opts.block as f64).ceil() as usize;
    let (warm, timed) = (
        callbacks(opts.warmup_seconds),
        callbacks(opts.seconds).max(1),
    );
    let mut ns = Vec::with_capacity(timed);
    let mut voices = Vec::with_capacity(timed);
    let mut allocations = Some(0usize);
    let mut peak = 0.0f32;
    let mut frames = 0u64;
    let mut reduction = 0.0f64;
    let latency = opts.block as u32;
    for i in 0..warm + timed {
        driver.tick(frames);
        let mut callback = || {
            engine.set_latency(latency);
            write_converted(&mut engine, &mut scratch, &mut data, channels);
        };
        let start = Instant::now();
        let counted = counter.count(&mut callback);
        let took = start.elapsed().as_nanos() as u64;
        frames += opts.block as u64;
        let status = engine.status();
        let (l, r) = status.take_peaks();
        if i >= warm {
            ns.push(took);
            voices.push(status.active_voices());
            peak = peak.max(l).max(r);
            reduction = reduction.max(status.reduction_db().abs());
            allocations = match (allocations, counted) {
                (Some(a), Some(c)) => Some(a + c),
                _ => None,
            };
        }
    }
    let status = driver.controller().status();
    let fx = engine.player().mixer().fx();
    let summary = Summary::of(&mut ns, budget_us(opts.block, opts.rate));
    Ok(EngineReport {
        rate: opts.rate,
        block: opts.block,
        summary,
        allocations,
        voices_min: voices.iter().copied().min().unwrap_or(0),
        voices_mean: voices.iter().map(|&v| v as f64).sum::<f64>() / voices.len().max(1) as f64,
        voices_max: voices.iter().copied().max().unwrap_or(0),
        peak,
        warp_misses: status.warp_misses(),
        dropped_commands: status.dropped_commands(),
        pad_fx_active: fx.map_or(0, |f| f.pad_fx().state().active.len()),
        flex_pad: fx.map_or(0, |f| f.flex_beat().pad()),
        reduction_db: reduction,
    })
}
