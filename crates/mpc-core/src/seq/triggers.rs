use crate::project::AutoParam;

/// Triggers one block can carry; more are dropped, as in term-mpc.
pub const MAX_TRIGGERS: usize = 512;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Trig {
    Down {
        pad: u8,
        vel: u8,
        slice: Option<u8>,
        /// The event's length in frames, 0 when it has none.
        len: f32,
    },
    Up {
        pad: u8,
    },
    Param {
        pad: u8,
        param: AutoParam,
        value: f64,
    },
    Click {
        accent: bool,
        gain: f64,
    },
}

/// What the sequencer asks the player to do in the current block, at frame offsets.
pub struct Triggers {
    list: Vec<(f64, Trig)>,
}

impl Default for Triggers {
    fn default() -> Self {
        Triggers {
            list: Vec::with_capacity(MAX_TRIGGERS),
        }
    }
}

impl Triggers {
    fn push(&mut self, offset: f64, t: Trig) {
        if self.list.len() < MAX_TRIGGERS {
            self.list.push((offset, t));
        }
    }

    pub fn down(&mut self, offset: f64, pad: u8, vel: u8, slice: Option<u8>, len: f32) {
        self.push(
            offset,
            Trig::Down {
                pad,
                vel,
                slice,
                len,
            },
        );
    }

    pub fn up(&mut self, offset: f64, pad: u8) {
        self.push(offset, Trig::Up { pad });
    }

    pub fn param(&mut self, offset: f64, pad: u8, param: AutoParam, value: f64) {
        self.push(offset, Trig::Param { pad, param, value });
    }

    pub fn click(&mut self, offset: f64, accent: bool, gain: f64) {
        self.push(offset, Trig::Click { accent, gain });
    }

    pub fn clear(&mut self) {
        self.list.clear();
    }

    /// Stable order by offset: a pad's release, parameter or hit keeps its queued order.
    pub fn sort(&mut self) {
        for i in 1..self.list.len() {
            let x = self.list[i];
            let mut j = i;
            while j > 0 && self.list[j - 1].0 > x.0 {
                self.list[j] = self.list[j - 1];
                j -= 1;
            }
            self.list[j] = x;
        }
    }

    pub fn iter(&self) -> impl Iterator<Item = &(f64, Trig)> {
        self.list.iter()
    }

    pub fn len(&self) -> usize {
        self.list.len()
    }

    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }
}
