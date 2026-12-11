//! Knob FX: one loaded effect on the Knob FX bus (the pads in the mask).

mod dynamics;
mod emulators;
mod modulation;
mod space;
pub mod specs;
mod tone;

use dynamics::{BusCompressor, Limiter, NoiseGate, Pumper, Transient};
use emulators::{Tape, Vintage, Vinyl};
use modulation::{AutoPan, AutoWah, Ensemble, Flanger, MultiChorus, Phaser};
use space::{Echo, Room, SampleDelay, SpringReverb, TapeDelay};
use specs::{knob_fx_specs, mix_index};
use tone::{AmpSim, Filter, FilterKind, SoftClipper, TubeDrive};

use super::params::{EffectSpec, default_params, resolve, unit01};
use super::{Ctx, Unit};
use crate::mixer::BLOCK;

pub const KNOB_PARAMS: usize = 6;

fn make_unit(name: &str, sr: f64) -> Box<dyn Unit> {
    match name {
        "Delay" => Box::new(Echo::new(false, sr)),
        "Diff Delay" => Box::new(Echo::new(true, sr)),
        "Tape Delay" => Box::new(TapeDelay::new(sr)),
        "Sample Delay" => Box::new(SampleDelay::new(sr)),
        "Reverb Small" => Box::new(Room::new(0.35, sr)),
        "Reverb Medium" => Box::new(Room::new(0.7, sr)),
        "Reverb Large" => Box::new(Room::new(1.3, sr)),
        "Spring Reverb" => Box::new(SpringReverb::new(sr)),
        "HP Filter" => Box::new(Filter::new(FilterKind::Hp, sr)),
        "LP Filter" => Box::new(Filter::new(FilterKind::Lp, sr)),
        "BP Filter" => Box::new(Filter::new(FilterKind::Bp, sr)),
        "Bus Compressor" => Box::new(BusCompressor::new(sr)),
        "Limiter" => Box::new(Limiter::new(sr)),
        "Pumper" => Box::new(Pumper::new(sr)),
        "Transient" => Box::new(Transient::new(sr)),
        "Noise Gate" => Box::new(NoiseGate::new(sr)),
        "Amp Sim" => Box::new(AmpSim::new(sr)),
        "Tube Drive" => Box::new(TubeDrive::new(sr)),
        "Soft Clipper" => Box::new(SoftClipper::new(sr)),
        "Ensemble" => Box::new(Ensemble::new(sr)),
        "Multi-Chorus" => Box::new(MultiChorus::new(sr)),
        "Phaser" => Box::new(Phaser::new(sr)),
        "Flanger" => Box::new(Flanger::new(sr)),
        "Auto-Wah" => Box::new(AutoWah::new(sr)),
        "Auto-Pan" => Box::new(AutoPan::new(sr)),
        "Vintage Emulator" => Box::new(Vintage::new(sr)),
        "Vinyl Emulator" => Box::new(Vinyl::new(sr)),
        _ => Box::new(Tape::new(sr)),
    }
}

/// The 28 Knob FX names in FX SELECT order.
pub fn knob_fx_names() -> Vec<&'static str> {
    knob_fx_specs().iter().map(|s| s.name).collect()
}

/// Default normalised parameters (6) for an effect name, or None if unknown.
pub fn knob_fx_defaults(name: &str) -> Option<[f64; KNOB_PARAMS]> {
    let specs = knob_fx_specs();
    let spec = specs.iter().find(|s| s.name == name)?;
    let d = default_params(spec, KNOB_PARAMS);
    Some(std::array::from_fn(|i| d[i]))
}

pub struct KnobFx {
    sr: f64,
    on: bool,
    bypass: bool,
    kind: &'static str,
    params: [f64; KNOB_PARAMS],
    specs: Vec<EffectSpec>,
    spec_index: usize,
    unit: Box<dyn Unit>,
    /// term-mpc builds the unit on the first block after a load; until then parameters and
    /// resets do not reach it.
    live: bool,
    values: [f64; KNOB_PARAMS],
    /// None until the first load, as in term-mpc: the effect then runs fully wet.
    mix_param: Option<usize>,
    dry_l: Box<[f32; BLOCK]>,
    dry_r: Box<[f32; BLOCK]>,
    mix: f64,
    running: bool,
}

impl std::fmt::Debug for KnobFx {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "KnobFx({})", self.kind)
    }
}

impl KnobFx {
    /// Loads Delay. Allocates its delay lines; not for the audio callback.
    pub fn new(sr: f64) -> Self {
        let specs = knob_fx_specs();
        let params = std::array::from_fn(|i| default_params(&specs[0], KNOB_PARAMS)[i]);
        Self {
            sr,
            on: false,
            bypass: false,
            kind: specs[0].name,
            params,
            spec_index: 0,
            unit: make_unit(specs[0].name, sr),
            specs,
            live: false,
            values: [0.0; KNOB_PARAMS],
            mix_param: None,
            dry_l: Box::new([0.0; BLOCK]),
            dry_r: Box::new([0.0; BLOCK]),
            mix: 1.0,
            running: false,
        }
    }

    /// An effect loaded by name, as [`KnobFx::load`] leaves it, engaged and bypassed as given.
    /// Built outside the callback, to replace a running one. None for an unknown name.
    pub fn loaded(sr: f64, name: &str, on: bool, bypass: bool) -> Option<Self> {
        let mut k = KnobFx::new(sr);
        if !k.load(name, None) {
            return None;
        }
        k.on = on;
        k.bypass = bypass;
        Some(k)
    }

    pub fn active(&self) -> bool {
        self.on && !self.bypass
    }

    pub fn on(&self) -> bool {
        self.on
    }

    pub fn bypass(&self) -> bool {
        self.bypass
    }

    /// The loaded effect's name.
    pub fn kind(&self) -> &'static str {
        self.kind
    }

    pub fn params(&self) -> &[f64; KNOB_PARAMS] {
        &self.params
    }

    /// Engage (KNOB FX) and bypass (B3). Re-engaging starts from silence, not a stale tail.
    pub fn set_state(&mut self, on: bool, bypass: bool) {
        let was = self.active();
        self.on = on;
        self.bypass = bypass;
        if self.active() && !was && self.live {
            self.unit.reset();
        }
    }

    /// Loads an effect by name; missing or non-finite parameters take its defaults. Builds the
    /// effect's state, so not for the audio callback. False for an unknown name.
    pub fn load(&mut self, name: &str, params: Option<&[f64]>) -> bool {
        let Some(index) = self.specs.iter().position(|s| s.name == name) else {
            return false;
        };
        let spec = &self.specs[index];
        let defaults = default_params(spec, KNOB_PARAMS);
        for (i, d) in defaults.iter().enumerate() {
            self.params[i] = params
                .and_then(|p| p.get(i).copied())
                .and_then(unit01)
                .unwrap_or(*d);
        }
        self.kind = spec.name;
        self.spec_index = index;
        self.mix_param = mix_index(spec);
        self.unit = make_unit(spec.name, self.sr);
        self.live = false;
        true
    }

    pub fn set_param(&mut self, index: usize, value: f64) -> bool {
        let Some(v) = unit01(value) else {
            return false;
        };
        if index >= KNOB_PARAMS {
            return false;
        }
        self.params[index] = v;
        if self.live {
            self.apply();
        }
        true
    }

    fn apply(&mut self) {
        resolve(&self.specs[self.spec_index], &self.params, &mut self.values);
        self.unit.set(&self.values);
    }

    pub fn reset(&mut self) {
        if self.live {
            self.unit.reset();
        }
    }

    /// Makes this one follow `src`: same effect, parameters and state. Loading a different
    /// effect allocates.
    pub fn follow(&mut self, src: &KnobFx) {
        if self.kind != src.kind {
            self.load(src.kind, Some(&src.params));
        } else {
            for i in 0..KNOB_PARAMS {
                if self.params[i] != src.params[i] {
                    self.set_param(i, src.params[i]);
                }
            }
        }
        self.set_state(src.on, src.bypass);
    }

    pub(super) fn begin(&mut self, n: usize, ctx: &Ctx) {
        self.running = false;
        if !self.active() {
            return;
        }
        if !self.live {
            self.live = true;
            self.apply();
        }
        self.mix = self.mix_param.map_or(1.0, |m| self.values[m] / 100.0);
        if self.mix <= 0.0 {
            return;
        }
        self.running = true;
        self.unit.begin(n, ctx);
    }

    pub(super) fn run(&mut self, l: &mut [f32], r: &mut [f32], from: usize, to: usize, ctx: &Ctx) {
        if !self.running {
            return;
        }
        if self.mix >= 1.0 {
            self.unit.run(l, r, from, to, ctx);
            return;
        }
        self.dry_l[from..to].copy_from_slice(&l[from..to]);
        self.dry_r[from..to].copy_from_slice(&r[from..to]);
        self.unit.run(l, r, from, to, ctx);
        let mix = self.mix;
        for i in from..to {
            let (dl, dr) = (self.dry_l[i] as f64, self.dry_r[i] as f64);
            l[i] = (dl + mix * (l[i] as f64 - dl)) as f32;
            r[i] = (dr + mix * (r[i] as f64 - dr)) as f32;
        }
    }

    pub(super) fn end(&mut self, n: usize) {
        if self.running {
            self.unit.end(n);
        }
        self.running = false;
    }
}
