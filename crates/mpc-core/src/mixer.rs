use crate::fx::Fx;
use crate::kit::{Kit, PAD_COUNT};
use crate::pad::{PadParams, Warp, WarpMode};
use crate::params::{db_to_gain, offset_seconds};
use crate::project::AutoParam;
use crate::stretch::time_stretch;
use crate::voice::{Rates, Source, Start, Voice};

mod hits;
mod live;

pub use live::KitChange;

pub const MAX_VOICES: usize = 32;
/// Extra slots so fading voices never block a new one.
const POOL: usize = MAX_VOICES + 8;
/// Parameter refresh and the kit-volume ramp run on blocks of this many frames.
pub const BLOCK: usize = 256;
/// Last-resort guard: NaN becomes 0, overs stop at ±4.
const LIMIT: f64 = 4.0;
/// The master limiter acts above 0 dBFS, pulls down to -1 dBFS and lets go over about 80 ms.
const CEILING: f64 = 1.0;
const LIMITER_TARGET: f64 = 0.891;

type WarpKey = (usize, usize, usize, usize, f64);

struct Warped {
    /// Pad, sample, window start and end, length factor.
    key: WarpKey,
    l: Vec<f32>,
    r: Vec<f32>,
}

/// Time-stretched renders of the Stretch-warped pads, one per pad and tempo. Built outside
/// the audio callback; the mixer only looks them up.
#[derive(Default)]
pub struct WarpSet {
    renders: Vec<Warped>,
}

impl std::fmt::Debug for WarpSet {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "WarpSet({} renders)", self.renders.len())
    }
}

impl WarpSet {
    /// Renders every warped pad of `kit` at each of `bpms`.
    pub fn build(kit: &Kit, bpms: &[f64]) -> WarpSet {
        let mut set = WarpSet::default();
        for pad in 0..kit.pads.len().min(PAD_COUNT) {
            for &bpm in bpms {
                let Some((key, sample)) = warp_key(kit, pad, bpm) else {
                    continue;
                };
                if set.find(key).is_some() {
                    continue;
                }
                let (_, _, s, e, factor) = key;
                let (l, r) = time_stretch(&sample.l[s..e], &sample.r[s..e], factor);
                set.renders.push(Warped { key, l, r });
            }
        }
        set
    }

    fn find(&self, key: WarpKey) -> Option<usize> {
        self.renders.iter().position(|w| w.key == key)
    }

    pub fn len(&self) -> usize {
        self.renders.len()
    }

    pub fn is_empty(&self) -> bool {
        self.renders.is_empty()
    }
}

/// The render a pad needs at `bpm`, if it is stretched at all.
fn warp_key(kit: &Kit, pad: usize, bpm: f64) -> Option<(WarpKey, &crate::Sample)> {
    let p = kit.pads.get(pad)?;
    let idx = p.sample?;
    let sample = kit.samples.get(idx)?;
    if p.warp_mode != WarpMode::Stretch {
        return None;
    }
    let n = sample.frames() as f64;
    let win_s = (p.start.min(p.end) * n).floor() as usize;
    let win_e = (p.start.max(p.end) * n).ceil() as usize;
    let factor = warp_factor(p, (win_e - win_s) as f64, sample.rate as f64, bpm);
    if win_e - win_s < 2 || (factor - 1.0).abs() <= 1e-4 {
        return None;
    }
    Some(((pad, idx, win_s, win_e, factor), sample))
}

pub struct Mixer {
    pub(crate) kit: Kit,
    rate: u32,
    rates: Rates,
    limiter_release: f64,
    voices: [Voice; POOL],
    age: u64,
    pub(crate) bpm: f64,
    tempos: Vec<f64>,
    warp_misses: u64,
    kit_db: f64,
    main_volume: f64,
    gain_now: f64,
    lim_gain: f64,
    block_pos: usize,
    block_g0: f64,
    block_step: f64,
    block_target: f64,
    bus_l: [f32; BLOCK],
    bus_r: [f32; BLOCK],
    warps: Box<WarpSet>,
    hits: hits::Hits,
    fx: Option<Box<Fx>>,
}

impl Mixer {
    /// Prepares warp renders, so call it outside the audio callback.
    pub fn new(kit: Kit, output_rate: u32) -> Self {
        let rate = output_rate.max(1);
        let mut m = Self {
            bpm: kit.bpm,
            kit_db: kit.volume_db,
            kit,
            rate,
            rates: Rates::new(rate as f64),
            limiter_release: limiter_release(rate),
            voices: [Voice::default(); POOL],
            age: 0,
            tempos: Vec::new(),
            warp_misses: 0,
            main_volume: 1.0,
            gain_now: 1.0,
            lim_gain: 1.0,
            block_pos: 0,
            block_g0: 1.0,
            block_step: 0.0,
            block_target: 1.0,
            bus_l: [0.0; BLOCK],
            bus_r: [0.0; BLOCK],
            warps: Box::default(),
            hits: hits::Hits::default(),
            fx: None,
        };
        m.prepare_warps();
        m
    }

    /// Prepares warp renders for every tempo in `bpms` as well as the current one, so the
    /// tempo can change inside the audio callback. Not for the audio callback.
    pub fn prepare_tempos(&mut self, bpms: &[f64]) {
        self.tempos.clear();
        self.tempos.push(self.bpm);
        for &b in bpms {
            if !self.tempos.contains(&b) {
                self.tempos.push(b);
            }
        }
        self.prepare_warps();
    }

    /// Tempos with prepared warp renders.
    pub fn tempos(&self) -> &[f64] {
        &self.tempos
    }

    /// Tempo for Offset and Seq warp, without preparing renders: a Stretch-warped pad whose
    /// render was not prepared stays silent and is counted in `warp_misses`.
    pub fn set_tempo(&mut self, bpm: f64) {
        self.bpm = bpm;
    }

    pub fn bpm(&self) -> f64 {
        self.bpm
    }

    /// Hits of Stretch-warped pads that found no prepared render.
    pub fn warp_misses(&self) -> u64 {
        self.warp_misses
    }

    /// Installs renders built with `WarpSet::build` and returns the old set, to be dropped
    /// outside the callback. Voices playing a render move to the same render in the new set,
    /// or stop if it has none.
    pub fn swap_warps(&mut self, new: Box<WarpSet>) -> Box<WarpSet> {
        let old = std::mem::replace(&mut self.warps, new);
        for v in self.voices.iter_mut().filter(|v| v.active) {
            if let Source::Warp(i) = v.source {
                match old.renders.get(i).and_then(|w| self.warps.find(w.key)) {
                    Some(j) => v.source = Source::Warp(j),
                    None => v.kill(),
                }
            }
        }
        old
    }

    /// Sets one automated parameter and lets the pad's voices pick it up at once.
    pub fn set_param(&mut self, pad: usize, param: AutoParam, value: f64) {
        let Some(p) = self.kit.pads.get_mut(pad) else {
            return;
        };
        let was_muted = p.mute;
        set_param_value(p, param, value);
        if p.mute && !was_muted {
            self.cut_pad(pad);
        }
        for v in self.voices.iter_mut().filter(|v| v.active && v.pad == pad) {
            v.refresh(&self.kit.pads[v.params_pad]);
        }
    }

    pub fn kit(&self) -> &Kit {
        &self.kit
    }

    pub fn output_rate(&self) -> u32 {
        self.rate
    }

    pub fn set_output_rate(&mut self, rate: u32) {
        for v in &mut self.voices {
            v.kill();
        }
        self.rate = rate.max(1);
        self.rates = Rates::new(self.rate as f64);
        self.limiter_release = limiter_release(self.rate);
        if let Some(settings) = self.fx.as_ref().map(|fx| fx.settings()) {
            self.install_fx().apply_settings(&settings);
        }
    }

    /// Puts the effects behind the voices. Allocates their state; not for the audio callback.
    pub fn install_fx(&mut self) -> &mut Fx {
        self.fx.insert(Box::new(Fx::new(self.rate)))
    }

    pub fn fx(&self) -> Option<&Fx> {
        self.fx.as_deref()
    }

    pub fn fx_mut(&mut self) -> Option<&mut Fx> {
        self.fx.as_deref_mut()
    }

    /// Knob FX routing of a pad's sounding voices, after a hit or release on it.
    pub(super) fn route_fx(&mut self, pad: usize) {
        if let Some(fx) = self.fx.as_deref_mut() {
            let on = fx.routes(pad);
            for (slot, v) in self.voices.iter().enumerate() {
                if v.active && v.pad == pad {
                    fx.route[slot] = on;
                }
            }
        }
    }

    /// Replaces a pad's parameters. Rebuilds its warp render, so not for the audio callback.
    pub fn set_pad(&mut self, pad: usize, params: PadParams) {
        if pad >= PAD_COUNT {
            return;
        }
        let mute = params.mute;
        self.kit.pads[pad] = params;
        if mute {
            self.cut_pad(pad);
        }
        self.prepare_warps();
    }

    /// Tempo for Offset and Seq warp. Rebuilds warp renders, so not for the audio callback.
    pub fn set_bpm(&mut self, bpm: f64) {
        self.bpm = bpm;
        if !self.tempos.contains(&bpm) {
            self.tempos.push(bpm);
        }
        self.prepare_warps();
    }

    pub fn set_kit_volume_db(&mut self, db: f64) {
        self.kit_db = db;
    }

    /// 0..1, applied squared.
    pub fn set_main_volume(&mut self, value: f64) {
        self.main_volume = value.clamp(0.0, 1.0);
    }

    /// Voices still sounding (fading ones excluded).
    pub fn active_voices(&self) -> usize {
        self.voices.iter().filter(|v| v.sounding()).count()
    }

    /// Each pad's newest sounding voice: where it reads, 0..1 of the sample; NaN for none.
    pub fn playheads(&self, out: &mut [f32; PAD_COUNT]) {
        out.fill(f32::NAN);
        let mut age = [0u64; PAD_COUNT];
        for v in self.voices.iter().filter(|v| v.sounding()) {
            if v.age <= age[v.pad] && !out[v.pad].is_nan() {
                continue;
            }
            let len = self.kit.samples.get(v.sample).map_or(1, |s| s.frames());
            let p = &self.kit.pads[v.params_pad.min(PAD_COUNT - 1)];
            out[v.pad] = v.playhead(len, (p.start, p.end)) as f32;
            age[v.pad] = v.age;
        }
    }

    pub fn pads_sounding(&self) -> [bool; PAD_COUNT] {
        let mut out = [false; PAD_COUNT];
        for v in self.voices.iter().filter(|v| v.sounding()) {
            out[v.pad] = true;
        }
        out
    }

    /// Fades every voice out.
    pub fn stop_all(&mut self) {
        for v in &mut self.voices {
            v.fade_out();
        }
    }

    /// Note On pads release; One Shot pads ignore it.
    pub fn release(&mut self, pad: usize) {
        self.route_fx(pad);
        for v in &mut self.voices {
            let p = &self.kit.pads[v.params_pad];
            if v.active && v.pad == pad && p.note_on {
                v.release(p, &self.rates);
            }
        }
    }

    /// Plays a pad, and the pad it links to. False if the pad did not start a voice.
    pub fn trigger(&mut self, pad: usize, velocity: u8) -> bool {
        self.play(pad, velocity, None, false)
    }

    fn cut_pad(&mut self, pad: usize) {
        for v in &mut self.voices {
            if v.active && v.pad == pad {
                v.fade_out();
            }
        }
    }

    fn start_pad(&mut self, pad: usize, velocity: u8, slice: Option<usize>, seq: bool) -> bool {
        if self.kit.pads.get(pad).is_none_or(|own| own.mute) {
            return false;
        }
        let hit = self.hits.resolve(pad, velocity, seq, &self.kit.pads);
        let p = &self.kit.pads[hit.src];
        let Some(sample_idx) = p.sample.filter(|_| !p.mute) else {
            return false;
        };
        let Some(sample) = self.kit.samples.get(sample_idx) else {
            return false;
        };
        let frames = sample.frames();
        if frames < 2 {
            return false;
        }
        if p.looping && !p.note_on {
            let mut stopped = false;
            for v in &mut self.voices {
                if v.sounding() && v.pad == pad && !v.released() {
                    v.fade_out();
                    stopped = true;
                }
            }
            if stopped {
                return false;
            }
        }
        if p.mono {
            for v in &mut self.voices {
                if v.active && v.pad == pad {
                    v.fade_out();
                }
            }
        }
        if p.mute_group > 0 {
            for v in &mut self.voices {
                if v.active
                    && v.pad != pad
                    && self.kit.pads[v.params_pad].mute_group == p.mute_group
                {
                    v.fade_out();
                }
            }
        }

        let n = frames as f64;
        let win_s = (p.start.min(p.end) * n).floor();
        let win_e = (p.start.max(p.end) * n).ceil();
        let (mut s, mut e) = (win_s, win_e);
        let mut loop_start = if p.loop_lock {
            s
        } else {
            (p.loop_point * n).floor()
        };
        if let Some((a, b)) = slice.and_then(|i| self.hits.slice(hit.src, i)) {
            let span = e - s;
            e = s + (b * span).ceil();
            s += (a * span).floor();
            loop_start = s;
        }
        if e - s < 2.0 {
            return false;
        }
        let mut rate = 2f64.powf((p.semi + hit.semi_offset + p.fine / 100.0) / 12.0);
        let mut source = Source::Sample;
        let factor = warp_factor(p, win_e - win_s, sample.rate as f64, self.bpm);
        if (factor - 1.0).abs() > 1e-4 {
            if p.warp_mode == WarpMode::Pitch {
                rate = 2f64.powf(hit.semi_offset / 12.0) / factor;
            } else {
                let key = (hit.src, sample_idx, win_s as usize, win_e as usize, factor);
                let Some(i) = self.warps.find(key) else {
                    self.warp_misses += 1;
                    return false;
                };
                source = Source::Warp(i);
                let len = self.warps.renders[i].l.len() as f64;
                let at = |x: f64| ((x - win_s) * factor).round().min(len);
                loop_start = at(loop_start.max(s).min(e));
                s = at(s);
                e = at(e);
            }
        }
        let start = Start {
            pad,
            sample: sample_idx,
            source,
            seg_start: s,
            seg_end: e,
            loop_start,
            reverse: p.reverse,
            inc: sample.rate as f64 / self.rate as f64 * rate,
            velocity: hit.velocity,
            delay: offset_seconds(p.offset, self.bpm) * self.rates.sr,
            params_pad: hit.src,
            cutoff: hit.cutoff,
            filter_type: hit.filter_type,
        };
        let slot = self.alloc_voice();
        self.age += 1;
        self.voices[slot].start(&start, &self.kit.pads[hit.src], self.age, &self.rates);
        true
    }

    /// First free slot; at the voice limit the oldest sounding voice fades, and a full pool
    /// reuses the oldest fading voice.
    fn alloc_voice(&mut self) -> usize {
        let mut sounding = 0;
        let mut oldest: Option<usize> = None;
        let mut oldest_fading: Option<usize> = None;
        let mut free = None;
        for (i, v) in self.voices.iter().enumerate() {
            if !v.active {
                free = free.or(Some(i));
                continue;
            }
            let slot = if v.sounding() {
                sounding += 1;
                &mut oldest
            } else {
                &mut oldest_fading
            };
            if slot.is_none_or(|o| v.age < self.voices[o].age) {
                *slot = Some(i);
            }
        }
        if sounding >= MAX_VOICES
            && let Some(o) = oldest
        {
            self.voices[o].fade_out();
        }
        if let Some(f) = free {
            return f;
        }
        let victim = oldest_fading.or(oldest).unwrap_or(0);
        self.voices[victim].kill();
        victim
    }

    fn prepare_warps(&mut self) {
        if !self.tempos.contains(&self.bpm) {
            self.tempos.push(self.bpm);
        }
        let set = Box::new(WarpSet::build(&self.kit, &self.tempos));
        drop(self.swap_warps(set));
    }

    /// Overwrites `l` and `r` (equal length) with the next frames. Never allocates.
    pub fn render(&mut self, l: &mut [f32], r: &mut [f32]) {
        let n = l.len().min(r.len());
        let mut done = 0;
        while done < n {
            let a = self.span_start();
            let m = (n - done).min(BLOCK - a);
            self.render_voices(a, a + m);
            self.span_end(a, &mut l[done..done + m], &mut r[done..done + m]);
            done += m;
        }
    }

    /// Starts the next span inside the current 256-frame block (refreshing the voices at a
    /// block start) and returns its offset in the block.
    pub(crate) fn span_start(&mut self) -> usize {
        if self.block_pos == 0 {
            self.begin_block();
        }
        self.block_pos
    }

    /// Master stage for the span `[a, a + out.len())` of the block, then moves on.
    pub(crate) fn span_end(&mut self, a: usize, out_l: &mut [f32], out_r: &mut [f32]) {
        let b = a + out_l.len();
        if let Some(fx) = self.fx.as_deref_mut() {
            if a == 0 {
                fx.begin_block(self.bpm);
            }
            fx.process(&mut self.bus_l, &mut self.bus_r, a, b);
        }
        self.master(a, out_l, out_r);
        self.block_pos = if b == BLOCK { 0 } else { b };
        if b == BLOCK {
            self.gain_now = self.block_target;
        }
    }

    pub fn main_volume(&self) -> f64 {
        self.main_volume
    }

    fn begin_block(&mut self) {
        self.bus_l.fill(0.0);
        self.bus_r.fill(0.0);
        for v in self.voices.iter_mut().filter(|v| v.active) {
            v.refresh(&self.kit.pads[v.params_pad]);
        }
        self.block_target = db_to_gain(self.kit_db) * self.main_volume * self.main_volume;
        self.block_g0 = self.gain_now;
        self.block_step = (self.block_target - self.block_g0) / BLOCK as f64;
        if let Some(fx) = self.fx.as_deref_mut() {
            fx.clear_bus();
            for (slot, v) in self.voices.iter().enumerate().filter(|(_, v)| v.active) {
                fx.route[slot] = fx.routes(v.pad);
            }
        }
    }

    pub(crate) fn render_voices(&mut self, a: usize, b: usize) {
        if b <= a {
            return;
        }
        let Mixer {
            kit,
            voices,
            warps,
            bus_l,
            bus_r,
            rates,
            fx,
            ..
        } = self;
        for (slot, v) in voices.iter_mut().enumerate().filter(|(_, v)| v.active) {
            let (l, r) = match v.source {
                Source::Sample => {
                    let s = &kit.samples[v.sample];
                    (&s.l[..], &s.r[..])
                }
                Source::Warp(i) => match warps.renders.get(i) {
                    Some(w) => (&w.l[..], &w.r[..]),
                    None => {
                        v.kill();
                        continue;
                    }
                },
            };
            let p = &kit.pads[v.params_pad];
            let (out_l, out_r) = match fx.as_deref_mut() {
                Some(fx) if fx.route[slot] => (&mut fx.knob_l[..], &mut fx.knob_r[..]),
                _ => (&mut bus_l[..], &mut bus_r[..]),
            };
            v.render(p, l, r, &mut out_l[a..b], &mut out_r[a..b], rates);
        }
    }

    /// Kit/main gain ramp, NaN and over guard, master limiter.
    fn master(&mut self, at: usize, out_l: &mut [f32], out_r: &mut [f32]) {
        let mut lim = self.lim_gain;
        for (k, (ol, or)) in out_l.iter_mut().zip(out_r.iter_mut()).enumerate() {
            let i = at + k;
            let g = self.block_g0 + self.block_step * (i + 1) as f64;
            let l = guard(self.bus_l[i] as f64 * g);
            let r = guard(self.bus_r[i] as f64 * g);
            let (mut l, mut r) = (l, r);
            let peak = l.abs().max(r.abs());
            if peak * lim > CEILING {
                lim = LIMITER_TARGET / peak;
            }
            if lim != 1.0 {
                l *= lim;
                r *= lim;
                lim += (1.0 - lim) * self.limiter_release;
                if lim > 0.99999 {
                    lim = 1.0;
                }
            }
            *ol = l as f32;
            *or = r as f32;
        }
        self.lim_gain = lim;
    }
}

fn guard(x: f64) -> f64 {
    if (-LIMIT..=LIMIT).contains(&x) {
        x
    } else if x > LIMIT {
        LIMIT
    } else if x < -LIMIT {
        -LIMIT
    } else {
        0.0
    }
}

fn limiter_release(rate: u32) -> f64 {
    1.0 - (-1.0 / (0.08 * rate as f64)).exp()
}

/// An automated parameter's value; the mute is 1 or 0.
pub(crate) fn param_value(p: &PadParams, param: AutoParam) -> f64 {
    match param {
        AutoParam::Volume => p.volume_db,
        AutoParam::Pan => p.pan,
        AutoParam::Semi => p.semi,
        AutoParam::Fine => p.fine,
        AutoParam::AmpAttack => p.amp_attack,
        AutoParam::AmpDecay => p.amp_decay,
        AutoParam::FenvAttack => p.fenv_attack,
        AutoParam::FenvDecay => p.fenv_decay,
        AutoParam::FenvDepth => p.fenv_depth,
        AutoParam::VelSens => p.vel_sens,
        AutoParam::Offset => p.offset,
        AutoParam::Cutoff => p.cutoff,
        AutoParam::Reso => p.reso,
        AutoParam::Mute => f64::from(u8::from(p.mute)),
    }
}

/// Sets an automated parameter; the mute is on from 0.5.
pub(crate) fn set_param_value(p: &mut PadParams, param: AutoParam, value: f64) {
    match param {
        AutoParam::Mute => p.mute = value >= 0.5,
        other => *param_field(p, other) = value,
    }
}

fn param_field(p: &mut PadParams, param: AutoParam) -> &mut f64 {
    match param {
        AutoParam::Volume => &mut p.volume_db,
        AutoParam::Pan => &mut p.pan,
        AutoParam::Semi => &mut p.semi,
        AutoParam::Fine => &mut p.fine,
        AutoParam::AmpAttack => &mut p.amp_attack,
        AutoParam::AmpDecay => &mut p.amp_decay,
        AutoParam::FenvAttack => &mut p.fenv_attack,
        AutoParam::FenvDecay => &mut p.fenv_decay,
        AutoParam::FenvDepth => &mut p.fenv_depth,
        AutoParam::VelSens => &mut p.vel_sens,
        AutoParam::Offset => &mut p.offset,
        AutoParam::Cutoff => &mut p.cutoff,
        AutoParam::Reso => &mut p.reso,
        AutoParam::Mute => unreachable!("the mute is not a number field"),
    }
}

/// Playback length factor of a pad's warp; `seg_frames` is the Start..End window.
fn warp_factor(p: &PadParams, seg_frames: f64, sample_rate: f64, bpm: f64) -> f64 {
    match p.warp {
        Warp::Off => 1.0,
        Warp::Seq => p.beats * 60.0 * sample_rate / bpm / seg_frames.max(1.0),
        Warp::Percent(pc) => pc / 100.0,
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Event {
    Hit {
        frame: usize,
        pad: usize,
        velocity: u8,
    },
    Release {
        frame: usize,
        pad: usize,
    },
}

impl Event {
    pub fn frame(&self) -> usize {
        match *self {
            Event::Hit { frame, .. } | Event::Release { frame, .. } => frame,
        }
    }
}

/// Renders `frames` frames with each event applied exactly at its frame (same-frame events in order).
pub fn render_offline(mixer: &mut Mixer, events: &[Event], frames: usize) -> (Vec<f32>, Vec<f32>) {
    let mut l = vec![0.0; frames];
    let mut r = vec![0.0; frames];
    let mut events = events.to_vec();
    events.sort_by_key(Event::frame);
    let mut at = 0;
    let mut next = 0;
    while at < frames {
        while next < events.len() && events[next].frame() <= at {
            match events[next] {
                Event::Hit { pad, velocity, .. } => {
                    mixer.trigger(pad, velocity);
                }
                Event::Release { pad, .. } => mixer.release(pad),
            }
            next += 1;
        }
        let until = events.get(next).map_or(frames, |e| e.frame().min(frames));
        mixer.render(&mut l[at..until], &mut r[at..until]);
        at = until;
    }
    (l, r)
}
