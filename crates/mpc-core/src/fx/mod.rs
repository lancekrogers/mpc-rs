//! Effects after the voice mixer, ported from term-mpc: the Knob FX bus (pads in its mask), then
//! on the whole mix Pad FX, Flex Beat and the master compressor.
//!
//! term-mpc runs each effect once per 256-frame block. The mixer may emit part of a block, so
//! each effect is split into a block start (everything computed before the sample loop), a run
//! over any frame range of the block, and a block end.

pub mod blocks;
pub mod compressor;
pub mod flex_beat;
pub mod knob;
pub mod pad_fx;
pub mod pad_specs;
mod pad_time;
mod pad_units;
pub mod params;
mod reverb;
pub mod settings;

use compressor::{Compressor, CompressorPatch};
use flex_beat::{FlexBeat, FlexMode};
use knob::KnobFx;
use pad_fx::PadFx;
use settings::{FlexBeatSettings, FxSettings, KnobFxSettings, PadFxSettings};

use crate::kit::PAD_COUNT;
use crate::mixer::BLOCK;

/// Block context every effect sees.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ctx {
    pub sr: f64,
    pub bpm: f64,
    /// Frames rendered through the effects before this block.
    pub frame: f64,
    pub playing: bool,
    /// Transport position in ticks (960 per beat) for this block.
    pub tick: f64,
}

/// One effect's DSP. `set` receives display values; the run works in place on whole-block
/// buffers, indexed from the block start.
pub(crate) trait Unit: Send {
    fn set(&mut self, values: &[f64]);
    fn begin(&mut self, _n: usize, _ctx: &Ctx) {}
    fn run(&mut self, l: &mut [f32], r: &mut [f32], from: usize, to: usize, ctx: &Ctx);
    fn end(&mut self, _n: usize) {}
    fn reset(&mut self);
    /// Frames a send effect can stay silent and still have sound to come.
    fn tail_frames(&self, _ctx: &Ctx) -> f64 {
        0.0
    }
    /// Pad pressure, for effects that follow it directly.
    fn set_amount(&mut self, _amount: f64) {}
}

/// Effect commands that are safe on the audio thread (loading a Knob FX is not; see
/// [`Fx::load_knob_fx`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FxCommand {
    PadFxDown {
        pad: usize,
        pressure: f64,
    },
    PadFxPressure {
        pad: usize,
        pressure: f64,
    },
    PadFxUp {
        pad: usize,
    },
    PadFxParam {
        pad: usize,
        index: usize,
        value: f64,
    },
    PadFxLatch(bool),
    /// Keeps one pad's effect on at this amount until unlatched.
    PadFxLatchPad {
        pad: usize,
        pressure: f64,
    },
    PadFxUnlatch {
        pad: usize,
    },
    KnobFxParam {
        index: usize,
        value: f64,
    },
    KnobFxOn(bool),
    KnobFxBypass(bool),
    /// Sets a pad in the Knob FX mask, or toggles it with None.
    KnobFxPad {
        pad: usize,
        on: Option<bool>,
    },
    KnobFxAll(bool),
    FlexPad(usize),
    FlexMode(FlexMode),
    FlexQuantize(bool),
    FlexMix(f64),
    Compressor(CompressorPatch),
}

/// Voice slots tracked for Knob FX routing; the mixer's pool is smaller.
pub(crate) const ROUTE_SLOTS: usize = 64;

pub struct Fx {
    sr: f64,
    knob: KnobFx,
    pad: PadFx,
    flex: FlexBeat,
    comp: Compressor,
    knob_pads: [bool; PAD_COUNT],
    /// Per voice slot: does it play into the Knob FX bus. Set when a block starts and when its
    /// pad is hit or released, as term-mpc does.
    pub(crate) route: [bool; ROUTE_SLOTS],
    pub(crate) knob_l: Box<[f32; BLOCK]>,
    pub(crate) knob_r: Box<[f32; BLOCK]>,
    ctx: Ctx,
    frame: f64,
    playing: bool,
    tick: f64,
}

impl Fx {
    /// Builds every effect for an output rate (roughly 50 MB at 44.1 kHz with Delay loaded);
    /// not for the audio callback.
    pub fn new(output_rate: u32) -> Self {
        let sr = output_rate.max(1) as f64;
        Self {
            sr,
            knob: KnobFx::new(sr),
            pad: PadFx::new(sr),
            flex: FlexBeat::new(sr),
            comp: Compressor::new(sr),
            knob_pads: [false; PAD_COUNT],
            route: [false; ROUTE_SLOTS],
            knob_l: Box::new([0.0; BLOCK]),
            knob_r: Box::new([0.0; BLOCK]),
            ctx: Ctx {
                sr,
                bpm: 120.0,
                frame: 0.0,
                playing: false,
                tick: 0.0,
            },
            frame: 0.0,
            playing: false,
            tick: 0.0,
        }
    }

    pub fn output_rate(&self) -> f64 {
        self.sr
    }

    pub fn knob_fx(&self) -> &KnobFx {
        &self.knob
    }

    pub fn pad_fx(&self) -> &PadFx {
        &self.pad
    }

    pub fn flex_beat(&self) -> &FlexBeat {
        &self.flex
    }

    pub fn compressor(&self) -> &Compressor {
        &self.comp
    }

    pub fn knob_pads(&self) -> &[bool; PAD_COUNT] {
        &self.knob_pads
    }

    /// Does a voice of `pad` play into the Knob FX bus.
    pub fn routes(&self, pad: usize) -> bool {
        self.knob.active() && self.knob_pads.get(pad).copied().unwrap_or(false)
    }

    /// Transport state for tempo-synced effects, read when the next block starts.
    pub fn set_transport(&mut self, playing: bool, tick: f64) {
        self.playing = playing;
        self.tick = tick;
    }

    /// Restores every effect setting from a project; releases held and latched effects. Loads
    /// the Knob FX, so not for the audio callback.
    pub fn apply_settings(&mut self, s: &FxSettings) {
        let k = &s.knob_fx;
        if !self.knob.load(&k.kind, Some(&k.params)) {
            let keep = (k.kind == "Delay").then_some(&k.params[..]);
            self.knob.load("Delay", keep);
        }
        self.knob.set_state(k.on, k.bypass);
        self.knob.reset();
        self.knob_pads = k.pads;
        self.pad.load(&s.pad_fx.params, s.pad_fx.latch);
        self.flex.reset();
        self.flex.mode = s.flex_beat.mode;
        self.flex.quantize = s.flex_beat.quantize;
        self.flex.set_mix(if s.flex_beat.mix.is_finite() {
            s.flex_beat.mix
        } else {
            1.0
        });
        self.comp.set(s.compressor.into());
        self.comp.reset();
    }

    /// The current settings, for saving.
    pub fn settings(&self) -> FxSettings {
        FxSettings {
            knob_fx: KnobFxSettings {
                on: self.knob.on(),
                bypass: self.knob.bypass(),
                kind: self.knob.kind().to_string(),
                params: *self.knob.params(),
                pads: self.knob_pads,
            },
            pad_fx: PadFxSettings {
                params: *self.pad.params(),
                latch: self.pad.latch(),
            },
            flex_beat: FlexBeatSettings {
                mode: self.flex.mode,
                quantize: self.flex.quantize,
                mix: self.flex.mix(),
            },
            compressor: self.comp.settings(),
        }
    }

    /// Loads a Knob FX by name with its defaults. Allocates; not for the audio callback.
    pub fn load_knob_fx(&mut self, name: &str) -> bool {
        self.knob.load(name, None)
    }

    /// Puts in a Knob FX built elsewhere (see [`KnobFx::loaded`]) and returns the one it
    /// replaces, to be dropped outside the callback. Never allocates.
    pub fn swap_knob_fx(&mut self, mut knob: Box<KnobFx>) -> Box<KnobFx> {
        std::mem::swap(&mut self.knob, &mut *knob);
        knob
    }

    pub fn apply(&mut self, cmd: FxCommand) {
        match cmd {
            FxCommand::PadFxDown { pad, pressure } => {
                self.pad.down(pad, pressure);
            }
            FxCommand::PadFxPressure { pad, pressure } => {
                self.pad.pressure(pad, pressure);
            }
            FxCommand::PadFxUp { pad } => {
                self.pad.up(pad);
            }
            FxCommand::PadFxParam { pad, index, value } => {
                self.pad.set_param(pad, index, value);
            }
            FxCommand::PadFxLatch(on) => self.pad.set_latch(on),
            FxCommand::PadFxLatchPad { pad, pressure } => {
                self.pad.latch_pad(pad, pressure);
            }
            FxCommand::PadFxUnlatch { pad } => {
                self.pad.unlatch(pad);
            }
            FxCommand::KnobFxParam { index, value } => {
                self.knob.set_param(index, value);
            }
            FxCommand::KnobFxOn(on) => self.knob.set_state(on, self.knob.bypass()),
            FxCommand::KnobFxBypass(bypass) => self.knob.set_state(self.knob.on(), bypass),
            FxCommand::KnobFxPad { pad, on } => {
                if let Some(p) = self.knob_pads.get_mut(pad) {
                    *p = on.unwrap_or(!*p);
                }
            }
            FxCommand::KnobFxAll(on) => self.knob_pads = [on; PAD_COUNT],
            FxCommand::FlexPad(pad) => {
                self.flex.trigger(pad);
            }
            FxCommand::FlexMode(mode) => self.flex.mode = mode,
            FxCommand::FlexQuantize(on) => self.flex.quantize = on,
            FxCommand::FlexMix(v) => {
                if v.is_finite() {
                    self.flex.set_mix(v);
                }
            }
            FxCommand::Compressor(patch) => self.comp.set(patch),
        }
    }

    /// Clears the Knob FX bus for the voices of a new block.
    pub(crate) fn clear_bus(&mut self) {
        self.knob_l.fill(0.0);
        self.knob_r.fill(0.0);
    }

    /// Starts every effect's block; called once the block's tempo and transport are known.
    pub(crate) fn begin_block(&mut self, bpm: f64) {
        self.ctx = Ctx {
            sr: self.sr,
            bpm,
            frame: self.frame,
            playing: self.playing,
            tick: self.tick,
        };
        let ctx = self.ctx;
        self.knob.begin(BLOCK, &ctx);
        self.pad.begin(BLOCK, &ctx);
        self.flex.begin(&ctx);
        self.comp.begin();
    }

    /// Runs frames `from..to` of the block: the Knob FX on its bus, the bus into the mix, then
    /// Pad FX, Flex Beat and the compressor on the mix. `l`/`r` hold the whole block.
    pub(crate) fn process(&mut self, l: &mut [f32], r: &mut [f32], from: usize, to: usize) {
        let ctx = self.ctx;
        self.knob
            .run(&mut self.knob_l[..], &mut self.knob_r[..], from, to, &ctx);
        for i in from..to {
            l[i] = (l[i] as f64 + self.knob_l[i] as f64) as f32;
            r[i] = (r[i] as f64 + self.knob_r[i] as f64) as f32;
        }
        self.pad.run(l, r, from, to, &ctx);
        self.flex.run(l, r, from, to, &ctx);
        self.comp.run(l, r, from, to);
        if to == BLOCK {
            self.knob.end(BLOCK);
            self.pad.end(BLOCK, &ctx);
            self.flex.end();
            self.frame += BLOCK as f64;
        }
    }
}
