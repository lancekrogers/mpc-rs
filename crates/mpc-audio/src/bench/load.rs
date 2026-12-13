//! A heavy session for the benches: 16 long stereo samples with filters, envelopes and
//! stretch; a dense looping sequence with automation and the metronome; Knob FX on every
//! pad, four Pad FX latched, Flex Beat looping, the compressor in, MIDI clock and time
//! code out, and the output feeding the resample ring as it does while listening for
//! Recall. Live hits and Pad FX pressure arrive from the UI side as they would from fingers.

use std::sync::Arc;

use mpc_core::fx::FxCommand;
use mpc_core::fx::flex_beat::FlexMode;
use mpc_core::fx::knob::{knob_fx_defaults, knob_fx_names};
use mpc_core::project::{AutoEvent, AutoParam, Metronome, NoteEvent, Project};
use mpc_core::record::RecConfig;
use mpc_core::{FilterType, Kit, PadParams, Player, Sample, Warp, WarpMode};

use crate::capture::{Capture, Source};
use crate::engine::{Command, Controller, Engine, engine_pair};
use crate::fake::FakeInputs;
use crate::sync::{ClockFeed, clock_pair};

/// The Knob FX the benches load unless told otherwise.
pub const DEFAULT_KNOB_FX: &str = "Reverb Large";
/// Pad FX held at once: the engine's maximum, picked from the heaviest units.
pub const LATCHED_PAD_FX: [usize; 4] = [11, 12, 14, 15];
const SAMPLE_RATE: u32 = 44_100;
const HIT_EVERY_MS: f64 = 30.0;
const PRESSURE_EVERY_MS: f64 = 10.0;

/// The UI side of a loaded engine: sends the live input and collects what the engine hands
/// back. Never on the audio thread.
pub struct Driver {
    ctl: Controller,
    capture: Capture,
    clock: ClockFeed,
    rate: f64,
    next_hit: f64,
    next_pressure: f64,
    hits: u64,
}

fn tone(len: usize, seed: u32) -> (Vec<f32>, Vec<f32>) {
    let mut state = seed.wrapping_mul(2_654_435_761).max(1);
    let f = 55.0 * (1.0 + seed as f32 * 0.37);
    let mut l = Vec::with_capacity(len);
    let mut r = Vec::with_capacity(len);
    for i in 0..len {
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        let noise = (state as f32 / u32::MAX as f32) * 2.0 - 1.0;
        let t = i as f32 / SAMPLE_RATE as f32;
        let env = (-t * 0.6).exp();
        let s = (t * f * std::f32::consts::TAU).sin();
        l.push(env * (0.5 * s + 0.2 * noise));
        r.push(env * (0.5 * (t * f * 1.01 * std::f32::consts::TAU).sin() - 0.2 * noise));
    }
    (l, r)
}

/// Sixteen pads, each with its own 2.5 to 4 s stereo sample at 44.1 kHz.
pub fn kit() -> Kit {
    let mut kit = Kit::default();
    for p in 0..16usize {
        let (l, r) = tone(SAMPLE_RATE as usize * (5 + p % 4) / 2, p as u32 + 1);
        kit.samples.push(Arc::new(Sample {
            rate: SAMPLE_RATE,
            l,
            r,
        }));
        kit.sample_names.push(format!("bench{p:02}"));
        kit.pads[p] = PadParams {
            sample: Some(p),
            semi: (p % 5) as f64 - 2.0,
            filter_type: FilterType::ALL[1 + p % 7],
            cutoff: 55.0 + (p % 4) as f64 * 8.0,
            reso: 60.0,
            fenv_depth: 40.0,
            fenv_decay: 60.0,
            amp_attack: (p % 3) as f64 * 5.0,
            looping: p % 4 == 0,
            warp: match p % 4 {
                1 => Warp::Percent(130.0),
                3 => Warp::Seq,
                _ => Warp::Off,
            },
            warp_mode: if p % 8 == 7 {
                WarpMode::Pitch
            } else {
                WarpMode::Stretch
            },
            ..PadParams::default()
        };
    }
    kit
}

/// One bar at 120 BPM: a 32nd on a new pad every step and a three-pad chord every eighth,
/// cutoff and pan automation, the metronome on.
pub fn project() -> Project {
    let mut p = Project::new("bench");
    p.metronome = Metronome::On;
    let s = &mut p.sequences[0];
    s.bars = 1;
    for k in 0..32u32 {
        s.insert(NoteEvent::new(
            k * 120,
            (k % 16) as u8,
            70 + (k % 5) as u8 * 10,
            960,
        ));
        if k % 4 == 0 {
            for j in 1..=3u32 {
                s.insert(NoteEvent::new(k * 120, ((k + j * 5) % 16) as u8, 100, 1920));
            }
        }
    }
    for k in 0..16u32 {
        let (param, value) = if k % 2 == 0 {
            (AutoParam::Cutoff, 40.0 + k as f64 * 3.0)
        } else {
            (AutoParam::Pan, -50.0 + k as f64 * 6.0)
        };
        s.automation.push(AutoEvent {
            tick: k * 240,
            pad: (k % 4) as u8,
            param,
            value,
            extra: None,
        });
    }
    p
}

/// Builds the loaded engine at `rate` and its driver. Allocates freely; call before timing.
pub fn build(rate: u32, knob_fx: &str) -> Result<(Driver, Engine), String> {
    let params = knob_fx_defaults(knob_fx).ok_or_else(|| {
        format!(
            "no Knob FX named \"{knob_fx}\"; one of: {}",
            knob_fx_names().join(", ")
        )
    })?;
    let project = project();
    let mut player = Player::new(kit(), &project, rate);
    player.install_fx(&project);
    let fx = player
        .mixer_mut()
        .fx_mut()
        .ok_or("effects did not install")?;
    let mut s = fx.settings();
    s.knob_fx.on = true;
    s.knob_fx.kind = knob_fx.to_string();
    s.knob_fx.params = params;
    s.knob_fx.pads = [true; mpc_core::PAD_COUNT];
    s.compressor.bypass = false;
    s.compressor.color = true;
    s.compressor.amount = 0.6;
    fx.apply_settings(&s);

    let (mut ctl, mut engine) = engine_pair(player);
    let (clock, feed) = clock_pair(rate);
    clock.shared().set_enabled(true);
    clock.shared().set_mtc(true);
    engine.set_clock_out(clock);

    let (host, _) = FakeInputs::new(&[], None, rate, 2);
    let mut capture = Capture::new(Box::new(host), RecConfig::default());
    capture
        .set_source(Source::Resample)
        .map_err(|e| e.to_string())?;
    engine.set_tap(capture.output_tap(rate));
    capture.set_listening(true).map_err(|e| e.to_string())?;

    for pad in LATCHED_PAD_FX {
        ctl.send(Command::Fx(FxCommand::PadFxLatchPad { pad, pressure: 0.8 }));
    }
    ctl.send(Command::Fx(FxCommand::FlexMode(FlexMode::Loop)));
    ctl.send(Command::Fx(FxCommand::FlexPad(4)));
    ctl.send(Command::Play { cont: false });
    Ok((
        Driver {
            ctl,
            capture,
            clock: feed,
            rate: rate as f64,
            next_hit: 0.0,
            next_pressure: 0.0,
            hits: 0,
        },
        engine,
    ))
}

impl Driver {
    /// Sends what is due by `frames` of rendered audio, and takes back what the engine
    /// handed out: recorded edits, replaced data, clock bytes and the resample ring.
    pub fn tick(&mut self, frames: u64) {
        let ms = frames as f64 * 1000.0 / self.rate;
        while self.next_hit <= ms {
            let pad = (self.hits * 7 % 16) as usize;
            self.ctl.hit(pad, 60 + (self.hits % 60) as u8);
            if self.hits.is_multiple_of(3) {
                self.ctl.release((pad + 5) % 16);
            }
            self.hits += 1;
            self.next_hit += HIT_EVERY_MS;
        }
        while self.next_pressure <= ms {
            let pad = LATCHED_PAD_FX[(self.next_pressure as usize / 10) % 4];
            let pressure = 0.5 + 0.4 * (self.next_pressure / 700.0).sin();
            self.ctl
                .send(Command::Fx(FxCommand::PadFxPressure { pad, pressure }));
            self.next_pressure += PRESSURE_EVERY_MS;
        }
        self.ctl.drain(|_| {});
        while self.clock.rx.pop().is_ok() {}
        self.capture.pump();
    }

    pub fn controller(&self) -> &Controller {
        &self.ctl
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_unknown_knob_fx_names_the_choices() {
        let err = build(48_000, "Nope").err().unwrap();
        assert!(err.contains("Reverb Large"), "{err}");
        assert!(knob_fx_defaults(DEFAULT_KNOB_FX).is_some());
    }
}
