//! Recall: the last `RECALL_SECONDS` of the sampling source, kept in a ring allocated once,
//! and turned into a take on request.

use crate::kit::PADS;
use crate::limits::RECALL_SECONDS;
use crate::project::Project;
use crate::record::{StopReason, Take};

#[derive(Debug, Clone)]
pub struct RecallRing {
    rate: u32,
    l: Vec<f32>,
    r: Vec<f32>,
    write: usize,
    len: usize,
}

impl RecallRing {
    /// Holds `RECALL_SECONDS` at `rate`; all memory is taken here.
    pub fn new(rate: u32) -> Self {
        Self::with_seconds(rate, RECALL_SECONDS)
    }

    pub fn with_seconds(rate: u32, seconds: f64) -> Self {
        let rate = rate.max(1);
        let size = ((seconds * rate as f64).round() as usize).max(1);
        Self {
            rate,
            l: vec![0.0; size],
            r: vec![0.0; size],
            write: 0,
            len: 0,
        }
    }

    pub fn rate(&self) -> u32 {
        self.rate
    }

    pub fn capacity(&self) -> usize {
        self.l.len()
    }

    pub fn frames(&self) -> usize {
        self.len
    }

    pub fn seconds(&self) -> f64 {
        self.len as f64 / self.rate as f64
    }

    /// Keeps the newest frames; never allocates.
    pub fn push(&mut self, l: &[f32], r: &[f32]) {
        let n = l.len().min(r.len());
        let size = self.l.len();
        let skip = n.saturating_sub(size);
        for i in skip..n {
            self.l[self.write] = l[i];
            self.r[self.write] = r[i];
            self.write += 1;
            if self.write == size {
                self.write = 0;
            }
        }
        self.len = (self.len + n).min(size);
    }

    /// Frames lost upstream, kept as silence so the ring's end stays "now".
    pub fn gap(&mut self, frames: usize) {
        const ZEROS: [f32; 256] = [0.0; 256];
        let mut left = frames.min(self.l.len());
        while left > 0 {
            let k = left.min(ZEROS.len());
            self.push(&ZEROS[..k], &ZEROS[..k]);
            left -= k;
        }
    }

    pub fn clear(&mut self) {
        self.write = 0;
        self.len = 0;
    }

    /// What the ring holds, oldest first, as a take at the ring's rate; None when empty.
    pub fn take(&self) -> Option<Take> {
        if self.len == 0 {
            return None;
        }
        let size = self.l.len();
        let start = (self.write + size - self.len) % size;
        let mut l = Vec::with_capacity(self.len);
        let mut r = Vec::with_capacity(self.len);
        for k in 0..self.len {
            let at = (start + k) % size;
            l.push(self.l[at]);
            r.push(self.r[at]);
        }
        let peak = l.iter().chain(&r).fold(0.0f32, |m, v| m.max(v.abs()));
        Some(Take {
            rate: self.rate,
            l,
            r,
            reason: StopReason::Manual,
            pre_roll: 0,
            dropped_frames: 0,
            xruns: 0,
            peak,
        })
    }
}

/// term-mpc's `nextFreePad`: the first pad with no sample, starting at `from` and wrapping
/// over all pads.
pub fn next_free_pad(project: &Project, from: usize) -> Option<usize> {
    let n = project.pads.len();
    (0..n)
        .map(|k| (from + k) % n.max(1))
        .find(|&i| project.pads[i].sample.is_none())
}

/// Where Recall starts looking: the first pad of the current bank.
pub fn bank_start(bank: usize) -> usize {
    bank * PADS
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ring_keeps_the_newest_frames_in_order_without_growing() {
        let mut ring = RecallRing::with_seconds(10, 1.0);
        assert!(ring.take().is_none());
        let x: Vec<f32> = (0..25).map(|i| i as f32).collect();
        ring.push(&x[..4], &x[..4]);
        assert_eq!(ring.take().unwrap().l, vec![0.0, 1.0, 2.0, 3.0]);
        for c in x[4..].chunks(3) {
            ring.push(c, c);
        }
        let t = ring.take().unwrap();
        assert_eq!(t.l, x[15..].to_vec());
        assert_eq!((t.rate, t.peak, ring.capacity()), (10, 24.0, 10));
        ring.push(&x, &x);
        assert_eq!(ring.take().unwrap().l, x[15..].to_vec());
        ring.gap(3);
        assert_eq!(&ring.take().unwrap().l[7..], &[0.0, 0.0, 0.0]);
        ring.clear();
        assert_eq!(ring.frames(), 0);
        assert_eq!(RecallRing::new(48_000).capacity(), 1_200_000);
    }

    #[test]
    fn recall_lands_on_the_next_free_pad_from_the_bank() {
        let mut p = Project::new("t");
        for i in [16, 17, 19] {
            p.pads[i].sample = Some("x".into());
        }
        assert_eq!(next_free_pad(&p, bank_start(1)), Some(18));
        assert_eq!(next_free_pad(&p, bank_start(0)), Some(0));
        for pad in &mut p.pads {
            pad.sample = Some("x".into());
        }
        p.pads[3].sample = None;
        assert_eq!(
            next_free_pad(&p, bank_start(7)),
            Some(3),
            "wraps over all pads"
        );
        p.pads[3].sample = Some("y".into());
        assert_eq!(next_free_pad(&p, 0), None);
    }
}
