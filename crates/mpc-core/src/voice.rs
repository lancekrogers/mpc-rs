//! One playing sample voice: position, envelopes, filter and gain. Preallocated and reused.

use crate::dsp::{PadFilter, hermite, smooth_coef};
use crate::pad::{DecayFrom, FilterType, PadParams};
use crate::params::{db_to_gain, env_seconds, js_round, pan_gains, velocity_gain};

const FILTER_STEP: u64 = 16;

/// Rate-dependent constants, computed once per output rate.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Rates {
    pub sr: f64,
    /// Click-free cut for steals, mute groups and mono retriggers (3 ms).
    pub fade_frames: f64,
    gain_coef: f64,
    cutoff_coef: f64,
}

impl Rates {
    pub fn new(sr: f64) -> Self {
        Self {
            sr,
            fade_frames: js_round(0.003 * sr),
            gain_coef: smooth_coef(0.005, sr),
            cutoff_coef: 1.0 - (1.0 - smooth_coef(0.005, sr)).powi(FILTER_STEP as i32),
        }
    }
}

/// Where a voice reads its audio: the kit sample, or the pad's prepared warp render.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Source {
    #[default]
    Sample,
    /// Index of the render in the mixer's warp set.
    Warp(usize),
}

pub(crate) struct Start {
    pub pad: usize,
    pub sample: usize,
    pub source: Source,
    pub seg_start: f64,
    pub seg_end: f64,
    pub loop_start: f64,
    pub reverse: bool,
    pub inc: f64,
    pub velocity: f64,
    pub delay: f64,
    pub params_pad: usize,
    pub cutoff: f64,
    pub filter_type: Option<FilterType>,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Voice {
    pub active: bool,
    pub pad: usize,
    pub age: u64,
    pub sample: usize,
    pub source: Source,
    /// The pad whose parameters the voice follows (another pad under 16 Levels).
    pub params_pad: usize,
    cutoff_override: f64,
    type_override: Option<FilterType>,
    pos: f64,
    inc: f64,
    dir: f64,
    seg_start: f64,
    seg_end: f64,
    loop_start: f64,
    looping: bool,
    delay: u64,
    t: u64,
    vel_gain: f64,
    gl: f64,
    gr: f64,
    tgt_l: f64,
    tgt_r: f64,
    attack_f: f64,
    decay_f: f64,
    decay_from_end: bool,
    note_on: bool,
    releasing: bool,
    rel_t: f64,
    rel_f: f64,
    rel_level: f64,
    level: f64,
    fading: bool,
    fade_t: f64,
    filter: PadFilter,
    cutoff_cur: f64,
    f_att_f: f64,
    f_dec_f: f64,
    f_dec_from_end: bool,
    f_rel_f: f64,
    f_rel_level: f64,
    f_level: f64,
}

impl Default for Voice {
    fn default() -> Self {
        Self {
            active: false,
            pad: 0,
            age: 0,
            sample: 0,
            source: Source::Sample,
            params_pad: 0,
            cutoff_override: -1.0,
            type_override: None,
            pos: 0.0,
            inc: 1.0,
            dir: 1.0,
            seg_start: 0.0,
            seg_end: 0.0,
            loop_start: 0.0,
            looping: false,
            delay: 0,
            t: 0,
            vel_gain: 1.0,
            gl: 0.0,
            gr: 0.0,
            tgt_l: 0.0,
            tgt_r: 0.0,
            attack_f: 0.0,
            decay_f: 0.0,
            decay_from_end: true,
            note_on: false,
            releasing: false,
            rel_t: 0.0,
            rel_f: 0.0,
            rel_level: 1.0,
            level: 1.0,
            fading: false,
            fade_t: 0.0,
            filter: PadFilter::default(),
            cutoff_cur: 127.0,
            f_att_f: 0.0,
            f_dec_f: 0.0,
            f_dec_from_end: true,
            f_rel_f: 0.0,
            f_rel_level: 1.0,
            f_level: 0.0,
        }
    }
}

impl Voice {
    /// Where the voice reads, as a fraction of its sample (`len` frames), or of the pad's
    /// Start..End (`span`) when it reads a warp render.
    pub fn playhead(&self, len: usize, span: (f64, f64)) -> f64 {
        match self.source {
            Source::Sample => self.pos / len.max(1) as f64,
            Source::Warp(_) => {
                let seg = (self.seg_end - self.seg_start).max(1.0);
                span.0 + (span.1 - span.0) * ((self.pos - self.seg_start) / seg).clamp(0.0, 1.0)
            }
        }
    }

    pub fn sounding(&self) -> bool {
        self.active && !self.fading
    }

    pub fn released(&self) -> bool {
        self.releasing
    }

    pub fn start(&mut self, s: &Start, p: &PadParams, age: u64, rates: &Rates) {
        let sr = rates.sr;
        let seg_end = s.seg_end.max(s.seg_start + 1.0);
        let loop_start = s.loop_start.max(s.seg_start).min(seg_end - 1.0);
        *self = Voice {
            active: true,
            pad: s.pad,
            age,
            sample: s.sample,
            source: s.source,
            params_pad: s.params_pad,
            cutoff_override: s.cutoff,
            type_override: s.filter_type,
            pos: if s.reverse {
                seg_end - 1.0
            } else {
                s.seg_start
            },
            inc: s.inc,
            dir: if s.reverse { -1.0 } else { 1.0 },
            seg_start: s.seg_start,
            seg_end,
            loop_start,
            looping: p.looping && seg_end - loop_start >= 2.0,
            delay: js_round(s.delay).max(0.0) as u64,
            vel_gain: velocity_gain(s.velocity, p.vel_sens),
            attack_f: env_seconds(p.amp_attack) * sr,
            decay_f: env_seconds(p.amp_decay) * sr,
            decay_from_end: p.amp_decay_from == DecayFrom::End,
            note_on: p.note_on,
            level: self.level,
            rel_level: self.rel_level,
            rel_f: self.rel_f,
            f_att_f: env_seconds(p.fenv_attack) * sr,
            f_dec_f: env_seconds(p.fenv_decay) * sr,
            f_dec_from_end: p.fenv_decay_from == DecayFrom::End,
            f_rel_level: self.f_rel_level,
            f_rel_f: self.f_rel_f,
            filter: self.filter,
            ..Voice::default()
        };
        self.filter
            .set_type(self.type_override.unwrap_or(p.filter_type));
        self.filter.reset();
        self.refresh(p);
        self.gl = self.tgt_l;
        self.gr = self.tgt_r;
        self.cutoff_cur = self.cutoff_target(p);
        self.filter.set(self.cutoff_cur, p.reso, sr);
    }

    /// Re-reads the pad's live volume, pan, mute and filter type (once per block).
    pub fn refresh(&mut self, p: &PadParams) {
        let mute = if p.mute { 0.0 } else { 1.0 };
        let g = db_to_gain(p.volume_db) * self.vel_gain * mute;
        let (l, r) = pan_gains(p.pan);
        self.tgt_l = g * l;
        self.tgt_r = g * r;
        self.filter
            .set_type(self.type_override.unwrap_or(p.filter_type));
    }

    /// Note On: the pad was let go.
    pub fn release(&mut self, p: &PadParams, rates: &Rates) {
        if !self.active || self.releasing || self.fading {
            return;
        }
        self.releasing = true;
        self.rel_t = 0.0;
        self.rel_level = self.level;
        self.rel_f = rates.fade_frames.max(env_seconds(p.amp_decay) * rates.sr);
        self.f_rel_level = self.f_level;
        self.f_rel_f = rates.fade_frames.max(env_seconds(p.fenv_decay) * rates.sr);
    }

    /// A short fade to silence: stealing, choking, stopping.
    pub fn fade_out(&mut self) {
        if !self.active || self.fading {
            return;
        }
        if self.delay > 0 {
            self.active = false;
            return;
        }
        self.fading = true;
        self.fade_t = 0.0;
    }

    pub fn kill(&mut self) {
        self.active = false;
    }

    fn cutoff_target(&self, p: &PadParams) -> f64 {
        let base = if self.cutoff_override >= 0.0 {
            self.cutoff_override
        } else {
            p.cutoff
        };
        (base + p.fenv_depth * self.f_level).min(127.0)
    }

    /// Output frames left before the segment end in the playing direction.
    fn remaining(&self) -> f64 {
        let left = if self.dir > 0.0 {
            self.seg_end - self.pos
        } else {
            self.pos - self.seg_start
        };
        left / self.inc
    }

    fn amp_level(&self) -> f64 {
        let t = self.t as f64;
        let atk = if self.attack_f > 0.0 && t < self.attack_f {
            t / self.attack_f
        } else {
            1.0
        };
        let mut dec = 1.0;
        if !self.note_on {
            if !self.decay_from_end {
                let into = t - self.attack_f;
                if into > 0.0 {
                    dec = if self.decay_f > 0.0 {
                        (1.0 - into / self.decay_f).max(0.0)
                    } else {
                        0.0
                    };
                }
            } else if !self.looping && self.decay_f > 0.0 {
                let rem = self.remaining();
                if rem < self.decay_f {
                    dec = (rem / self.decay_f).max(0.0);
                }
            }
        }
        atk * dec * dec
    }

    fn filter_level(&self) -> f64 {
        if self.releasing {
            return self.f_rel_level * (1.0 - self.rel_t / self.f_rel_f).max(0.0);
        }
        let t = self.t as f64;
        if self.f_att_f > 0.0 && t < self.f_att_f {
            return t / self.f_att_f;
        }
        if self.note_on {
            return 1.0;
        }
        if !self.f_dec_from_end {
            let into = t - self.f_att_f;
            return if self.f_dec_f > 0.0 {
                (1.0 - into / self.f_dec_f).max(0.0)
            } else {
                0.0
            };
        }
        if self.looping || self.f_dec_f <= 0.0 {
            return 1.0;
        }
        let rem = self.remaining();
        if rem < self.f_dec_f {
            (rem / self.f_dec_f).max(0.0)
        } else {
            1.0
        }
    }

    /// Mixes into `out_l`/`out_r` (one segment of the block) from the buffers `l`/`r`.
    pub fn render(
        &mut self,
        p: &PadParams,
        l: &[f32],
        r: &[f32],
        out_l: &mut [f32],
        out_r: &mut [f32],
        rates: &Rates,
    ) {
        if !self.active {
            return;
        }
        let filtered = self.filter.active();
        let reso = p.reso;
        for (ol, or) in out_l.iter_mut().zip(out_r.iter_mut()) {
            if self.delay > 0 {
                self.delay -= 1;
                continue;
            }
            if filtered && self.t.is_multiple_of(FILTER_STEP) {
                if p.fenv_depth > 0.0 {
                    self.f_level = self.filter_level();
                }
                self.cutoff_cur += (self.cutoff_target(p) - self.cutoff_cur) * rates.cutoff_coef;
                self.filter.set(self.cutoff_cur, reso, rates.sr);
            }
            let mut env;
            if self.releasing {
                env = self.rel_level * (1.0 - self.rel_t / self.rel_f);
                self.rel_t += 1.0;
                if self.rel_t >= self.rel_f {
                    self.kill();
                    return;
                }
            } else {
                env = self.amp_level();
                self.level = env;
                let t = self.t as f64;
                if env <= 0.0 && !self.note_on && !self.decay_from_end && t > self.attack_f {
                    self.kill();
                    return;
                }
            }
            if self.fading {
                env *= 1.0 - self.fade_t / rates.fade_frames;
                self.fade_t += 1.0;
                if self.fade_t >= rates.fade_frames {
                    self.kill();
                    return;
                }
            }
            self.gl += (self.tgt_l - self.gl) * rates.gain_coef;
            self.gr += (self.tgt_r - self.gr) * rates.gain_coef;
            let mut sl = hermite(l, self.pos);
            let mut sr = hermite(r, self.pos);
            if filtered {
                sl = self.filter.tick(0, sl);
                sr = self.filter.tick(1, sr);
            }
            *ol = (*ol as f64 + sl * env * self.gl) as f32;
            *or = (*or as f64 + sr * env * self.gr) as f32;
            self.t += 1;
            if !self.advance() {
                self.kill();
                return;
            }
        }
    }

    /// Steps the play position; false when a non-looping voice runs off its segment.
    fn advance(&mut self) -> bool {
        self.pos += self.inc * self.dir;
        let span = self.seg_end - self.loop_start;
        if self.dir > 0.0 {
            if self.pos >= self.seg_end {
                if !self.looping {
                    return false;
                }
                self.pos = self.loop_start + ((self.pos - self.seg_end) % span);
            }
        } else {
            let low = if self.looping {
                self.loop_start
            } else {
                self.seg_start
            };
            if self.pos < low {
                if !self.looping {
                    return false;
                }
                self.pos = self.seg_end - 1.0 - ((low - self.pos) % span);
            }
        }
        true
    }
}
