use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

use mpc_core::recall::RecallRing;
use mpc_core::record::{Finished, MeterReading, PeakMeter, RecConfig, RecState, Recorder, Take};
use mpc_core::record_source::InputChannels;
use mpc_core::resample::StreamResampler;

use crate::input::{
    CaptureError, InputDevice, InputFeed, InputHost, InputShared, InputSpec, resolve,
};
use crate::take_writer::{Stream, WrittenTake};
use crate::tap::{CaptureTap, OutputTap, TapShared};

/// Seconds of stereo audio each ring holds between a callback and the drain.
const RING_SECONDS: usize = 1;
/// Monitored input queued beyond this is skipped, so drift cannot build latency.
const MONITOR_MAX_BACKLOG_SECONDS: f64 = 0.03;
pub const PUMP_PERIOD: Duration = Duration::from_millis(2);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    /// The chosen input device.
    Input,
    /// The engine's own output, through the output tap.
    Resample,
}

struct OpenInput {
    name: String,
    rate: u32,
    channels: u16,
    rx: rtrb::Consumer<f32>,
    shared: Arc<InputShared>,
    seen_dropped: u64,
    seen_xruns: u64,
    _stream: Box<dyn Send>,
}

struct Link {
    rate: u32,
    monitor_tx: rtrb::Producer<f32>,
    resample_rx: rtrb::Consumer<f32>,
    shared: Arc<TapShared>,
    monitor_rs: StreamResampler,
    seen_dropped: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CaptureStatus {
    pub state: RecState,
    pub source: Source,
    /// The chosen input by name.
    pub input: Option<String>,
    /// The input device is open: (rate, channels).
    pub open: Option<(u32, u16)>,
    /// Callbacks the open input has made.
    pub callbacks: u64,
    pub target_pad: usize,
    pub recorded_frames: usize,
    pub limit_frames: usize,
    pub rate: u32,
    pub monitor: bool,
    pub input_dropped_frames: u64,
    pub xruns: u64,
    pub monitor_underruns: u64,
    pub monitor_skipped: u64,
    pub resample_dropped: u64,
    /// Why the input closed or could not open.
    pub error: Option<String>,
    /// Takes are written to disk as they record (`Capture::set_take_dir`).
    pub streaming: bool,
    /// Frames lost because the disk fell behind, written as silence.
    pub disk_dropped: u64,
    /// Samples (both channels) waiting for the disk writer.
    pub disk_backlog: usize,
    /// The source is kept for Recall (`Capture::set_listening`).
    pub listening: bool,
    /// Seconds Recall would give now.
    pub recall_seconds: f64,
    /// The input's channels a take records.
    pub channels: InputChannels,
}

impl CaptureStatus {
    /// The length cap of a take, in seconds.
    pub fn cap_seconds(&self) -> f64 {
        self.limit_frames as f64 / self.rate.max(1) as f64
    }

    /// Seconds left before the cap ends the running take (the whole cap when idle).
    pub fn remaining_seconds(&self) -> f64 {
        self.limit_frames.saturating_sub(self.recorded_frames) as f64 / self.rate.max(1) as f64
    }
}

/// Sampling, off the audio thread: owns the chosen input, the recorder and the meter, and
/// drains the rings the callbacks fill. Call `pump` often (`spawn_pump` does).
pub struct Capture {
    host: Box<dyn InputHost>,
    selected: Option<InputDevice>,
    input: Option<OpenInput>,
    source: Source,
    recorder: Recorder,
    meter: PeakMeter,
    target_pad: usize,
    take_pad: usize,
    monitor: bool,
    link: Option<Link>,
    finished: VecDeque<(usize, Finished)>,
    scratch_l: Vec<f32>,
    scratch_r: Vec<f32>,
    error: Option<String>,
    stream: Option<Stream>,
    listening: bool,
    recall: Option<RecallRing>,
    channels: InputChannels,
    /// REC GAIN: the input is scaled by this before the meter, recorder and monitor.
    gain: f32,
}

impl Capture {
    pub fn new(host: Box<dyn InputHost>, config: RecConfig) -> Self {
        Self {
            host,
            selected: None,
            input: None,
            source: Source::Input,
            recorder: Recorder::new(48_000, config),
            meter: PeakMeter::new(48_000),
            target_pad: 0,
            take_pad: 0,
            monitor: false,
            gain: 1.0,
            link: None,
            finished: VecDeque::new(),
            scratch_l: Vec::new(),
            scratch_r: Vec::new(),
            error: None,
            stream: None,
            listening: false,
            recall: None,
            channels: InputChannels::default(),
        }
    }

    pub fn devices(&self) -> Result<Vec<InputDevice>, CaptureError> {
        self.host.devices()
    }

    pub fn default_device(&self) -> Option<String> {
        self.host.default_device()
    }

    /// Resolves `spec` against a fresh listing and keeps the device by id; returns its
    /// label. Nothing is opened until a take, an arm or monitoring needs it.
    pub fn select(&mut self, spec: &InputSpec) -> Result<String, CaptureError> {
        let devices = self.host.devices()?;
        let default = self.host.default_device();
        let device = resolve(spec, &devices, default.as_deref())?;
        let name = device.label.clone();
        if self.selected.as_ref().map(|d| &d.id) != Some(&device.id) {
            if self.busy() && self.source == Source::Input {
                return Err(CaptureError::Busy);
            }
            self.close_input();
            if self.source == Source::Input {
                self.recall = None;
            }
        }
        self.selected = Some(device);
        if self.listening && self.source == Source::Input {
            self.listen()?;
            self.sync_flags();
        }
        Ok(name)
    }

    /// The chosen input's label.
    pub fn selected(&self) -> Option<&str> {
        self.selected.as_ref().map(|d| d.label.as_str())
    }

    pub fn selected_device(&self) -> Option<&InputDevice> {
        self.selected.as_ref()
    }

    pub fn source(&self) -> Source {
        self.source
    }

    /// Switches between the input and resample; refused while armed or recording.
    pub fn set_source(&mut self, source: Source) -> Result<(), CaptureError> {
        if source == self.source {
            return Ok(());
        }
        if self.busy() {
            return Err(CaptureError::Busy);
        }
        self.source = source;
        self.recall = None;
        if source == Source::Resample {
            self.close_input();
        }
        if self.listening
            && let Err(e) = self.listen()
        {
            self.error = Some(e.to_string());
        }
        self.sync_flags();
        Ok(())
    }

    pub fn config(&self) -> RecConfig {
        self.recorder.config()
    }

    /// False while armed or recording.
    pub fn set_config(&mut self, config: RecConfig) -> bool {
        !self.busy() && self.recorder.set_config(config)
    }

    pub fn target_pad(&self) -> usize {
        self.target_pad
    }

    /// The pad the next take goes to (a running take keeps its own).
    pub fn set_target_pad(&mut self, pad: usize) {
        self.target_pad = pad;
    }

    pub fn state(&self) -> RecState {
        self.recorder.state()
    }

    /// REC GAIN in dB for the input (not Resample).
    pub fn set_gain_db(&mut self, db: f64) {
        self.gain = mpc_core::record::db_to_gain(db) as f32;
    }

    pub fn envelope(&self) -> &[f32] {
        self.recorder.envelope()
    }

    /// Waits for the threshold (or records at once at -96 dB), opening the input if needed.
    pub fn arm(&mut self) -> Result<(), CaptureError> {
        self.prepare()?;
        self.take_pad = self.target_pad;
        self.recorder.arm();
        self.sync_flags();
        Ok(())
    }

    /// Records from now, opening the input if needed.
    pub fn start(&mut self) -> Result<(), CaptureError> {
        self.prepare()?;
        self.take_pad = self.target_pad;
        self.recorder.start();
        self.sync_flags();
        Ok(())
    }

    /// Ends the take with what has arrived; its result arrives through `take_finished`.
    pub fn stop(&mut self) -> bool {
        self.pump();
        let stopped = self.recorder.stop();
        self.collect();
        self.sync_flags();
        stopped
    }

    pub fn cancel(&mut self) {
        self.recorder.cancel();
        self.sync_flags();
    }

    /// Mixes the input into the output (never the resample source, which would feed back).
    pub fn set_monitor(&mut self, on: bool) -> Result<(), CaptureError> {
        if on && self.source == Source::Input {
            self.open_input()?;
        }
        self.monitor = on;
        self.sync_flags();
        Ok(())
    }

    pub fn monitoring(&self) -> bool {
        self.monitor && self.source == Source::Input
    }

    /// Peak and held peak since the last call.
    pub fn meter(&mut self) -> MeterReading {
        self.meter.read()
    }

    pub fn clear_clip(&mut self) {
        self.meter.clear_clip();
    }

    /// A finished take (or a stop with nothing recorded) and the pad it was meant for.
    pub fn take_finished(&mut self) -> Option<(usize, Finished)> {
        self.finished.pop_front()
    }

    /// Closes the input device (a running input take ends with what it has).
    pub fn close_input(&mut self) {
        if self.input.take().is_some() && self.source == Source::Input {
            self.recorder.device_lost();
            self.collect();
        }
        self.sync_flags();
    }

    /// Makes the tap the output engine runs; the previous one stops being fed.
    pub fn output_tap(&mut self, out_rate: u32) -> Box<dyn OutputTap> {
        let out_rate = out_rate.max(1);
        let size = out_rate as usize * RING_SECONDS * 2;
        let (monitor_tx, monitor_rx) = rtrb::RingBuffer::new(size);
        let (resample_tx, resample_rx) = rtrb::RingBuffer::new(size);
        let shared = Arc::new(TapShared::default());
        let in_rate = self.input.as_ref().map_or(out_rate, |i| i.rate);
        self.link = Some(Link {
            rate: out_rate,
            monitor_tx,
            resample_rx,
            shared: shared.clone(),
            monitor_rs: StreamResampler::new(in_rate, out_rate),
            seen_dropped: 0,
        });
        self.sync_flags();
        let backlog = (MONITOR_MAX_BACKLOG_SECONDS * out_rate as f64) as usize;
        Box::new(CaptureTap::new(monitor_rx, resample_tx, shared, backlog))
    }

    pub fn status(&self) -> CaptureStatus {
        let input = self.input.as_ref();
        let link = self.link.as_ref().map(|l| &l.shared);
        CaptureStatus {
            state: self.recorder.state(),
            source: self.source,
            input: self.selected.as_ref().map(|d| d.label.clone()),
            open: input.map(|i| (i.rate, i.channels)),
            callbacks: input.map_or(0, |i| i.shared.callbacks()),
            target_pad: self.target_pad,
            recorded_frames: self.recorder.recorded_frames(),
            limit_frames: self.recorder.limit_frames(),
            rate: self.recorder.rate(),
            monitor: self.monitoring(),
            input_dropped_frames: input.map_or(0, |i| i.shared.dropped_frames()),
            xruns: input.map_or(0, |i| i.shared.xruns()),
            monitor_underruns: link.map_or(0, |s| s.monitor_underruns()),
            monitor_skipped: link.map_or(0, |s| s.monitor_skipped()),
            resample_dropped: link.map_or(0, |s| s.resample_dropped()),
            error: self.error.clone(),
            streaming: self.stream.is_some(),
            disk_dropped: self.stream.as_ref().map_or(0, |s| s.dropped()),
            disk_backlog: self.stream.as_ref().map_or(0, |s| s.backlog()),
            listening: self.listening,
            recall_seconds: self.recall.as_ref().map_or(0.0, |r| r.seconds()),
            channels: self.channels,
        }
    }

    /// One line for a readout.
    pub fn probe_line(&self) -> String {
        let s = self.status();
        let input = match (&s.source, &s.input, s.open) {
            (Source::Resample, _, _) => "resample".to_string(),
            (_, None, _) => "none".to_string(),
            (_, Some(n), Some((rate, ch))) => format!("{n} {rate} Hz {ch}ch"),
            (_, Some(n), None) => format!("{n} (closed)"),
        };
        let state = match s.state {
            RecState::Idle => "idle",
            RecState::Armed => "armed",
            RecState::Recording => "rec",
            RecState::Stopped => "done",
        };
        let mut line = format!(
            "INPUT   {input} · {state} {:.1}s · drop {} xrun {}",
            s.recorded_frames as f64 / s.rate.max(1) as f64,
            s.input_dropped_frames,
            s.xruns
        );
        if s.monitor {
            line.push_str(" · monitor");
        }
        if let Some(e) = &s.error {
            line.push_str(" · ");
            line.push_str(e);
        }
        line
    }

    /// Drains both rings into the recorder, meter and monitor; handles device loss.
    pub fn pump(&mut self) {
        let source = self.source;
        if let Some(link) = &mut self.link {
            let n = link.resample_rx.slots() / 2;
            let dropped = link.shared.resample_dropped();
            let gap = (dropped - link.seen_dropped) as usize;
            link.seen_dropped = dropped;
            if let Ok(chunk) = link.resample_rx.read_chunk(n * 2) {
                deinterleave(chunk, &mut self.scratch_l, &mut self.scratch_r);
                if source == Source::Resample {
                    self.meter.push(&self.scratch_l, &self.scratch_r);
                    self.recorder.push(&self.scratch_l, &self.scratch_r);
                    if gap > 0 {
                        self.recorder.gap(gap);
                    }
                    keep(
                        &mut self.recall,
                        link.rate,
                        &self.scratch_l,
                        &self.scratch_r,
                        gap,
                    );
                }
            }
        }
        let mut lost = None;
        let monitor = self.monitor;
        if let Some(input) = &mut self.input {
            let dropped = input.shared.dropped_frames();
            let gap = (dropped - input.seen_dropped) as usize;
            input.seen_dropped = dropped;
            let xruns = input.shared.xruns();
            self.recorder.xrun(xruns - input.seen_xruns);
            input.seen_xruns = xruns;
            let n = input.rx.slots() / 2;
            self.scratch_l.clear();
            self.scratch_r.clear();
            if let Ok(chunk) = input.rx.read_chunk(n * 2) {
                deinterleave(chunk, &mut self.scratch_l, &mut self.scratch_r);
            }
            if self.gain != 1.0 {
                for x in self.scratch_l.iter_mut().chain(self.scratch_r.iter_mut()) {
                    *x *= self.gain;
                }
            }
            self.meter.push(&self.scratch_l, &self.scratch_r);
            self.recorder.push(&self.scratch_l, &self.scratch_r);
            if gap > 0 {
                self.recorder.gap(gap);
            }
            if self.listening {
                keep(
                    &mut self.recall,
                    input.rate,
                    &self.scratch_l,
                    &self.scratch_r,
                    gap,
                );
            }
            if let Some(link) = self.link.as_mut().filter(|_| monitor) {
                let Link {
                    monitor_tx,
                    monitor_rs,
                    shared,
                    ..
                } = link;
                if monitor_rs.rates() != (input.rate, link.rate) {
                    *monitor_rs = StreamResampler::new(input.rate, link.rate);
                }
                let mut full = 0u64;
                for (&a, &b) in self.scratch_l.iter().zip(&self.scratch_r) {
                    monitor_rs.push(a, b, |x, y| {
                        if monitor_tx.slots() >= 2 {
                            let _ = monitor_tx.push(x);
                            let _ = monitor_tx.push(y);
                        } else {
                            full += 1;
                        }
                    });
                }
                shared.note_monitor_full(full);
            }
            if input.shared.lost() {
                lost = Some(input.name.clone());
            }
        }
        if let Some(name) = lost {
            self.input = None;
            self.recorder.device_lost();
            self.error = Some(format!("input \"{name}\" was lost"));
        }
        self.spill();
        self.collect();
        self.sync_flags();
    }

    /// Writes takes into `dir` (the project's `samples/`) as they record, named
    /// `<prefix>-<pad>.wav`, instead of holding them in memory; finished files arrive through
    /// `take_written`. Pair with a long cap (`limits::MAX_SAMPLE_SECONDS`). None goes back to
    /// takes in memory. Refused while armed or recording.
    pub fn set_take_dir(
        &mut self,
        dir: Option<&std::path::Path>,
        prefix: &str,
    ) -> Result<(), CaptureError> {
        if self.busy() {
            return Err(CaptureError::Busy);
        }
        match dir {
            None => self.stream = None,
            Some(d) if self.stream.as_ref().is_some_and(|s| s.dir() == d) => {}
            Some(d) => {
                self.stream =
                    Some(Stream::spawn(d, prefix).map_err(|e| CaptureError::Host(e.to_string()))?);
            }
        }
        Ok(())
    }

    /// A take written to disk (or the reason it could not be); put it on its pad with
    /// `mpc_core::take_stream::adopt`.
    pub fn take_written(&mut self) -> Option<WrittenTake> {
        self.stream.as_mut()?.finished()
    }

    /// A take is being written (a stopped take may still be finishing).
    pub fn writing(&self) -> bool {
        self.stream.as_ref().is_some_and(|s| s.writing())
    }

    /// Which channels of the input a take records: a stereo pair or one channel on both
    /// sides. A change reopens the input and empties Recall; refused while an input take
    /// runs.
    pub fn set_channels(&mut self, channels: InputChannels) -> Result<(), CaptureError> {
        if channels == self.channels {
            return Ok(());
        }
        if self.busy() && self.source == Source::Input {
            return Err(CaptureError::Busy);
        }
        let reopen = self.input.is_some();
        self.close_input();
        self.channels = channels;
        if self.source == Source::Input {
            self.recall = None;
        }
        if reopen || (self.listening && self.source == Source::Input) {
            if self.listening {
                self.listen()?;
            } else {
                self.open_input()?;
            }
        }
        self.sync_flags();
        Ok(())
    }

    pub fn channels(&self) -> InputChannels {
        self.channels
    }

    /// Keeps the last `limits::RECALL_SECONDS` of the source for Recall, opening the input
    /// if needed; off frees the ring and closes the input unless a take or monitoring
    /// still needs it. Nothing else opens an input for Recall.
    pub fn set_listening(&mut self, on: bool) -> Result<(), CaptureError> {
        if on {
            self.listening = true;
            if let Err(e) = self.listen() {
                self.listening = false;
                return Err(e);
            }
        } else {
            self.listening = false;
            self.recall = None;
            if !self.busy() && !self.monitor {
                self.close_input();
            }
        }
        self.sync_flags();
        Ok(())
    }

    pub fn listening(&self) -> bool {
        self.listening
    }

    /// What the source held over the last 25 s, as a take at the source's rate; None if
    /// nothing has been heard yet. Store it like a take (`take::store_take` with prefix
    /// "recall") on `recall::next_free_pad`.
    pub fn recall(&mut self) -> Option<Take> {
        self.pump();
        self.recall.as_ref()?.take()
    }

    fn listen(&mut self) -> Result<(), CaptureError> {
        let rate = match self.source {
            Source::Input => {
                self.open_input()?;
                self.input.as_ref().map_or(48_000, |i| i.rate)
            }
            Source::Resample => self.link.as_ref().ok_or(CaptureError::NoOutput)?.rate,
        };
        if self.recall.as_ref().is_none_or(|r| r.rate() != rate) {
            self.recall = Some(RecallRing::new(rate));
        }
        Ok(())
    }

    fn spill(&mut self) {
        let Some(st) = &mut self.stream else {
            return;
        };
        st.flush_silence();
        let (pad, rate) = (self.take_pad, self.recorder.rate());
        self.recorder
            .drain_recorded(|l, r| st.push(l, r, pad, rate));
    }

    fn busy(&self) -> bool {
        matches!(self.recorder.state(), RecState::Armed | RecState::Recording)
    }

    fn collect(&mut self) {
        if let Some(f) = self.recorder.take_finished() {
            if let (Some(st), Finished::Take(t)) = (&mut self.stream, &f) {
                st.end(t, self.take_pad);
                return;
            }
            self.finished.push_back((self.take_pad, f));
        }
    }

    /// Drains what queued while nobody pumped, so a take starts with fresh audio.
    fn prepare(&mut self) -> Result<(), CaptureError> {
        self.pump();
        let rate = match self.source {
            Source::Input => {
                self.open_input()?;
                self.input.as_ref().map_or(48_000, |i| i.rate)
            }
            Source::Resample => self.link.as_ref().ok_or(CaptureError::NoOutput)?.rate,
        };
        if !self.busy() && self.recorder.rate() != rate {
            self.recorder = Recorder::new(rate, self.recorder.config());
            self.meter = PeakMeter::new(rate);
        }
        Ok(())
    }

    fn open_input(&mut self) -> Result<(), CaptureError> {
        if self.input.is_some() {
            return Ok(());
        }
        let device = self.selected.clone().ok_or(CaptureError::NoInputSelected)?;
        let name = device.label.clone();
        let shared = Arc::new(InputShared::default());
        let mut rx_slot = None;
        let mut bad_pick = None;
        let chosen = self.channels;
        let mut make = |channels: usize| {
            let (tx, rx) = rtrb::RingBuffer::new(192_000 * RING_SECONDS * 2);
            rx_slot = Some(rx);
            let pick = chosen.pick(channels).unwrap_or_else(|e| {
                bad_pick = Some(e);
                [0, 0]
            });
            InputFeed::with_channels(tx, channels, pick, shared.clone())
        };
        let opened = match self.host.open(&device.id, &mut make) {
            Ok(o) => o,
            Err(e) => {
                self.error = Some(e.to_string());
                return Err(e);
            }
        };
        if let Some(why) = bad_pick {
            drop(opened);
            let e = CaptureError::Open(name, why);
            self.error = Some(e.to_string());
            return Err(e);
        }
        let rx = rx_slot.ok_or_else(|| CaptureError::Open(name.clone(), "no feed".into()))?;
        self.error = None;
        if !self.busy() && self.recorder.rate() != opened.rate {
            self.recorder = Recorder::new(opened.rate, self.recorder.config());
            self.meter = PeakMeter::new(opened.rate);
        }
        self.input = Some(OpenInput {
            name: opened.name,
            rate: opened.rate,
            channels: opened.channels,
            rx,
            shared,
            seen_dropped: 0,
            seen_xruns: 0,
            _stream: opened.stream,
        });
        self.sync_flags();
        Ok(())
    }

    fn sync_flags(&mut self) {
        let monitor = self.monitoring() && self.input.is_some();
        let resample = self.source == Source::Resample && (self.busy() || self.listening);
        if let Some(link) = &mut self.link {
            if !monitor {
                link.monitor_rs.reset();
            }
            link.shared.set_monitor(monitor);
            link.shared.set_resample(resample);
        }
    }
}

/// Feeds the Recall ring, remade at the source's rate if that changed.
fn keep(ring: &mut Option<RecallRing>, rate: u32, l: &[f32], r: &[f32], gap: usize) {
    let Some(ring) = ring else {
        return;
    };
    if ring.rate() != rate {
        *ring = RecallRing::new(rate);
    }
    if gap > 0 {
        ring.gap(gap);
    }
    ring.push(l, r);
}

fn deinterleave(chunk: rtrb::chunks::ReadChunk<'_, f32>, l: &mut Vec<f32>, r: &mut Vec<f32>) {
    l.clear();
    r.clear();
    let (a, b) = chunk.as_slices();
    for pair in a.as_chunks::<2>().0.iter().chain(b.as_chunks::<2>().0) {
        l.push(pair[0]);
        r.push(pair[1]);
    }
    chunk.commit_all();
}

/// Runs `pump` every `PUMP_PERIOD` until dropped.
pub struct PumpThread {
    stop: Arc<AtomicBool>,
    handle: Option<JoinHandle<()>>,
}

pub fn spawn_pump(capture: Arc<Mutex<Capture>>) -> PumpThread {
    let stop = Arc::new(AtomicBool::new(false));
    let flag = stop.clone();
    let handle = std::thread::spawn(move || {
        while !flag.load(Ordering::Relaxed) {
            if let Ok(mut c) = capture.lock() {
                c.pump();
            }
            std::thread::sleep(PUMP_PERIOD);
        }
    });
    PumpThread {
        stop,
        handle: Some(handle),
    }
}

impl Drop for PumpThread {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}
