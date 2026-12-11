//! Samples and pads changed while playing: built off the audio thread, swapped in by it.

use std::sync::Arc;

use super::{Mixer, WarpSet};
use crate::pad::PadParams;
use crate::wav::Sample;

/// A kit change ready to swap in: the whole sample list, the pads that changed and, when
/// stretched pads may have changed, their renders. After [`Mixer::swap_kit`] it holds what was
/// replaced, to be dropped outside the callback.
#[derive(Debug, Default)]
pub struct KitChange {
    pub samples: Vec<Arc<Sample>>,
    pub names: Vec<String>,
    pub pads: Vec<(usize, PadParams)>,
    pub warps: Option<Box<WarpSet>>,
}

impl Mixer {
    /// Swaps in a kit change. Voices whose sample was replaced or removed stop; the rest play
    /// on. Never allocates or frees.
    pub fn swap_kit(&mut self, c: &mut KitChange) {
        std::mem::swap(&mut self.kit.samples, &mut c.samples);
        std::mem::swap(&mut self.kit.sample_names, &mut c.names);
        let (new, old) = (&self.kit.samples, &c.samples);
        for v in self.voices.iter_mut().filter(|v| v.active) {
            let kept = matches!(
                (new.get(v.sample), old.get(v.sample)),
                (Some(a), Some(b)) if Arc::ptr_eq(a, b)
            );
            if !kept {
                v.kill();
            }
        }
        for (pad, params) in c.pads.iter_mut() {
            if let Some(p) = self.kit.pads.get_mut(*pad) {
                std::mem::swap(p, params);
            }
        }
        if let Some(w) = c.warps.take() {
            c.warps = Some(self.swap_warps(w));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Kit;

    fn kit() -> Kit {
        let mut kit = Kit {
            samples: vec![Arc::new(Sample::mono(44_100, vec![0.5; 8000]))],
            sample_names: vec!["a".into()],
            ..Kit::default()
        };
        kit.pads[0].sample = Some(0);
        kit
    }

    #[test]
    fn a_new_sample_plays_and_a_replaced_one_stops() {
        let mut m = Mixer::new(kit(), 44_100);
        m.trigger(0, 127);
        let mut next = m.kit().clone();
        next.samples
            .push(Arc::new(Sample::mono(44_100, vec![0.25; 8000])));
        next.sample_names.push("b".into());
        let mut pad = next.pads[1].clone();
        pad.sample = Some(1);
        let mut c = KitChange {
            samples: next.samples.clone(),
            names: next.sample_names.clone(),
            pads: vec![(1, pad)],
            warps: None,
        };
        m.swap_kit(&mut c);
        assert_eq!(m.active_voices(), 1, "pad 0 plays on: its sample is kept");
        assert_eq!(c.samples.len(), 1, "the old list comes back");
        assert_eq!(c.pads[0].1.sample, None, "the old pad comes back");
        m.trigger(1, 127);
        assert_eq!(m.active_voices(), 2);

        let mut c = KitChange {
            samples: vec![Arc::new(Sample::mono(44_100, vec![0.1; 10]))],
            names: vec!["c".into()],
            ..KitChange::default()
        };
        m.swap_kit(&mut c);
        assert_eq!(
            m.active_voices(),
            0,
            "replaced and removed samples stop their voices"
        );
    }
}
