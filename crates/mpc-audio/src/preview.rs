//! A sample heard while browsing: one voice beside the player, never a pad's, so no sequence
//! records it and no export or resample contains it. The clip is built off the audio thread
//! at the output rate; the audio thread only reads it, fades it in and out, and hands it back
//! to be dropped elsewhere.

/// Frames a preview fades in and out over, so a start or stop does not click.
pub const FADE: usize = 64;

/// A preview's audio at the output rate.
#[derive(Debug, Clone, PartialEq)]
pub struct Clip {
    l: Vec<f32>,
    r: Vec<f32>,
}

impl Clip {
    /// `l`/`r` at `from` Hz resampled to `rate` Hz (linear), at most `max_frames` long.
    pub fn new(l: &[f32], r: &[f32], from: u32, rate: u32, max_frames: usize) -> Clip {
        let n = l.len().min(r.len());
        let step = f64::from(from.max(1)) / f64::from(rate.max(1));
        let frames = (((n as f64) / step).floor() as usize).min(max_frames);
        let at = |x: &[f32], pos: f64| {
            let i = pos as usize;
            let f = (pos - i as f64) as f32;
            let a = x[i.min(n - 1)];
            let b = x[(i + 1).min(n - 1)];
            a + (b - a) * f
        };
        let (mut cl, mut cr) = (Vec::with_capacity(frames), Vec::with_capacity(frames));
        if n > 0 {
            for k in 0..frames {
                let pos = k as f64 * step;
                cl.push(at(l, pos));
                cr.push(at(r, pos));
            }
        }
        Clip { l: cl, r: cr }
    }

    pub fn frames(&self) -> usize {
        self.l.len()
    }
}

#[derive(Debug, Default)]
pub(crate) struct Preview {
    clip: Option<(Box<Clip>, usize)>,
    /// The clip let go, its position and the frames of fade left.
    fading: Option<(Box<Clip>, usize, usize)>,
    /// A finished clip waiting to be handed back.
    done: Option<Box<Clip>>,
}

impl Preview {
    pub(crate) fn playing(&self) -> bool {
        self.clip.is_some()
    }

    /// Starts `clip` (None stops): the one playing fades out. Returns a clip to hand back.
    pub(crate) fn set(&mut self, clip: Option<Box<Clip>>) -> Option<Box<Clip>> {
        let old = self.fading.take().map(|(c, ..)| c);
        self.fading = self.clip.take().map(|(c, pos)| (c, pos, FADE));
        self.clip = clip.map(|c| (c, 0));
        old
    }

    /// Adds the preview into the block at `gain`.
    pub(crate) fn mix(&mut self, l: &mut [f32], r: &mut [f32], gain: f32) {
        if let Some((c, pos)) = self.clip.as_mut() {
            for (i, (ol, or)) in l.iter_mut().zip(r.iter_mut()).enumerate() {
                let p = *pos + i;
                if p >= c.frames() {
                    break;
                }
                let ramp = (p as f32 / FADE as f32).min(1.0);
                *ol += c.l[p] * gain * ramp;
                *or += c.r[p] * gain * ramp;
            }
            *pos += l.len();
            if *pos >= c.frames() {
                self.done = self.clip.take().map(|(c, _)| c);
            }
        }
        if let Some((c, pos, left)) = self.fading.as_mut() {
            for (ol, or) in l.iter_mut().zip(r.iter_mut()) {
                if *left == 0 || *pos >= c.frames() {
                    *left = 0;
                    break;
                }
                let ramp = *left as f32 / FADE as f32;
                *ol += c.l[*pos] * gain * ramp;
                *or += c.r[*pos] * gain * ramp;
                *pos += 1;
                *left -= 1;
            }
        }
    }

    /// A clip that has finished playing or fading, to hand back; call until None.
    pub(crate) fn finished(&mut self) -> Option<Box<Clip>> {
        if let Some(c) = self.done.take() {
            return Some(c);
        }
        if matches!(self.fading, Some((_, _, 0))) {
            return self.fading.take().map(|(c, ..)| c);
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_clip_is_resampled_to_the_output_rate_and_capped() {
        let ramp: Vec<f32> = (0..1000).map(|i| i as f32).collect();
        let c = Clip::new(&ramp, &ramp, 22_050, 44_100, usize::MAX);
        assert_eq!(c.frames(), 2000);
        assert!((c.l[3] - 1.5).abs() < 1e-6);
        assert_eq!(Clip::new(&ramp, &ramp, 44_100, 44_100, 10).frames(), 10);
        assert_eq!(Clip::new(&[], &[], 44_100, 44_100, 10).frames(), 0);
    }

    #[test]
    fn it_fades_in_plays_to_the_end_and_fades_out_when_replaced() {
        let one = vec![1.0f32; 300];
        let mut p = Preview::default();
        assert!(
            p.set(Some(Box::new(Clip::new(&one, &one, 1, 1, 300))))
                .is_none()
        );
        let (mut l, mut r) = (vec![0.0; 256], vec![0.0; 256]);
        p.mix(&mut l, &mut r, 0.5);
        assert_eq!(l[0], 0.0);
        assert!((l[FADE] - 0.5).abs() < 1e-6);
        assert!(p.playing());
        let (mut l, mut r) = (vec![0.0; 256], vec![0.0; 256]);
        p.mix(&mut l, &mut r, 0.5);
        assert!(
            l[43] > 0.0 && l[44] == 0.0,
            "the clip ends after 300 frames"
        );
        assert!(!p.playing());
        assert!(p.finished().is_some() && p.finished().is_none());

        p.set(Some(Box::new(Clip::new(&one, &one, 1, 1, 300))));
        let (mut l, mut r) = (vec![0.0; 128], vec![0.0; 128]);
        p.mix(&mut l, &mut r, 1.0);
        assert!(p.set(None).is_none());
        let (mut l, mut r) = (vec![0.0; 128], vec![0.0; 128]);
        p.mix(&mut l, &mut r, 1.0);
        assert!(
            l[0] > 0.9 && l[FADE / 2] < 0.6 && l[FADE] == 0.0,
            "{:?}",
            &l[..4]
        );
        assert!(p.finished().is_some(), "the faded clip is handed back");
    }
}
