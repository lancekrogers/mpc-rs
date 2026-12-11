//! Sending MIDI clock from the audio clock: called once per rendered block with the
//! transport as it was for that block, it gives each Start, Stop, Continue, Song Position
//! and Clock byte the frame inside the block it belongs to. Clock runs while stopped too, so
//! a follower keeps the tempo. No allocation.

use super::{PPQ_PER_PULSE, TICKS_PER_QUARTER};

/// The transport for one block, as the sequencer reports it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BlockTransport {
    pub playing: bool,
    pub count_in: bool,
    /// Ticks at the start of the block.
    pub tick: f64,
    pub bpm: f64,
}

#[derive(Debug, Clone)]
pub struct ClockGen {
    rate: f64,
    /// Ticks since the last pulse.
    phase: f64,
    running: bool,
    primed: bool,
}

impl ClockGen {
    pub fn new(rate: u32) -> Self {
        Self {
            rate: rate.max(1) as f64,
            phase: 0.0,
            running: false,
            primed: false,
        }
    }

    pub fn running(&self) -> bool {
        self.running
    }

    /// `emit(frame_in_block, message)`: messages are 1 byte, or 3 for Song Position.
    pub fn block(&mut self, t: BlockTransport, frames: usize, mut emit: impl FnMut(u32, &[u8])) {
        let run = t.playing && !t.count_in;
        if run && !self.running {
            if t.tick <= 0.0 {
                emit(0, &[0xFA]);
            } else {
                let sixteenths = ((t.tick / (TICKS_PER_QUARTER / 4.0)).floor() as u32).min(0x3FFF);
                emit(
                    0,
                    &[0xF2, (sixteenths & 0x7F) as u8, (sixteenths >> 7) as u8],
                );
                emit(0, &[0xFB]);
            }
            self.phase = PPQ_PER_PULSE;
        } else if !run && self.running {
            emit(0, &[0xFC]);
        }
        self.running = run;
        if !self.primed {
            self.primed = true;
            self.phase = PPQ_PER_PULSE;
        }
        let per_frame = t.bpm.max(0.0) * TICKS_PER_QUARTER / (60.0 * self.rate);
        if per_frame <= 0.0 {
            return;
        }
        const EPS: f64 = 1e-7;
        let end = frames as f64 * per_frame;
        let mut at = PPQ_PER_PULSE - self.phase;
        loop {
            let pos = at / per_frame;
            if pos >= frames as f64 - EPS {
                break;
            }
            emit((pos - EPS).ceil().max(0.0) as u32, &[0xF8]);
            at += PPQ_PER_PULSE;
        }
        self.phase = end - (at - PPQ_PER_PULSE);
    }
}
