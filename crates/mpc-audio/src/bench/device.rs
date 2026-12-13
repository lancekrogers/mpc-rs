//! The device bench: the loaded engine in a real output stream, rendered in full and then
//! written to the device as silence, with each callback's start and length recorded.

use std::sync::Arc;
use std::time::Duration;

use cpal::traits::StreamTrait;
use cpal::{FromSample, SizedSample};

use super::load::{self, Driver};
use super::stats::{Summary, budget_us};
use super::streams::{self, Clock, OutBody, StreamErrors};
use crate::engine::{Engine, MAX_BLOCK};
use crate::output::write_converted;

/// One callback as the stream ran it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Callback {
    pub start_ns: u64,
    pub took_ns: u64,
    pub frames: u32,
}

/// The output callback: renders the engine at full level into a scratch buffer, converts
/// it to the device format as the app does, then overwrites the device buffer with
/// silence. Records the callback into a ring the bench drains; never allocates or locks.
pub struct DeviceBody {
    engine: Engine,
    scratch: Vec<f32>,
    channels: usize,
    clock: Clock,
    log: rtrb::Producer<Callback>,
}

impl DeviceBody {
    pub fn new(
        engine: Engine,
        channels: usize,
        clock: Clock,
        log: rtrb::Producer<Callback>,
    ) -> Self {
        let channels = channels.max(1);
        DeviceBody {
            engine,
            scratch: vec![0.0; MAX_BLOCK * channels],
            channels,
            clock,
            log,
        }
    }

    pub fn engine(&self) -> &Engine {
        &self.engine
    }

    pub fn fill<T: SizedSample + FromSample<f32>>(&mut self, data: &mut [T]) {
        let start = self.clock.ns();
        let frames = data.len() / self.channels;
        self.engine.set_latency(frames as u32);
        write_converted(&mut self.engine, &mut self.scratch, data, self.channels);
        streams::silence(data);
        let took_ns = self.clock.ns().saturating_sub(start);
        let _ = self.log.push(Callback {
            start_ns: start,
            took_ns,
            frames: frames as u32,
        });
    }
}

impl OutBody for DeviceBody {
    fn fill<T: SizedSample + FromSample<f32>>(&mut self, data: &mut [T]) {
        DeviceBody::fill(self, data)
    }
}

#[derive(Debug, Clone)]
pub struct DeviceOpts {
    /// An id or label from the listing; None for the default output.
    pub device: Option<String>,
    pub rate: Option<u32>,
    pub block: u32,
    pub seconds: f64,
    pub knob_fx: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DeviceReport {
    pub device: String,
    pub rate: u32,
    pub channels: u16,
    pub format: String,
    pub requested_block: u32,
    /// What the stream reports its buffer to be, where the host says.
    pub stream_buffer: Option<u32>,
    pub frames_min: u32,
    pub frames_max: u32,
    pub callbacks: usize,
    /// Time inside the callback, against the budget of the most common callback size.
    pub summary: Summary,
    pub interval: Intervals,
    pub xruns: u64,
    pub other_errors: u64,
    pub lost: u64,
    pub voices_mean: f64,
    pub voices_max: u32,
    /// Callbacks the log had no room for (the bench's own reader fell behind).
    pub unlogged: u64,
}

/// Spacing between callback starts.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Intervals {
    pub nominal_us: f64,
    pub mean_us: f64,
    /// Standard deviation of the spacing: callback jitter.
    pub jitter_us: f64,
    pub p99_us: f64,
    pub max_us: f64,
    /// Starts more than 1.5 periods after the one before.
    pub late: usize,
}

impl Intervals {
    pub fn of(log: &[Callback], nominal_us: f64) -> Intervals {
        let gaps: Vec<u64> = log
            .windows(2)
            .map(|w| w[1].start_ns.saturating_sub(w[0].start_ns))
            .collect();
        if gaps.is_empty() {
            return Intervals {
                nominal_us,
                ..Intervals::default()
            };
        }
        let us: Vec<f64> = gaps.iter().map(|&g| g as f64 / 1000.0).collect();
        let mean = us.iter().sum::<f64>() / us.len() as f64;
        let var = us.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / us.len() as f64;
        let mut sorted = gaps;
        let s = Summary::of(&mut sorted, nominal_us);
        Intervals {
            nominal_us,
            mean_us: mean,
            jitter_us: var.sqrt(),
            p99_us: s.p99_us,
            max_us: s.max_us,
            late: us.iter().filter(|&&v| v > nominal_us * 1.5).count(),
        }
    }
}

/// The most common callback size in the log.
fn usual_frames(log: &[Callback]) -> u32 {
    let mut sizes: Vec<u32> = log.iter().map(|c| c.frames).collect();
    sizes.sort_unstable();
    let mut best = (0, 0usize);
    let mut i = 0;
    while i < sizes.len() {
        let j = sizes[i..].iter().take_while(|&&s| s == sizes[i]).count();
        if j > best.1 {
            best = (sizes[i], j);
        }
        i += j;
    }
    best.0
}

/// Summarises a run's callback log.
pub fn summarise(log: &[Callback], rate: u32) -> (Summary, Intervals, u32, u32) {
    let frames = usual_frames(log);
    let budget = budget_us(frames as usize, rate);
    let mut took: Vec<u64> = log.iter().map(|c| c.took_ns).collect();
    let summary = Summary::of(&mut took, budget);
    let min = log.iter().map(|c| c.frames).min().unwrap_or(0);
    let max = log.iter().map(|c| c.frames).max().unwrap_or(0);
    (summary, Intervals::of(log, budget), min, max)
}

fn pump(
    driver: &mut Driver,
    engine_frames: u64,
    log: &mut rtrb::Consumer<Callback>,
    into: &mut Vec<Callback>,
) {
    driver.tick(engine_frames);
    while let Ok(c) = log.pop() {
        into.push(c);
    }
}

/// Opens the output and runs the loaded engine through it, silent, for `seconds`.
/// Only for a person at the machine: it opens a real device.
pub fn run(opts: &DeviceOpts, note: &mut dyn FnMut(&str)) -> Result<DeviceReport, String> {
    let device = streams::output_device(opts.device.as_deref())?;
    let label = crate::input::device_name(&device);
    let (config, format) = streams::config(&device, opts.rate, Some(opts.block), false)?;
    let (mut driver, engine) = load::build(config.sample_rate, &opts.knob_fx)?;
    let status = engine.status().clone();
    let clock = Clock::new();
    let expected = (opts.seconds * config.sample_rate as f64 / 16.0) as usize + 1024;
    let (tx, mut rx) = rtrb::RingBuffer::new(65_536);
    let body = DeviceBody::new(engine, config.channels as usize, clock, tx);
    let errors = Arc::new(StreamErrors::default());
    let stream = streams::build_output(&device, &config, format, body, errors.clone())?;
    let stream_buffer = stream.buffer_size().ok();
    note(&format!(
        "{label}: {} Hz, {} ch, {format}, asked {} frames, stream reports {}",
        config.sample_rate,
        config.channels,
        opts.block,
        stream_buffer.map_or("nothing".into(), |b| format!("{b} frames")),
    ));
    stream.play().map_err(|e| e.to_string())?;
    let mut log = Vec::with_capacity(expected);
    let mut voices = Vec::new();
    let end = clock.ns() + (opts.seconds * 1e9) as u64;
    let mut next_note = clock.ns() + 10_000_000_000;
    while clock.ns() < end {
        std::thread::sleep(Duration::from_millis(5));
        pump(&mut driver, status.frames(), &mut rx, &mut log);
        voices.push(status.active_voices());
        if clock.ns() >= next_note {
            note(&format!(
                "{:.0} s: {} callbacks, {} xruns",
                clock.ns() as f64 / 1e9,
                log.len(),
                errors.xruns()
            ));
            next_note += 10_000_000_000;
        }
    }
    drop(stream);
    pump(&mut driver, status.frames(), &mut rx, &mut log);
    let callbacks = status.callbacks();
    let (summary, interval, frames_min, frames_max) = summarise(&log, config.sample_rate);
    Ok(DeviceReport {
        device: label,
        rate: config.sample_rate,
        channels: config.channels,
        format: format.to_string(),
        requested_block: opts.block,
        stream_buffer,
        frames_min,
        frames_max,
        callbacks: log.len(),
        summary,
        interval,
        xruns: errors.xruns(),
        other_errors: errors.other(),
        lost: errors.lost(),
        voices_mean: voices.iter().map(|&v| v as f64).sum::<f64>() / voices.len().max(1) as f64,
        voices_max: voices.iter().copied().max().unwrap_or(0),
        unlogged: callbacks.saturating_sub(log.len() as u64),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn body() -> (DeviceBody, rtrb::Consumer<Callback>, Driver) {
        let (driver, engine) = load::build(48_000, load::DEFAULT_KNOB_FX).unwrap();
        let (tx, rx) = rtrb::RingBuffer::new(256);
        (DeviceBody::new(engine, 2, Clock::new(), tx), rx, driver)
    }

    #[test]
    fn the_device_gets_silence_while_the_engine_renders_at_full_level() {
        let (mut b, mut rx, mut driver) = body();
        let mut f = vec![1.0f32; 128 * 2];
        let mut u = vec![7u16; 96 * 2];
        let mut peak = 0.0f32;
        for i in 0..40 {
            driver.tick(b.engine().status().frames());
            if i % 2 == 0 {
                b.fill(&mut f);
                assert!(f.iter().all(|&x| x == 0.0));
            } else {
                b.fill(&mut u);
                assert!(u.iter().all(|&x| x == 32_768));
            }
            let (l, r) = b.engine().status().take_peaks();
            peak = peak.max(l).max(r);
        }
        assert!(peak > 0.01, "the engine rendered sound: {peak}");
        let log: Vec<Callback> = std::iter::from_fn(|| rx.pop().ok()).collect();
        assert_eq!(log.len(), 40);
        assert_eq!((log[0].frames, log[1].frames), (128, 96));
        assert!(log.windows(2).all(|w| w[1].start_ns >= w[0].start_ns));
    }

    #[test]
    fn late_callbacks_and_jitter_come_from_the_starts() {
        let mut log: Vec<Callback> = (0..100)
            .map(|i| Callback {
                start_ns: i * 1_000_000,
                took_ns: 100_000,
                frames: 48,
            })
            .collect();
        for c in log.iter_mut().skip(50) {
            c.start_ns += 2_000_000;
        }
        let (s, iv, min, max) = summarise(&log, 48_000);
        assert_eq!((min, max), (48, 48));
        assert_eq!(s.budget_us, 1000.0);
        assert_eq!(s.over_half, 0);
        assert_eq!(iv.late, 1);
        assert_eq!(iv.max_us, 3000.0);
        assert!(iv.jitter_us > 0.0 && iv.mean_us > 1000.0);
    }
}
