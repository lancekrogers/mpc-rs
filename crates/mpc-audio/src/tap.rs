use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

/// Called by the engine on each rendered block (stereo, output rate) before it is
/// interleaved. Runs in the audio callback: no allocation, locking or blocking.
pub trait OutputTap: Send {
    fn process(&mut self, l: &mut [f32], r: &mut [f32]);
}

/// Flags the capture side sets and counters the tap reports.
#[derive(Debug, Default)]
pub struct TapShared {
    monitor: AtomicBool,
    resample: AtomicBool,
    monitor_frames: AtomicU64,
    monitor_underruns: AtomicU64,
    monitor_skipped: AtomicU64,
    resample_dropped: AtomicU64,
}

impl TapShared {
    pub(crate) fn set_monitor(&self, on: bool) {
        self.monitor.store(on, Ordering::Relaxed);
    }
    pub(crate) fn set_resample(&self, on: bool) {
        self.resample.store(on, Ordering::Relaxed);
    }
    pub(crate) fn note_monitor_full(&self, frames: u64) {
        if frames > 0 {
            self.monitor_skipped.fetch_add(frames, Ordering::Relaxed);
        }
    }
    pub fn monitoring(&self) -> bool {
        self.monitor.load(Ordering::Relaxed)
    }
    pub fn resampling(&self) -> bool {
        self.resample.load(Ordering::Relaxed)
    }
    /// Input frames mixed into the output.
    pub fn monitor_frames(&self) -> u64 {
        self.monitor_frames.load(Ordering::Relaxed)
    }
    /// Output frames that had no input to monitor once input had started.
    pub fn monitor_underruns(&self) -> u64 {
        self.monitor_underruns.load(Ordering::Relaxed)
    }
    /// Input frames skipped to keep monitor latency bounded (the two clocks drift).
    pub fn monitor_skipped(&self) -> u64 {
        self.monitor_skipped.load(Ordering::Relaxed)
    }
    /// Output frames the resample ring had no room for.
    pub fn resample_dropped(&self) -> u64 {
        self.resample_dropped.load(Ordering::Relaxed)
    }
}

/// The capture tap: copies the engine's output into the resample ring and mixes the
/// monitored input (already at the output rate) into the block.
pub struct CaptureTap {
    monitor_rx: rtrb::Consumer<f32>,
    resample_tx: rtrb::Producer<f32>,
    shared: Arc<TapShared>,
    max_backlog: usize,
    primed: bool,
}

impl CaptureTap {
    pub(crate) fn new(
        monitor_rx: rtrb::Consumer<f32>,
        resample_tx: rtrb::Producer<f32>,
        shared: Arc<TapShared>,
        max_backlog: usize,
    ) -> Self {
        Self {
            monitor_rx,
            resample_tx,
            shared,
            max_backlog,
            primed: false,
        }
    }
}

fn discard(rx: &mut rtrb::Consumer<f32>, frames: usize) {
    if let Ok(chunk) = rx.read_chunk(frames * 2) {
        chunk.commit_all();
    }
}

impl OutputTap for CaptureTap {
    fn process(&mut self, l: &mut [f32], r: &mut [f32]) {
        let n = l.len().min(r.len());
        let s = &self.shared;
        if s.resampling() {
            let k = n.min(self.resample_tx.slots() / 2);
            for i in 0..k {
                let _ = self.resample_tx.push(l[i]);
                let _ = self.resample_tx.push(r[i]);
            }
            if k < n {
                s.resample_dropped
                    .fetch_add((n - k) as u64, Ordering::Relaxed);
            }
        }
        let avail = self.monitor_rx.slots() / 2;
        if !s.monitoring() {
            self.primed = false;
            discard(&mut self.monitor_rx, avail);
            return;
        }
        let mut avail = avail;
        if avail > self.max_backlog + n {
            let skip = avail - self.max_backlog;
            discard(&mut self.monitor_rx, skip);
            s.monitor_skipped.fetch_add(skip as u64, Ordering::Relaxed);
            avail -= skip;
        }
        let k = n.min(avail);
        for i in 0..k {
            l[i] += self.monitor_rx.pop().unwrap_or(0.0);
            r[i] += self.monitor_rx.pop().unwrap_or(0.0);
        }
        if k > 0 {
            self.primed = true;
            s.monitor_frames.fetch_add(k as u64, Ordering::Relaxed);
        }
        if self.primed && k < n {
            s.monitor_underruns
                .fetch_add((n - k) as u64, Ordering::Relaxed);
        }
    }
}
