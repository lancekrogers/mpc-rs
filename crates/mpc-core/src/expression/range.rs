//! The range a device reports for force or contact size, learned as it is played.

/// How far a new extreme pulls the bound out: half, so one stray reading cannot set it.
const RISE: f64 = 0.5;
/// How far each reading inside the range draws each bound toward it.
const DECAY: f64 = 0.01;
/// Readings needed before the range is used.
pub const TRUSTED_AFTER: u32 = 4;
/// Narrowest spread (in the device's 0..1 units) that is a real range and not noise.
pub const MIN_SPAN: f64 = 0.02;

/// Robust low and high marks: extremes move them quickly but only part way, and every
/// reading inside the range draws them slowly back, so the range follows the player.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Range {
    lo: f64,
    hi: f64,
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
            let pull = |bound: f64, outside: bool| if outside { RISE } else { DECAY } * (x - bound);
            self.hi += pull(self.hi, x > self.hi);
            self.lo += pull(self.lo, x < self.lo);
        }
        self.count = self.count.saturating_add(1);
    }

    pub fn trusted(&self) -> bool {
        self.count >= TRUSTED_AFTER && self.hi - self.lo >= MIN_SPAN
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
    fn one_stray_reading_moves_the_top_only_half_way_and_then_fades() {
        let mut r = Range::default();
        for x in [0.1, 0.3, 0.1, 0.3] {
            r.learn(x);
        }
        let (_, hi) = r.bounds();
        r.learn(1.0);
        let (_, spiked) = r.bounds();
        assert!(spiked < 1.0 && spiked > hi, "{spiked}");
        for i in 0..200 {
            r.learn(if i % 2 == 0 { 0.1 } else { 0.3 });
        }
        let (_, after) = r.bounds();
        assert!(after < 0.33, "{after}");
        assert!(r.norm(0.3) > 0.9, "a firm hit is loud again");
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
