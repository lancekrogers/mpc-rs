//! Pad FX: 16 pressure-controlled effects on the summed mix, up to four at once. Engaging a
//! fifth bypasses the oldest engaged one, which comes back when a later one is released.

use super::blocks::Ramp;
use super::pad_specs::{pad_fx_defaults, pad_fx_specs};
use super::pad_time::{BeatRepeat, Granulator, PadDelay, PadReverb, RevStepper};
use super::pad_units::{
    Color, Comb, HalfSpeed, LoFi, ModDelay, Phaser, RingMod, SweepFilter, SweepKind,
};
use super::params::{EffectSpec, resolve, unit01};
use super::{Ctx, Unit};
use crate::mixer::BLOCK;

pub const PAD_FX_SLOTS: usize = 16;
pub const MAX_ACTIVE: usize = 4;

/// How pressure applies: crossfade to the effect, drive the effect itself, or feed a send that
/// keeps ringing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Blend {
    Mix,
    Own,
    Send,
}

const BLEND: [Blend; 16] = {
    use Blend::*;
    [
        Mix, Mix, Mix, Mix, Mix, Own, Own, Own, Own, Mix, Mix, Mix, Mix, Mix, Send, Send,
    ]
};

fn make_unit(index: usize, sr: f64) -> Box<dyn Unit> {
    match index {
        0 => Box::new(HalfSpeed::new(sr)),
        1 => Box::new(ModDelay::new(12.0, 9.0, 0.8, sr)),
        2 => Box::new(ModDelay::new(0.3, 6.0, 0.9, sr)),
        3 => Box::new(Phaser::new(sr)),
        4 => Box::new(Comb::new(sr)),
        5 => Box::new(SweepFilter::new(SweepKind::Lp, sr)),
        6 => Box::new(SweepFilter::new(SweepKind::Hp, sr)),
        7 => Box::new(SweepFilter::new(SweepKind::Bp, sr)),
        8 => Box::new(RingMod::new(sr)),
        9 => Box::new(LoFi::new()),
        10 => Box::new(Color::new(sr)),
        11 => Box::new(Granulator::new(sr)),
        12 => Box::new(BeatRepeat::new(sr)),
        13 => Box::new(RevStepper::new(sr)),
        14 => Box::new(PadDelay::new(sr)),
        _ => Box::new(PadReverb::new(sr)),
    }
}

/// Full pressure travel takes this long, so presses and releases never click.
const RAMP_SEC: f64 = 0.015;
const TAIL_FLOOR: f64 = 1e-6;

#[derive(Debug, Clone, Copy, Default)]
struct PadState {
    held: bool,
    latched: bool,
    pressure: f64,
    stamp: u64,
    running: bool,
    /// Frames of silent send output since the pressure reached zero.
    quiet: f64,
    ramp: Ramp,
    target: f64,
    peak: f64,
}

/// Oldest first; an insertion sort, which never allocates.
fn sort_by_stamp(list: &mut [usize], pads: &[PadState; PAD_FX_SLOTS]) {
    for i in 1..list.len() {
        let mut j = i;
        while j > 0 && pads[list[j - 1]].stamp > pads[list[j]].stamp {
            list.swap(j - 1, j);
            j -= 1;
        }
    }
}

/// Which effects are engaged.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PadFxState {
    /// Pads (0..15) engaged by a press or latch, oldest first.
    pub engaged: Vec<usize>,
    /// Engaged pads actually heard (the newest four).
    pub active: Vec<usize>,
    pub latched: Vec<usize>,
    pub latch: bool,
}

pub struct PadFx {
    sr: f64,
    pub(super) params: [[f64; 3]; PAD_FX_SLOTS],
    pub(super) latch: bool,
    specs: Vec<EffectSpec>,
    units: Vec<Box<dyn Unit>>,
    /// Units built on first use in term-mpc; parameters reach a unit only once it is live.
    live: [bool; PAD_FX_SLOTS],
    pads: [PadState; PAD_FX_SLOTS],
    stamp: u64,
    values: [f64; 3],
    sl: Box<[f32; BLOCK]>,
    sr_buf: Box<[f32; BLOCK]>,
    order: [usize; PAD_FX_SLOTS],
    order_len: usize,
    active: [bool; PAD_FX_SLOTS],
}

impl PadFx {
    /// Allocates every effect's state (about 20 MB at 44.1 kHz); not for the audio callback.
    pub fn new(sr: f64) -> Self {
        Self {
            sr,
            params: pad_fx_defaults(),
            latch: false,
            specs: pad_fx_specs(),
            units: (0..PAD_FX_SLOTS).map(|i| make_unit(i, sr)).collect(),
            live: [false; PAD_FX_SLOTS],
            pads: [PadState::default(); PAD_FX_SLOTS],
            stamp: 0,
            values: [0.0; 3],
            sl: Box::new([0.0; BLOCK]),
            sr_buf: Box::new([0.0; BLOCK]),
            order: [0; PAD_FX_SLOTS],
            order_len: 0,
            active: [false; PAD_FX_SLOTS],
        }
    }

    fn apply(&mut self, i: usize) {
        resolve(&self.specs[i], &self.params[i], &mut self.values);
        self.units[i].set(&self.values);
    }

    pub fn down(&mut self, pad: usize, pressure: f64) -> bool {
        let latch = self.latch;
        let Some(p) = self.pads.get_mut(pad) else {
            return false;
        };
        p.pressure = unit01(pressure).unwrap_or(1.0);
        if !p.held && !p.latched {
            self.stamp += 1;
            p.stamp = self.stamp;
        }
        p.held = true;
        if latch {
            p.latched = true;
        }
        self.changed();
        true
    }

    pub fn pressure(&mut self, pad: usize, pressure: f64) -> bool {
        let Some(p) = self.pads.get_mut(pad) else {
            return false;
        };
        let Some(v) = unit01(pressure) else {
            return false;
        };
        if !p.held && !p.latched {
            return false;
        }
        p.pressure = v;
        // A pad whose effect faded out at zero pressure comes back when pressed harder.
        if self.active[pad] {
            p.running = true;
        }
        true
    }

    pub fn up(&mut self, pad: usize) -> bool {
        match self.pads.get_mut(pad) {
            Some(p) if p.held => p.held = false,
            _ => return false,
        }
        self.changed();
        true
    }

    /// Latch on latches every held effect at its current pressure; off releases every latched one.
    pub fn set_latch(&mut self, on: bool) {
        self.latch = on;
        for p in &mut self.pads {
            p.latched = on && (p.latched || p.held);
        }
        self.changed();
    }

    /// One pad's effect stays on at `pressure`, held or not; engaging it if it was off.
    pub fn latch_pad(&mut self, pad: usize, pressure: f64) -> bool {
        let Some(p) = self.pads.get_mut(pad) else {
            return false;
        };
        if !p.held && !p.latched {
            self.stamp += 1;
            p.stamp = self.stamp;
        }
        p.pressure = unit01(pressure).unwrap_or(1.0);
        p.latched = true;
        self.changed();
        true
    }

    pub fn unlatch(&mut self, pad: usize) -> bool {
        let Some(p) = self.pads.get_mut(pad) else {
            return false;
        };
        p.latched = false;
        self.changed();
        true
    }

    pub fn set_param(&mut self, pad: usize, index: usize, value: f64) -> bool {
        let Some(v) = unit01(value) else {
            return false;
        };
        if pad >= PAD_FX_SLOTS || index >= 3 {
            return false;
        }
        self.params[pad][index] = v;
        if self.live[pad] {
            self.apply(pad);
        }
        true
    }

    /// Restores parameters and latch mode; releases every pad.
    pub fn load(&mut self, params: &[[f64; 3]; PAD_FX_SLOTS], latch: bool) {
        for (i, row) in params.iter().enumerate() {
            for (k, &v) in row.iter().enumerate() {
                let def = self.specs[i].params[k].as_ref().map_or(0.0, |p| p.default);
                self.params[i][k] = unit01(v).unwrap_or(def);
            }
            if self.live[i] {
                self.apply(i);
            }
        }
        self.latch = latch;
        for p in &mut self.pads {
            p.held = false;
            p.latched = false;
        }
        self.changed();
    }

    pub fn params(&self) -> &[[f64; 3]; PAD_FX_SLOTS] {
        &self.params
    }

    pub fn latch(&self) -> bool {
        self.latch
    }

    pub fn state(&self) -> PadFxState {
        let engaged = self.engaged();
        let active = engaged[engaged.len().saturating_sub(MAX_ACTIVE)..].to_vec();
        PadFxState {
            active,
            latched: (0..PAD_FX_SLOTS)
                .filter(|&i| self.pads[i].latched)
                .collect(),
            latch: self.latch,
            engaged,
        }
    }

    fn engaged(&self) -> Vec<usize> {
        let mut list: Vec<usize> = (0..PAD_FX_SLOTS)
            .filter(|&i| self.pads[i].held || self.pads[i].latched)
            .collect();
        list.sort_by_key(|&i| self.pads[i].stamp);
        list
    }

    /// Recomputes which effects are heard, without allocating.
    fn changed(&mut self) {
        let mut list = [0usize; PAD_FX_SLOTS];
        let mut n = 0;
        for (i, p) in self.pads.iter().enumerate().take(PAD_FX_SLOTS) {
            if p.held || p.latched {
                list[n] = i;
                n += 1;
            }
        }
        sort_by_stamp(&mut list[..n], &self.pads);
        self.active = [false; PAD_FX_SLOTS];
        for &i in &list[n.saturating_sub(MAX_ACTIVE)..n] {
            self.active[i] = true;
            self.pads[i].running = true;
        }
    }

    pub fn reset(&mut self) {
        for p in &mut self.pads {
            p.held = false;
            p.latched = false;
            p.running = false;
            p.ramp.value = 0.0;
        }
        self.active = [false; PAD_FX_SLOTS];
        for i in 0..PAD_FX_SLOTS {
            if self.live[i] {
                self.units[i].reset();
            }
        }
    }

    pub(super) fn begin(&mut self, n: usize, ctx: &Ctx) {
        let mut len = 0;
        for i in 0..PAD_FX_SLOTS {
            if self.pads[i].running {
                self.order[len] = i;
                len += 1;
            }
        }
        sort_by_stamp(&mut self.order[..len], &self.pads);
        self.order_len = len;
        let step = 1.0 / (RAMP_SEC * self.sr);
        for o in 0..len {
            let i = self.order[o];
            let p = &mut self.pads[i];
            p.target = if self.active[i] { p.pressure } else { 0.0 };
            p.ramp.begin(p.target, n, step);
            p.peak = 0.0;
            if !self.live[i] {
                self.live[i] = true;
                self.apply(i);
            }
            if BLEND[i] == Blend::Own {
                self.units[i].set_amount(self.pads[i].ramp.value);
            }
            self.units[i].begin(n, ctx);
        }
    }

    pub(super) fn run(&mut self, l: &mut [f32], r: &mut [f32], from: usize, to: usize, ctx: &Ctx) {
        for o in 0..self.order_len {
            let i = self.order[o];
            let ramp = self.pads[i].ramp;
            let (sl, sr) = (&mut self.sl[..], &mut self.sr_buf[..]);
            let unit = &mut self.units[i];
            if BLEND[i] == Blend::Send {
                for k in from..to {
                    let a = ramp.at(k);
                    sl[k] = (l[k] as f64 * a) as f32;
                    sr[k] = (r[k] as f64 * a) as f32;
                }
                unit.run(sl, sr, from, to, ctx);
                let mut peak = self.pads[i].peak;
                for k in from..to {
                    l[k] = (l[k] as f64 + sl[k] as f64) as f32;
                    r[k] = (r[k] as f64 + sr[k] as f64) as f32;
                    let m = (sl[k] as f64).abs().max((sr[k] as f64).abs());
                    if m > peak {
                        peak = m;
                    }
                }
                self.pads[i].peak = peak;
                continue;
            }
            sl[from..to].copy_from_slice(&l[from..to]);
            sr[from..to].copy_from_slice(&r[from..to]);
            unit.run(sl, sr, from, to, ctx);
            let own = BLEND[i] == Blend::Own;
            for k in from..to {
                let mut a = ramp.at(k);
                if own {
                    a = if a * 4.0 > 1.0 { 1.0 } else { a * 4.0 };
                }
                let (dl, dr) = (l[k] as f64, r[k] as f64);
                l[k] = (dl + a * (sl[k] as f64 - dl)) as f32;
                r[k] = (dr + a * (sr[k] as f64 - dr)) as f32;
            }
        }
    }

    pub(super) fn end(&mut self, n: usize, ctx: &Ctx) {
        for o in 0..self.order_len {
            let i = self.order[o];
            let p = &mut self.pads[i];
            if BLEND[i] == Blend::Send {
                // A delay can be silent for a whole delay time before its echo returns.
                p.quiet = if p.peak < TAIL_FLOOR && p.ramp.value == 0.0 {
                    p.quiet + n as f64
                } else {
                    0.0
                };
            }
            if p.ramp.value == 0.0 && p.target == 0.0 {
                let tail = self.units[i].tail_frames(ctx);
                if BLEND[i] != Blend::Send || p.quiet > tail {
                    p.running = false;
                    p.quiet = 0.0;
                    self.units[i].reset();
                }
            }
        }
        self.order_len = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_latched_pad_stays_on_alone_and_five_bypass_the_first_until_the_fifth_goes() {
        let mut fx = PadFx::new(8000.0);
        fx.down(2, 0.4);
        fx.latch_pad(2, 0.4);
        fx.up(2);
        fx.down(5, 1.0);
        fx.up(5);
        let s = fx.state();
        assert_eq!(s.engaged, vec![2], "only the latched one stays");
        assert_eq!(s.latched, vec![2]);
        assert!(!s.latch, "no global latch");
        for pad in [7, 9, 11] {
            fx.latch_pad(pad, 1.0);
        }
        assert_eq!(fx.state().active, vec![2, 7, 9, 11]);
        fx.down(13, 1.0);
        assert_eq!(
            fx.state().active,
            vec![7, 9, 11, 13],
            "the first is bypassed"
        );
        fx.up(13);
        assert_eq!(fx.state().active, vec![2, 7, 9, 11], "and comes back");
        fx.unlatch(9);
        assert_eq!(fx.state().latched, vec![2, 7, 11]);
        assert!(!fx.latch_pad(16, 1.0));
    }
}
