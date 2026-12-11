//! The range a device reports for force or contact size, learned as it is played.

/// How far a new extreme pulls its bound out: a quarter, so one stray reading cannot set it.
const RISE: f64 = 0.25;
/// How far each reading inside the range draws each bound toward it.
const DECAY: f64 = 0.002;
/// The range never narrows below this share of the widest it has been, so steady playing
/// keeps a spread instead of collapsing onto one value.
const FLOOR: f64 = 0.5;
/// Readings needed before the range is used.
pub const TRUSTED_AFTER: u32 = 4;
/// Narrowest spread, relative to the top, that is a real range and not noise; axes differ
/// in scale by orders of magnitude, so this is a ratio.
pub const MIN_SPREAD: f64 = 0.15;
const MIN_SPAN: f64 = 1e-4;

/// Robust low and high marks: extremes move them quickly but only part way, and every
/// reading inside the range draws them slowly back, so the range follows the player.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Range {
    lo: f64,
    hi: f64,
    widest: f64,
    count: u32,
}

impl Range {
    pub fn learn(&mut self, x: f64) {
        if !x.is_finite() {
            return;
        }
        if self.count == 0 {
            self.lo = x;
            self.hi = x;
        } else {
            let pull = |bound: f64, outside: bool| {
                let rate = if outside { RISE } else { DECAY };
                rate * (x - bound)
            };
            self.hi += pull(self.hi, x > self.hi);
            self.lo += pull(self.lo, x < self.lo);
            self.widest = self.widest.max(self.hi - self.lo);
            let floor = self.widest * FLOOR;
            if self.hi - self.lo < floor {
                let mid = (self.hi + self.lo) / 2.0;
                self.lo = mid - floor / 2.0;
                self.hi = mid + floor / 2.0;
            }
        }
        self.count = self.count.saturating_add(1);
    }

    pub fn trusted(&self) -> bool {
        let span = self.hi - self.lo;
        self.count >= TRUSTED_AFTER && span >= MIN_SPAN && span >= MIN_SPREAD * self.hi.abs()
    }

    pub fn count(&self) -> u32 {
        self.count
    }

    pub fn bounds(&self) -> (f64, f64) {
        (self.lo, self.hi)
    }

    /// Where `x` sits in the range, 0..1.
    pub fn norm(&self, x: f64) -> f64 {
        let span = self.hi - self.lo;
        if span <= 0.0 {
            return 0.0;
        }
        ((x - self.lo) / span).clamp(0.0, 1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_needs_a_few_readings_and_a_real_spread() {
        let mut r = Range::default();
        for x in [0.3, 0.31, 0.3, 0.305, 0.3] {
            r.learn(x);
        }
        assert!(!r.trusted(), "{r:?}");
        let mut r = Range::default();
        for x in [0.1, 0.5, 0.2] {
            r.learn(x);
        }
        assert!(!r.trusted());
        r.learn(0.4);
        assert!(r.trusted(), "{r:?}");
    }

    #[test]
    fn one_stray_reading_moves_the_top_only_part_way_and_then_fades() {
        let mut r = Range::default();
        for x in [0.1, 0.3, 0.1, 0.3] {
            r.learn(x);
        }
        let (_, hi) = r.bounds();
        r.learn(1.0);
        let (_, spiked) = r.bounds();
        assert!(spiked < 0.5 && spiked > hi, "{spiked}");
        for i in 0..1000 {
            r.learn(if i % 2 == 0 { 0.1 } else { 0.3 });
        }
        let (_, after) = r.bounds();
        assert!(after < 0.31, "{after}");
        assert!(r.norm(0.3) > 0.9, "a firm hit is loud again");
    }

    #[test]
    fn steady_playing_keeps_a_spread() {
        let mut r = Range::default();
        for x in [0.1, 0.5, 0.2, 0.4, 0.3] {
            r.learn(x);
        }
        for _ in 0..300 {
            r.learn(0.2);
        }
        assert!(r.trusted(), "{r:?}");
        let (steady, firmer) = (r.norm(0.2), r.norm(0.22));
        assert!(steady > 0.2 && steady < 0.8, "{r:?}");
        assert!(firmer > steady && firmer < 1.0, "{steady} {firmer}");
    }

    #[test]
    fn the_spread_needed_scales_with_the_axis() {
        let mut small = Range::default();
        for x in [0.010, 0.018, 0.012, 0.016] {
            small.learn(x);
        }
        assert!(small.trusted(), "{small:?}");
        let mut jitter = Range::default();
        for x in [0.0100, 0.0101, 0.0100, 0.0101] {
            jitter.learn(x);
        }
        assert!(!jitter.trusted());
        let mut flat = Range::default();
        for _ in 0..10 {
            flat.learn(1.0);
        }
        assert!(!flat.trusted());
    }

    #[test]
    fn norm_clamps_and_an_empty_range_is_zero() {
        let mut r = Range::default();
        assert_eq!(r.norm(0.5), 0.0);
        r.learn(0.2);
        r.learn(0.6);
        let (lo, hi) = r.bounds();
        assert_eq!(r.norm(lo - 1.0), 0.0);
        assert_eq!(r.norm(hi + 1.0), 1.0);
        r.learn(f64::NAN);
        assert_eq!(r.count(), 2);
    }
}
