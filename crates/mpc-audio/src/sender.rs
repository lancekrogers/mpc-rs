use std::sync::Arc;

use crate::engine::{Command, Status};

/// Commands from a thread other than the UI's. The audio callback drains it with the UI
/// queue at the start of every block; pushing never blocks or allocates.
pub struct Sender {
    tx: rtrb::Producer<Command>,
    status: Arc<Status>,
}

impl Sender {
    pub(crate) fn new(tx: rtrb::Producer<Command>, status: Arc<Status>) -> Self {
        Self { tx, status }
    }

    /// False if the queue is full (the command is dropped and counted).
    pub fn send(&mut self, cmd: Command) -> bool {
        let ok = self.tx.push(cmd).is_ok();
        if !ok {
            self.status.note_dropped();
        }
        ok
    }

    pub fn hit(&mut self, pad: u8, velocity: u8) -> bool {
        self.send(Command::Hit { pad, velocity })
    }

    pub fn release(&mut self, pad: u8) -> bool {
        self.send(Command::Release { pad })
    }

    pub fn status(&self) -> &Arc<Status> {
        &self.status
    }
}
