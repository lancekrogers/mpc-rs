/// Summary of a set of durations in nanoseconds against a per-callback budget.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Summary {
    pub count: usize,
    pub mean_us: f64,
    pub p50_us: f64,
    pub p99_us: f64,
    pub p999_us: f64,
    pub max_us: f64,
    pub budget_us: f64,
    /// Callbacks that took more than half the budget.
    pub over_half: usize,
    /// Callbacks that took longer than the budget: on a device, a dropout unless the
    /// buffer behind it covers the slack.
    pub over_budget: usize,
}

impl Summary {
    /// `ns` is sorted in place. Percentiles are nearest-rank, so a short run never reads
    /// past its slowest callback.
    pub fn of(ns: &mut [u64], budget_us: f64) -> Summary {
        ns.sort_unstable();
        let count = ns.len();
        if count == 0 {
            return Summary {
                budget_us,
                ..Summary::default()
            };
        }
        let us = |v: u64| v as f64 / 1000.0;
        let rank = |p: f64| {
            let i = (p * count as f64).ceil() as usize;
            us(ns[i.clamp(1, count) - 1])
        };
        let half = budget_us * 500.0;
        let full = budget_us * 1000.0;
        Summary {
            count,
            mean_us: ns.iter().map(|&v| v as f64).sum::<f64>() / count as f64 / 1000.0,
            p50_us: rank(0.5),
            p99_us: rank(0.99),
            p999_us: rank(0.999),
            max_us: us(ns[count - 1]),
            budget_us,
            over_half: ns.iter().filter(|&&v| v as f64 > half).count(),
            over_budget: ns.iter().filter(|&&v| v as f64 > full).count(),
        }
    }

    /// `v` as a percentage of the budget.
    pub fn pct(&self, v_us: f64) -> f64 {
        if self.budget_us > 0.0 {
            100.0 * v_us / self.budget_us
        } else {
            0.0
        }
    }
}

/// The real-time budget of one callback in microseconds.
pub fn budget_us(frames: usize, rate: u32) -> f64 {
    frames as f64 * 1e6 / rate.max(1) as f64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percentiles_and_budget_counts() {
        let mut ns: Vec<u64> = (1..=1000).map(|i| i * 1000).collect();
        ns.reverse();
        let s = Summary::of(&mut ns, 800.0);
        assert_eq!(s.count, 1000);
        assert_eq!(s.p50_us, 500.0);
        assert_eq!(s.p99_us, 990.0);
        assert_eq!(s.p999_us, 999.0);
        assert_eq!(s.max_us, 1000.0);
        assert!((s.mean_us - 500.5).abs() < 1e-9);
        assert_eq!(s.over_half, 600);
        assert_eq!(s.over_budget, 200);
        assert!((s.pct(400.0) - 50.0).abs() < 1e-9);
    }

    #[test]
    fn short_and_empty_runs_stay_in_range() {
        let mut ns = vec![5_000, 1_000, 3_000];
        let s = Summary::of(&mut ns, 10.0);
        assert_eq!(
            (s.p50_us, s.p99_us, s.p999_us, s.max_us),
            (3.0, 5.0, 5.0, 5.0)
        );
        let e = Summary::of(&mut [], 10.0);
        assert_eq!(e.count, 0);
        assert_eq!(e.max_us, 0.0);
        assert_eq!(budget_us(480, 48_000), 10_000.0);
    }
}
