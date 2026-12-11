use std::sync::Arc;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};

use mpc_core::Mixer;

use crate::sender::Sender;

/// Largest block rendered at once; bigger device buffers are rendered in chunks.
pub const MAX_BLOCK: usize = 2048;
pub const COMMAND_CAPACITY: usize = 256;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    Hit {
        pad: u8,
        velocity: u8,
    },
    /// Pad let go: ends Note On voices.
    Release {
        pad: u8,
    },
    StopAll,
}

#[derive(Debug, Default)]
pub struct Status {
    active_voices: AtomicU32,
    callbacks: AtomicU64,
    frames: AtomicU64,
    last_callback_frames: AtomicU32,
    dropped_commands: AtomicU64,
    stream_errors: AtomicU64,
}

impl Status {
    pub fn active_voices(&self) -> u32 {
        self.active_voices.load(Ordering::Relaxed)
    }
    pub fn callbacks(&self) -> u64 {
        self.callbacks.load(Ordering::Relaxed)
    }
    pub fn frames(&self) -> u64 {
        self.frames.load(Ordering::Relaxed)
    }
    pub fn last_callback_frames(&self) -> u32 {
        self.last_callback_frames.load(Ordering::Relaxed)
    }
    pub fn dropped_commands(&self) -> u64 {
        self.dropped_commands.load(Ordering::Relaxed)
    }
    pub fn stream_errors(&self) -> u64 {
        self.stream_errors.load(Ordering::Relaxed)
    }
    pub(crate) fn note_stream_error(&self) {
        self.stream_errors.fetch_add(1, Ordering::Relaxed);
    }
    pub(crate) fn note_dropped(&self) {
        self.dropped_commands.fetch_add(1, Ordering::Relaxed);
    }
}

/// The UI side: sends commands without blocking.
pub struct Controller {
    tx: rtrb::Producer<Command>,
    status: Arc<Status>,
    aux: Option<rtrb::Producer<Command>>,
}

impl Controller {
    /// False if the queue is full (the command is dropped and counted).
    pub fn send(&mut self, cmd: Command) -> bool {
        let ok = self.tx.push(cmd).is_ok();
        if !ok {
            self.status.dropped_commands.fetch_add(1, Ordering::Relaxed);
        }
        ok
    }

    pub fn hit(&mut self, pad: usize, velocity: u8) -> bool {
        self.send(Command::Hit {
            pad: pad.min(u8::MAX as usize) as u8,
            velocity,
        })
    }

    pub fn release(&mut self, pad: usize) -> bool {
        self.send(Command::Release {
            pad: pad.min(u8::MAX as usize) as u8,
        })
    }

    pub fn status(&self) -> &Arc<Status> {
        &self.status
    }

    /// A second sender for another thread (MIDI); there is one, so later calls get None.
    pub fn take_sender(&mut self) -> Option<Sender> {
        Some(Sender::new(self.aux.take()?, self.status.clone()))
    }
}

/// The audio side: owned by the real-time callback.
pub struct Engine {
    mixer: Mixer,
    rx: rtrb::Consumer<Command>,
    aux: rtrb::Consumer<Command>,
    status: Arc<Status>,
    l: Box<[f32]>,
    r: Box<[f32]>,
}

pub fn engine_pair(mixer: Mixer) -> (Controller, Engine) {
    let (tx, rx) = rtrb::RingBuffer::new(COMMAND_CAPACITY);
    let (aux_tx, aux) = rtrb::RingBuffer::new(COMMAND_CAPACITY);
    let status = Arc::new(Status::default());
    let controller = Controller {
        tx,
        status: status.clone(),
        aux: Some(aux_tx),
    };
    let engine = Engine {
        mixer,
        rx,
        aux,
        status,
        l: vec![0.0; MAX_BLOCK].into_boxed_slice(),
        r: vec![0.0; MAX_BLOCK].into_boxed_slice(),
    };
    (controller, engine)
}

impl Engine {
    pub fn mixer(&self) -> &Mixer {
        &self.mixer
    }

    pub fn status(&self) -> &Arc<Status> {
        &self.status
    }

    /// The whole callback body: apply queued commands, render, interleave into `out`.
    /// One output channel gets the mono sum; channels past the second get silence.
    /// No allocation, locking or blocking.
    pub fn process(&mut self, out: &mut [f32], channels: usize) {
        self.render_into(out, channels);
        self.end_callback(out.len() / channels.max(1));
    }

    /// `process` without the per-callback bookkeeping, for callers that split one callback.
    pub fn render_into(&mut self, out: &mut [f32], channels: usize) {
        while let Ok(cmd) = self.rx.pop().or_else(|_| self.aux.pop()) {
            match cmd {
                Command::Hit { pad, velocity } => {
                    self.mixer.trigger(pad as usize, velocity);
                }
                Command::Release { pad } => self.mixer.release(pad as usize),
                Command::StopAll => self.mixer.stop_all(),
            }
        }
        let channels = channels.max(1);
        let frames = out.len() / channels;
        let mut done = 0;
        while done < frames {
            let n = (frames - done).min(MAX_BLOCK);
            let (l, r) = (&mut self.l[..n], &mut self.r[..n]);
            self.mixer.render(l, r);
            let dest = &mut out[done * channels..(done + n) * channels];
            for (i, frame) in dest.chunks_exact_mut(channels).enumerate() {
                if channels == 1 {
                    frame[0] = 0.5 * (l[i] + r[i]);
                } else {
                    frame[0] = l[i];
                    frame[1] = r[i];
                    frame[2..].fill(0.0);
                }
            }
            done += n;
        }
        out[frames * channels..].fill(0.0);
    }

    pub fn end_callback(&mut self, frames: usize) {
        let s = &self.status;
        s.active_voices
            .store(self.mixer.active_voices() as u32, Ordering::Relaxed);
        s.callbacks.fetch_add(1, Ordering::Relaxed);
        s.frames.fetch_add(frames as u64, Ordering::Relaxed);
        s.last_callback_frames
            .store(frames as u32, Ordering::Relaxed);
    }
}
