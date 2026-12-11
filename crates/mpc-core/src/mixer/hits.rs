//! What a hit plays: slices of the pad's chop, 16 Levels (another pad's sound with a ramp) and
//! Full Level. Slice points live in fixed tables so a hit never allocates.

use super::Mixer;
use crate::chop::MAX_SLICES;
use crate::kit::{PAD_COUNT, PADS};
use crate::levels::{SixteenLevels, SixteenType};
use crate::pad::{FilterType, PadParams};
use crate::params::js_round;

pub(super) struct Hits {
    full_level: bool,
    sixteen: SixteenLevels,
    points: Box<[[f64; MAX_SLICES]; PAD_COUNT]>,
    counts: [u8; PAD_COUNT],
}

impl Default for Hits {
    fn default() -> Self {
        Hits {
            full_level: false,
            sixteen: SixteenLevels::default(),
            points: Box::new([[0.0; MAX_SLICES]; PAD_COUNT]),
            counts: [1; PAD_COUNT],
        }
    }
}

/// A hit resolved against Full Level and 16 Levels.
pub(super) struct Resolved {
    /// The pad whose parameters, sample and slices the voice uses.
    pub src: usize,
    pub velocity: f64,
    pub semi_offset: f64,
    /// Negative: the pad's own Cutoff.
    pub cutoff: f64,
    pub filter_type: Option<FilterType>,
}

impl Hits {
    pub(super) fn resolve(
        &self,
        pad: usize,
        velocity: u8,
        sequenced: bool,
        pads: &[PadParams],
    ) -> Resolved {
        let mut r = Resolved {
            src: pad,
            velocity: if self.full_level && !sequenced {
                127.0
            } else {
                velocity as f64
            },
            semi_offset: 0.0,
            cutoff: -1.0,
            filter_type: None,
        };
        if !self.sixteen.on {
            return r;
        }
        if self.sixteen.pad < pads.len() {
            r.src = self.sixteen.pad;
        }
        let n = (pad % PADS) as f64 + 1.0;
        match self.sixteen.kind {
            SixteenType::Velocity => r.velocity = js_round(127.0 * n / 16.0),
            SixteenType::Tune => r.semi_offset = n - 4.0,
            SixteenType::Filter => {
                let p = &pads[r.src];
                r.cutoff = if n <= 8.0 {
                    p.cutoff * (n - 1.0) / 7.0
                } else {
                    p.cutoff + (127.0 - p.cutoff) * (n - 9.0) / 7.0
                };
                if p.filter_type == FilterType::Off {
                    r.filter_type = Some(FilterType::Lpf2);
                }
            }
        }
        r
    }

    /// Slice `slice` of pad `src` as fractions of its window: start and end.
    pub(super) fn slice(&self, src: usize, slice: usize) -> Option<(f64, f64)> {
        let n = *self.counts.get(src)? as usize;
        if slice >= n {
            return None;
        }
        let p = &self.points[src];
        Some((p[slice], if slice + 1 < n { p[slice + 1] } else { 1.0 }))
    }
}

impl Mixer {
    /// Full Level: live hits play at velocity 127; sequenced hits keep their velocity.
    pub fn set_full_level(&mut self, on: bool) {
        self.hits.full_level = on;
    }

    pub fn set_sixteen_levels(&mut self, six: SixteenLevels) {
        self.hits.sixteen = six;
    }

    /// A pad's slice starts (its chop points, as fractions of the Start..End window, first 0).
    /// Past 16 are ignored; an empty list is one slice.
    pub fn set_slices(&mut self, pad: usize, points: &[f64]) {
        if pad >= PAD_COUNT {
            return;
        }
        let n = points.len().min(MAX_SLICES);
        self.hits.points[pad][..n].copy_from_slice(&points[..n]);
        if n == 0 {
            self.hits.points[pad][0] = 0.0;
        }
        self.hits.counts[pad] = n.max(1) as u8;
    }

    pub fn slices(&self, pad: usize) -> &[f64] {
        match self.hits.counts.get(pad) {
            Some(&n) => &self.hits.points[pad][..n as usize],
            None => &[],
        }
    }

    /// The velocity a live hit records with: Full Level, then the 16 Levels velocity ramp.
    pub fn recorded_velocity(&self, pad: usize, velocity: u8) -> u8 {
        if self.hits.full_level {
            return 127;
        }
        if self.hits.sixteen.on && self.hits.sixteen.kind == SixteenType::Velocity {
            return js_round(127.0 * ((pad % PADS) + 1) as f64 / 16.0) as u8;
        }
        velocity
    }

    /// Plays a pad, or one slice of it, and the pad it links to. `sequenced` hits ignore Full
    /// Level (they were recorded with it). A slice past the pad's list plays the whole window.
    /// False if the pad did not start a voice.
    pub fn play(
        &mut self,
        pad: usize,
        velocity: u8,
        slice: Option<usize>,
        sequenced: bool,
    ) -> bool {
        if !self.start_pad(pad, velocity, slice, sequenced) {
            self.route_fx(pad);
            return false;
        }
        let link = self.kit.pads[pad].pad_link as usize;
        if link > 0 {
            let target = (pad / PADS) * PADS + link - 1;
            if target != pad {
                self.start_pad(target, velocity, None, sequenced);
            }
        }
        self.route_fx(pad);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Kit;

    #[test]
    fn slice_tables_velocities_and_banks() {
        let mut m = Mixer::new(Kit::default(), 44_100);
        assert_eq!(m.slices(0), [0.0]);
        m.set_slices(3, &[]);
        assert_eq!(m.slices(3), [0.0]);
        let many: Vec<f64> = (0..20).map(|i| i as f64 / 20.0).collect();
        m.set_slices(3, &many);
        assert_eq!(m.slices(3), &many[..MAX_SLICES]);
        assert_eq!(m.hits.slice(3, 15), Some((0.75, 1.0)));
        assert_eq!(m.hits.slice(3, 16), None);
        m.set_slices(PAD_COUNT, &[0.0, 0.5]);
        assert!(m.slices(PAD_COUNT).is_empty());

        assert_eq!(m.recorded_velocity(5, 77), 77);
        m.set_sixteen_levels(SixteenLevels {
            on: true,
            kind: SixteenType::Velocity,
            pad: 40,
        });
        assert_eq!(m.recorded_velocity(16, 77), 8);
        assert_eq!(m.recorded_velocity(31, 77), 127);
        let r = m.hits.resolve(16 + 8, 77, false, &m.kit.pads);
        assert_eq!((r.src, r.velocity), (40, 71.0));
        m.set_full_level(true);
        assert_eq!(m.recorded_velocity(16, 77), 127);
        m.set_sixteen_levels(SixteenLevels {
            on: true,
            kind: SixteenType::Tune,
            pad: 40,
        });
        let r = m.hits.resolve(16 + 3, 77, false, &m.kit.pads);
        assert_eq!((r.velocity, r.semi_offset), (127.0, 0.0));
        let r = m.hits.resolve(16 + 3, 77, true, &m.kit.pads);
        assert_eq!(r.velocity, 77.0);
    }
}
