use crate::kit::{Kit, PADS};

pub const MAX_VOICES: usize = 32;

/// Gain for a hit at Vel Sens 127: (v/127)^2.
pub fn velocity_gain(velocity: u8) -> f32 {
    let v = velocity.clamp(1, 127) as f32 / 127.0;
    v * v
}

/// Equal-power pan for -50..50, unity at centre.
pub fn pan_gains(pan: f32) -> (f32, f32) {
    let a = ((pan.clamp(-50.0, 50.0) + 50.0) / 100.0) * std::f32::consts::FRAC_PI_2;
    (
        a.cos() * std::f32::consts::SQRT_2,
        a.sin() * std::f32::consts::SQRT_2,
    )
}

pub fn db_to_gain(db: f32) -> f32 {
    if !db.is_finite() || db <= -200.0 {
        0.0
    } else {
        10f32.powf(db / 20.0)
    }
}

pub fn hermite(buf: &[f32], pos: f64) -> f32 {
    let last = buf.len() as i64 - 1;
    let i = pos.floor() as i64;
    let f = (pos - i as f64) as f32;
    let at = |k: i64| buf[k.clamp(0, last) as usize];
    let (xm1, x0, x1, x2) = (at(i - 1), at(i), at(i + 1), at(i + 2));
    let c1 = 0.5 * (x1 - xm1);
    let c2 = xm1 - 2.5 * x0 + 2.0 * x1 - 0.5 * x2;
    let c3 = 0.5 * (x2 - xm1) + 1.5 * (x0 - x1);
    ((c3 * f + c2) * f + c1) * f + x0
}

#[derive(Debug, Clone, Copy, Default)]
struct Voice {
    active: bool,
    pad: usize,
    sample: usize,
    pos: f64,
    inc: f64,
    seg_start: f64,
    seg_end: f64,
    reverse: bool,
    gain_l: f32,
    gain_r: f32,
    born: u64,
}

pub struct Mixer {
    kit: Kit,
    rate: u32,
    voices: [Voice; MAX_VOICES],
    hits: u64,
}

impl Mixer {
    pub fn new(kit: Kit, output_rate: u32) -> Self {
        Self {
            kit,
            rate: output_rate.max(1),
            voices: [Voice::default(); MAX_VOICES],
            hits: 0,
        }
    }

    pub fn kit(&self) -> &Kit {
        &self.kit
    }

    pub fn output_rate(&self) -> u32 {
        self.rate
    }

    pub fn set_output_rate(&mut self, rate: u32) {
        self.stop_all();
        self.rate = rate.max(1);
    }

    pub fn active_voices(&self) -> usize {
        self.voices.iter().filter(|v| v.active).count()
    }

    pub fn stop_all(&mut self) {
        for v in &mut self.voices {
            v.active = false;
        }
    }

    /// Starts a one-shot voice; false if the pad is out of range, empty or its region is too short.
    pub fn trigger(&mut self, pad: usize, velocity: u8) -> bool {
        if pad >= PADS {
            return false;
        }
        let p = &self.kit.pads[pad];
        let Some(idx) = p.sample else { return false };
        let Some(sample) = self.kit.samples.get(idx) else {
            return false;
        };
        let frames = sample.frames() as f64;
        let seg_start = (p.start.min(p.end) as f64 * frames).floor();
        let seg_end = (p.start.max(p.end) as f64 * frames).ceil();
        if seg_end - seg_start < 2.0 {
            return false;
        }
        let tune = (p.semi as f64 + p.fine as f64 / 100.0) / 12.0;
        let inc = sample.rate as f64 / self.rate as f64 * 2f64.powf(tune);
        let g = db_to_gain(p.volume_db) * velocity_gain(velocity);
        let (pl, pr) = pan_gains(p.pan);
        self.hits += 1;
        let slot = self.free_slot();
        self.voices[slot] = Voice {
            active: true,
            pad,
            sample: idx,
            pos: if p.reverse { seg_end - 1.0 } else { seg_start },
            inc,
            seg_start,
            seg_end,
            reverse: p.reverse,
            gain_l: g * pl,
            gain_r: g * pr,
            born: self.hits,
        };
        true
    }

    fn free_slot(&self) -> usize {
        if let Some(i) = self.voices.iter().position(|v| !v.active) {
            return i;
        }
        let mut oldest = 0;
        for (i, v) in self.voices.iter().enumerate() {
            if v.born < self.voices[oldest].born {
                oldest = i;
            }
        }
        oldest
    }

    pub fn pads_sounding(&self) -> [bool; PADS] {
        let mut out = [false; PADS];
        for v in self.voices.iter().filter(|v| v.active) {
            out[v.pad] = true;
        }
        out
    }

    /// Overwrites `l` and `r` (equal length) with the next frames. Never allocates.
    pub fn render(&mut self, l: &mut [f32], r: &mut [f32]) {
        let n = l.len().min(r.len());
        l[..n].fill(0.0);
        r[..n].fill(0.0);
        let samples = &self.kit.samples;
        for v in self.voices.iter_mut().filter(|v| v.active) {
            let s = &samples[v.sample];
            for i in 0..n {
                l[i] += hermite(&s.l, v.pos) * v.gain_l;
                r[i] += hermite(&s.r, v.pos) * v.gain_r;
                if v.reverse {
                    v.pos -= v.inc;
                    if v.pos < v.seg_start {
                        v.active = false;
                        break;
                    }
                } else {
                    v.pos += v.inc;
                    if v.pos >= v.seg_end {
                        v.active = false;
                        break;
                    }
                }
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hit {
    pub frame: usize,
    pub pad: usize,
    pub velocity: u8,
}

/// Renders `frames` frames with each hit starting exactly at its frame.
pub fn render_offline(mixer: &mut Mixer, hits: &[Hit], frames: usize) -> (Vec<f32>, Vec<f32>) {
    let mut l = vec![0.0; frames];
    let mut r = vec![0.0; frames];
    let mut hits = hits.to_vec();
    hits.sort_by_key(|h| h.frame);
    let mut at = 0;
    let mut next = 0;
    while at < frames {
        while next < hits.len() && hits[next].frame <= at {
            mixer.trigger(hits[next].pad, hits[next].velocity);
            next += 1;
        }
        let until = hits.get(next).map_or(frames, |h| h.frame.min(frames));
        mixer.render(&mut l[at..until], &mut r[at..until]);
        at = until;
    }
    (l, r)
}
