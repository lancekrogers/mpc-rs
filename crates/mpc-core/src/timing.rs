//! Musical time as term-mpc counts it: 960 ticks per quarter note, divisions, swing.

use crate::params::js_round;

pub const PPQ: u32 = 960;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Division {
    Q4,
    Q4T,
    Q8,
    Q8T,
    #[default]
    Q16,
    Q16T,
    Q32,
    Q32T,
}

impl Division {
    pub const ALL: [Division; 8] = [
        Division::Q4,
        Division::Q4T,
        Division::Q8,
        Division::Q8T,
        Division::Q16,
        Division::Q16T,
        Division::Q32,
        Division::Q32T,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Division::Q4 => "1/4",
            Division::Q4T => "1/4T",
            Division::Q8 => "1/8",
            Division::Q8T => "1/8T",
            Division::Q16 => "1/16",
            Division::Q16T => "1/16T",
            Division::Q32 => "1/32",
            Division::Q32T => "1/32T",
        }
    }

    pub fn from_name(s: &str) -> Option<Division> {
        Division::ALL.into_iter().find(|d| d.name() == s)
    }

    pub fn triplet(self) -> bool {
        matches!(
            self,
            Division::Q4T | Division::Q8T | Division::Q16T | Division::Q32T
        )
    }

    pub fn ticks(self) -> u32 {
        let base = match self {
            Division::Q4 | Division::Q4T => PPQ,
            Division::Q8 | Division::Q8T => PPQ / 2,
            Division::Q16 | Division::Q16T => PPQ / 4,
            Division::Q32 | Division::Q32T => PPQ / 8,
        };
        if self.triplet() {
            js_round(base as f64 * 2.0 / 3.0) as u32
        } else {
            base
        }
    }
}

/// Ticks in one bar of `num`/`den`.
pub fn ticks_per_bar(time_sig: [u32; 2]) -> u32 {
    js_round(time_sig[0] as f64 * PPQ as f64 * 4.0 / time_sig[1].max(1) as f64) as u32
}

/// Ticks advanced per output frame at `bpm`.
pub fn ticks_per_frame(bpm: f64, rate: f64) -> f64 {
    (bpm.max(1.0) * PPQ as f64) / (60.0 * rate)
}

/// Swing as a monotonic warp inside each pair of Q divisions: the off-beat moves from Q to
/// Q·swing/50 and everything between stretches linearly. Triplets and a pair cut by the loop
/// end are not swung.
pub fn swing_tick(t: f64, q: f64, swing: f64, len: f64, triplet: bool) -> f64 {
    if swing <= 50.0 || q <= 0.0 || triplet {
        return t;
    }
    let pair = 2.0 * q;
    let base = (t / pair).floor() * pair;
    if base + pair > len {
        return t;
    }
    let s = ((swing - 50.0) / 50.0) * q;
    let ph = t - base;
    base + if ph < q {
        (ph * (q + s)) / q
    } else {
        q + s + ((ph - q) * (q - s)) / q
    }
}

/// The inverse of `swing_tick`: where a hit heard at swung position `t` sits unswung.
pub fn unswing_tick(t: f64, q: f64, swing: f64, len: f64, triplet: bool) -> f64 {
    if swing <= 50.0 || q <= 0.0 || triplet {
        return t;
    }
    let pair = 2.0 * q;
    let base = (t / pair).floor() * pair;
    if base + pair > len {
        return t;
    }
    let s = ((swing - 50.0) / 50.0) * q;
    let ph = t - base;
    base + if ph < q + s {
        (ph * q) / (q + s)
    } else {
        q + ((ph - q - s) * q) / (q - s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn divisions_and_bars_match_term_mpc() {
        let ticks: Vec<u32> = Division::ALL.iter().map(|d| d.ticks()).collect();
        assert_eq!(ticks, [960, 640, 480, 320, 240, 160, 120, 80]);
        assert_eq!(ticks_per_bar([4, 4]), 3840);
        assert_eq!(ticks_per_bar([3, 4]), 2880);
        assert_eq!(ticks_per_bar([7, 8]), 3360);
        assert_eq!(Division::from_name("1/8T"), Some(Division::Q8T));
        assert_eq!(Division::from_name("1/5"), None);
    }

    #[test]
    fn swing_moves_the_off_beat_and_unswing_undoes_it() {
        assert_eq!(swing_tick(240.0, 240.0, 75.0, f64::INFINITY, false), 360.0);
        assert_eq!(swing_tick(480.0, 240.0, 75.0, f64::INFINITY, false), 480.0);
        assert_eq!(swing_tick(240.0, 160.0, 75.0, f64::INFINITY, true), 240.0);
        assert_eq!(swing_tick(3700.0, 240.0, 66.0, 3800.0, false), 3700.0);
        for t in [0.0, 17.0, 240.0, 300.0, 479.0, 1234.5] {
            let s = swing_tick(t, 240.0, 62.0, 3840.0, false);
            assert!((unswing_tick(s, 240.0, 62.0, 3840.0, false) - t).abs() < 1e-9);
        }
    }
}
