//! The loopback bench: a click train out of an output, recorded from an input joined to it
//! by a cable. Each click is stamped, when it is written, with the input frame being
//! captured at that moment, so the delay found in the recording is the time from the
//! output callback writing a click to the input capturing it.

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::time::Duration;

use cpal::traits::{HostTrait, StreamTrait};
use cpal::{FromSample, SizedSample};

use super::clicks::{self, CLICK_LEN, Detection, NoSignal};
use super::streams::{self, Clock, InBody, OutBody, StreamErrors};
use crate::input::{CpalInputs, InputHost, InputSpec, device_name, listing, resolve};

pub const MAX_CLICKS: usize = 256;

/// What the two callbacks share: the input's position in time, and the stamp of each click.
pub struct LoopShared {
    rate: f64,
    seq: AtomicU64,
    in_frames: AtomicU64,
    in_ns: AtomicU64,
    in_period: AtomicU32,
    sent: [AtomicU64; MAX_CLICKS],
    sent_count: AtomicUsize,
    /// Clicks written before the input had started.
    blind: AtomicU64,
}

impl LoopShared {
    pub fn new(rate: u32) -> LoopShared {
        LoopShared {
            rate: rate as f64,
            seq: AtomicU64::new(0),
            in_frames: AtomicU64::new(0),
            in_ns: AtomicU64::new(0),
            in_period: AtomicU32::new(0),
            sent: std::array::from_fn(|_| AtomicU64::new(0)),
            sent_count: AtomicUsize::new(0),
            blind: AtomicU64::new(0),
        }
    }

    fn input_delivered(&self, frames: u64, now_ns: u64) {
        self.seq.fetch_add(1, Ordering::AcqRel);
        let total = self.in_frames.load(Ordering::Relaxed) + frames;
        self.in_frames.store(total, Ordering::Release);
        self.in_ns.store(now_ns, Ordering::Release);
        self.in_period.store(frames as u32, Ordering::Relaxed);
        self.seq.fetch_add(1, Ordering::AcqRel);
    }

    /// The input frame being captured at `now_ns`, from its last callback and the time
    /// since; None before the input has delivered anything.
    pub fn input_now(&self, now_ns: u64) -> Option<u64> {
        for _ in 0..16 {
            let s1 = self.seq.load(Ordering::Acquire);
            if s1 % 2 == 1 {
                std::hint::spin_loop();
                continue;
            }
            let frames = self.in_frames.load(Ordering::Acquire);
            let at = self.in_ns.load(Ordering::Acquire);
            if self.seq.load(Ordering::Acquire) != s1 {
                continue;
            }
            if frames == 0 {
                return None;
            }
            let since = now_ns.saturating_sub(at) as f64 * self.rate / 1e9;
            return Some(frames + since.round() as u64);
        }
        None
    }

    /// Input frames at which each click would start with no delay.
    pub fn sent(&self) -> Vec<u64> {
        let n = self.sent_count.load(Ordering::Acquire).min(MAX_CLICKS);
        self.sent[..n]
            .iter()
            .map(|s| s.load(Ordering::Relaxed))
            .collect()
    }

    pub fn input_frames(&self) -> u64 {
        self.in_frames.load(Ordering::Acquire)
    }

    pub fn input_period(&self) -> u32 {
        self.in_period.load(Ordering::Relaxed)
    }

    pub fn blind(&self) -> u64 {
        self.blind.load(Ordering::Relaxed)
    }
}

/// The output callback: silence with a click every `period` frames, `count` times.
pub struct ClickOut {
    channels: usize,
    click: Vec<f32>,
    first: u64,
    period: u64,
    count: usize,
    frame: u64,
    shared: Arc<LoopShared>,
    clock: Clock,
}

impl ClickOut {
    pub fn new(
        channels: usize,
        level: f32,
        first: u64,
        period: u64,
        count: usize,
        shared: Arc<LoopShared>,
        clock: Clock,
    ) -> ClickOut {
        ClickOut {
            channels: channels.max(1),
            click: clicks::click(level),
            first,
            period: period.max(CLICK_LEN as u64 + 1),
            count: count.min(MAX_CLICKS),
            frame: 0,
            shared,
            clock,
        }
    }

    pub fn fill_at<T: SizedSample + FromSample<f32>>(&mut self, data: &mut [T], now_ns: u64) {
        for (i, frame) in data.chunks_exact_mut(self.channels).enumerate() {
            let f = self.frame + i as u64;
            let mut v = 0.0;
            if f >= self.first {
                let n = ((f - self.first) / self.period) as usize;
                let o = ((f - self.first) % self.period) as usize;
                if n < self.count && o < CLICK_LEN {
                    if o == 0 {
                        self.stamp(n, now_ns, i as u64);
                    }
                    v = self.click[o];
                }
            }
            frame.fill(T::from_sample_(v));
        }
        self.frame += (data.len() / self.channels) as u64;
    }

    fn stamp(&self, n: usize, now_ns: u64, offset: u64) {
        let s = &self.shared;
        match s.input_now(now_ns) {
            Some(at) => {
                s.sent[n].store(at + offset, Ordering::Relaxed);
                s.sent_count.store(n + 1, Ordering::Release);
            }
            None => {
                s.blind.fetch_add(1, Ordering::Relaxed);
            }
        }
    }
}

impl OutBody for ClickOut {
    fn fill<T: SizedSample + FromSample<f32>>(&mut self, data: &mut [T]) {
        let now = self.clock.ns();
        self.fill_at(data, now);
    }
}

/// The input callback: the first one or two channels into a ring, and the input's position.
pub struct Recorder {
    channels: usize,
    keep: usize,
    tx: rtrb::Producer<f32>,
    shared: Arc<LoopShared>,
    clock: Clock,
    dropped: Arc<AtomicU64>,
}

impl Recorder {
    pub fn new(
        channels: usize,
        tx: rtrb::Producer<f32>,
        shared: Arc<LoopShared>,
        clock: Clock,
        dropped: Arc<AtomicU64>,
    ) -> Recorder {
        let channels = channels.max(1);
        Recorder {
            channels,
            keep: channels.min(2),
            tx,
            shared,
            clock,
            dropped,
        }
    }

    pub fn keep(&self) -> usize {
        self.keep
    }

    pub fn take_at<T: SizedSample>(&mut self, data: &[T], now_ns: u64)
    where
        f32: FromSample<T>,
    {
        let frames = data.len() / self.channels;
        for frame in data.chunks_exact(self.channels) {
            for &s in &frame[..self.keep] {
                if self.tx.push(s.to_sample::<f32>()).is_err() {
                    self.dropped.fetch_add(1, Ordering::Relaxed);
                }
            }
        }
        self.shared.input_delivered(frames as u64, now_ns);
    }
}

impl InBody for Recorder {
    fn take<T: SizedSample>(&mut self, data: &[T])
    where
        f32: FromSample<T>,
    {
        let now = self.clock.ns();
        self.take_at(data, now);
    }
}

/// Finds the clicks in each kept channel of an interleaved recording; the channel with the
/// most clicks found wins. Errors say why nothing came back, preferring a channel that had
/// sound.
pub fn analyse(
    rec: &[f32],
    keep: usize,
    level: f32,
    sent: &[u64],
    search: usize,
) -> Result<(usize, Detection), NoSignal> {
    let keep = keep.max(1);
    let mut best: Option<(usize, Detection)> = None;
    let mut why: Option<NoSignal> = None;
    for ch in 0..keep {
        let mono: Vec<f32> = rec.iter().skip(ch).step_by(keep).copied().collect();
        match clicks::detect(&mono, level, sent, search) {
            Ok(d) => {
                if best
                    .as_ref()
                    .is_none_or(|(_, b)| d.delays.len() > b.delays.len())
                {
                    best = Some((ch, d));
                }
            }
            Err(e) => {
                if why.is_none() || matches!(e, NoSignal::NoClicks { .. }) {
                    why = Some(e);
                }
            }
        }
    }
    best.ok_or_else(|| why.unwrap_or(NoSignal::Silent { rms_db: -240.0 }))
}

#[derive(Debug, Clone)]
pub struct LoopOpts {
    pub output: Option<String>,
    /// As `--input` takes it: a name, an id, `default` or an index.
    pub input: Option<String>,
    pub rate: Option<u32>,
    pub block: Option<u32>,
    pub clicks: usize,
    pub level_db: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LoopReport {
    pub output: String,
    pub input: String,
    pub rate: u32,
    pub out_buffer: Option<u32>,
    pub in_buffer: Option<u32>,
    /// The input callback's size as it ran.
    pub in_period: u32,
    pub channel: usize,
    pub result: Result<Detection, NoSignal>,
    pub sent: usize,
    pub blind: u64,
    pub xruns: u64,
    pub other_errors: u64,
    pub dropped: u64,
}

fn input_device(spec: Option<&str>) -> Result<cpal::Device, String> {
    let spec = spec
        .and_then(InputSpec::parse)
        .unwrap_or(InputSpec::Default);
    if spec == InputSpec::Default {
        return cpal::default_host()
            .default_input_device()
            .ok_or_else(|| "no default input device".into());
    }
    let listed = CpalInputs.devices().map_err(|e| e.to_string())?;
    let want = resolve(&spec, &listed, None).map_err(|e| e.to_string())?;
    listing()
        .map_err(|e| e.to_string())?
        .into_iter()
        .find(|(_, d)| d.id == want.id)
        .map(|(d, _)| d)
        .ok_or_else(|| format!("input \"{}\" went away", want.label))
}

/// Plays the click train and records it back. Only for a person at the machine: it opens
/// an output (and makes sound through it) and an input.
pub fn run(opts: &LoopOpts, note: &mut dyn FnMut(&str)) -> Result<LoopReport, String> {
    let out_dev = streams::output_device(opts.output.as_deref())?;
    let in_dev = input_device(opts.input.as_deref())?;
    let (out_cfg, out_fmt) = streams::config(&out_dev, opts.rate, opts.block, false)?;
    let rate = out_cfg.sample_rate;
    let (in_cfg, in_fmt) = streams::config(&in_dev, Some(rate), opts.block, true)?;
    let level = 10f32.powf(opts.level_db.min(-6.0) as f32 / 20.0);
    let clock = Clock::new();
    let shared = Arc::new(LoopShared::new(rate));
    let errors = Arc::new(StreamErrors::default());
    let dropped = Arc::new(AtomicU64::new(0));
    let (tx, mut rx) = rtrb::RingBuffer::new(rate as usize * 4);
    let recorder = Recorder::new(
        in_cfg.channels as usize,
        tx,
        shared.clone(),
        clock,
        dropped.clone(),
    );
    let keep = recorder.keep();
    let input = streams::build_input(&in_dev, &in_cfg, in_fmt, recorder, errors.clone())?;
    input.play().map_err(|e| e.to_string())?;
    let mut rec: Vec<f32> = Vec::new();
    let waited = clock.ns();
    while shared.input_frames() == 0 {
        if clock.ns() - waited > 3_000_000_000 {
            return Err(
                "the input never delivered audio (is it in use, or the wrong device?)".into(),
            );
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    let period = rate as u64 / 4;
    let count = opts.clicks.clamp(3, MAX_CLICKS);
    let body = ClickOut::new(
        out_cfg.channels as usize,
        level,
        rate as u64 / 2,
        period,
        count,
        shared.clone(),
        clock,
    );
    let output = streams::build_output(&out_dev, &out_cfg, out_fmt, body, errors.clone())?;
    note(&format!(
        "{} clicks at {:.0} dBFS, one every 250 ms, {rate} Hz",
        count,
        20.0 * level.log10()
    ));
    let (out_buffer, in_buffer) = (output.buffer_size().ok(), input.buffer_size().ok());
    output.play().map_err(|e| e.to_string())?;
    let end = clock.ns() + ((0.5 + count as f64 * 0.25 + 0.6) * 1e9) as u64;
    while clock.ns() < end {
        std::thread::sleep(Duration::from_millis(10));
        while let Ok(s) = rx.pop() {
            rec.push(s);
        }
    }
    drop(output);
    drop(input);
    while let Ok(s) = rx.pop() {
        rec.push(s);
    }
    let sent = shared.sent();
    let search = (period as f64 * 0.8) as usize;
    let analysed = analyse(&rec, keep, level, &sent, search);
    Ok(LoopReport {
        output: device_name(&out_dev),
        input: device_name(&in_dev),
        rate,
        out_buffer,
        in_buffer,
        in_period: shared.input_period(),
        channel: analysed.as_ref().map_or(0, |(c, _)| *c),
        result: analysed.map(|(_, d)| d),
        sent: sent.len(),
        blind: shared.blind(),
        xruns: errors.xruns(),
        other_errors: errors.other(),
        dropped: dropped.load(Ordering::Relaxed),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Runs both bodies on one frame clock: the output callback every `po` frames and the
    /// input every `pi`. What the output writes at frame `f` plays at `f + buffered + k` and
    /// comes into the input `analog` frames later, with a little noise.
    fn simulate(
        po: usize,
        pi: usize,
        buffered: usize,
        analog: usize,
        gain: f32,
    ) -> (Vec<f32>, usize, Vec<u64>) {
        let rate = 48_000u32;
        let shared = Arc::new(LoopShared::new(rate));
        let (tx, mut rx) = rtrb::RingBuffer::new(1 << 20);
        let dropped = Arc::new(AtomicU64::new(0));
        let mut rec_body = Recorder::new(2, tx, shared.clone(), Clock::new(), dropped);
        let mut out_body = ClickOut::new(2, 0.1, 4_000, 12_000, 12, shared.clone(), Clock::new());
        let total = 4_000 + 13 * 12_000;
        let mut air = vec![0.0f32; total + buffered + analog + po + 1];
        let mut noise = 1u32;
        let mut out = vec![0.0f32; po * 2];
        let mut inp = vec![0.0f32; pi * 2];
        let ns = |f: usize| (f as u64 * 1_000_000_000) / rate as u64;
        for f in 0..total {
            if f > 0 && f % pi == 0 {
                for (k, frame) in inp.as_chunks_mut::<2>().0.iter_mut().enumerate() {
                    let j = f - pi + k;
                    noise = noise.wrapping_mul(1_103_515_245).wrapping_add(12_345);
                    let n = ((noise >> 16) as f32 / 32_768.0 - 1.0) * 0.001;
                    let v = if j >= analog {
                        air[j - analog] * gain
                    } else {
                        0.0
                    } + n;
                    frame[0] = v;
                    frame[1] = n;
                }
                rec_body.take_at(&inp, ns(f));
            }
            if f % po == 0 {
                out_body.fill_at(&mut out, ns(f));
                for (k, frame) in out.as_chunks::<2>().0.iter().enumerate() {
                    air[f + buffered + k] = frame[0];
                }
            }
        }
        let rec: Vec<f32> = std::iter::from_fn(|| rx.pop().ok()).collect();
        (rec, 2, shared.sent())
    }

    #[test]
    fn the_delay_through_a_simulated_cable_is_the_output_buffering_plus_the_analog_path() {
        for (po, pi, buffered, analog) in
            [(256, 256, 512, 37), (128, 192, 384, 90), (512, 64, 1024, 5)]
        {
            let (rec, keep, sent) = simulate(po, pi, buffered, analog, 0.5);
            assert_eq!(sent.len(), 12);
            let (ch, d) = analyse(&rec, keep, 0.1, &sent, 9_600).unwrap();
            assert_eq!(ch, 0);
            let want = (buffered + analog) as i64;
            assert!(
                (d.median - want).abs() <= 1,
                "{po}/{pi}: {} vs {want}",
                d.median
            );
            assert!(d.max - d.min <= 2, "{d:?}");
        }
    }

    #[test]
    fn a_missing_cable_is_reported_as_no_signal() {
        let (rec, keep, sent) = simulate(256, 256, 512, 37, 0.0);
        let err = analyse(&rec, keep, 0.1, &sent, 9_600).unwrap_err();
        assert!(matches!(err, NoSignal::NoClicks { .. }), "{err:?}");
        let zeros = vec![0.0f32; rec.len()];
        let err = analyse(&zeros, keep, 0.1, &sent, 9_600).unwrap_err();
        assert!(matches!(err, NoSignal::Silent { .. }), "{err:?}");
    }

    #[test]
    fn clicks_before_the_input_starts_are_not_stamped() {
        let shared = Arc::new(LoopShared::new(48_000));
        let mut out = ClickOut::new(1, 0.1, 0, 1_000, 3, shared.clone(), Clock::new());
        let mut buf = vec![0.0f32; 4_000];
        out.fill_at(&mut buf, 0);
        assert_eq!(shared.blind(), 3);
        assert!(shared.sent().is_empty());
        assert!(buf.iter().any(|&v| v != 0.0) && buf[200] == 0.0);
    }
}
