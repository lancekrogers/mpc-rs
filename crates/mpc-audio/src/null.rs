use mpc_core::Player;

use crate::engine::{Controller, Engine, engine_pair};

/// A backend with no device: the caller pulls blocks through the same callback body cpal uses.
pub struct NullBackend {
    engine: Engine,
    channels: usize,
}

impl NullBackend {
    pub fn new(player: Player, channels: usize) -> (Controller, NullBackend) {
        let (controller, engine) = engine_pair(player);
        (
            controller,
            NullBackend {
                engine,
                channels: channels.max(1),
            },
        )
    }

    pub fn channels(&self) -> usize {
        self.channels
    }

    pub fn engine(&self) -> &Engine {
        &self.engine
    }

    pub fn engine_mut(&mut self) -> &mut Engine {
        &mut self.engine
    }

    /// Fills an interleaved buffer, as a device callback would.
    pub fn pull_into(&mut self, out: &mut [f32]) {
        self.engine.process(out, self.channels);
    }

    pub fn pull(&mut self, frames: usize) -> Vec<f32> {
        let mut out = vec![0.0; frames * self.channels];
        self.pull_into(&mut out);
        out
    }
}
