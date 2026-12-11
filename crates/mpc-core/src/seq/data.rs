use crate::project::{AutoEvent, AutoParam, NoteEvent, Sequence};

/// Notes a sequence can gain in the audio callback before it is full.
pub const NOTE_HEADROOM: usize = 1024;
pub const AUTO_HEADROOM: usize = 256;

/// Which of the sequencer's two "recorded this pass" sets an event is in (see `Seq`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct Sets([u32; 2]);

impl Sets {
    pub fn has(&self, set: u32) -> bool {
        set != 0 && self.0.contains(&set)
    }

    /// `live` are the sets in use; a slot holding any other set is free.
    pub fn add(&mut self, set: u32, live: [u32; 2]) {
        if self.has(set) {
            return;
        }
        if let Some(slot) = self.0.iter_mut().find(|s| !live.contains(s)) {
            *slot = set;
        }
    }

    pub fn remove(&mut self, set: u32) {
        for s in &mut self.0 {
            if *s == set {
                *s = 0;
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Note {
    pub tick: u32,
    pub pad: u8,
    pub vel: u8,
    pub dur: u32,
    pub slice: Option<u8>,
    pub(crate) id: u32,
    pub(crate) sets: Sets,
}

impl Note {
    pub fn new(tick: u32, pad: u8, vel: u8, dur: u32, slice: Option<u8>) -> Note {
        Note {
            tick,
            pad,
            vel,
            dur,
            slice,
            id: 0,
            sets: Sets::default(),
        }
    }

    pub fn event(&self) -> NoteEvent {
        let mut e = NoteEvent::new(self.tick, self.pad, self.vel, self.dur);
        e.slice = self.slice;
        e
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Auto {
    pub tick: u32,
    pub pad: u8,
    pub param: AutoParam,
    pub value: f64,
    pub(crate) sets: Sets,
}

impl Auto {
    pub fn event(&self) -> AutoEvent {
        AutoEvent {
            tick: self.tick,
            pad: self.pad,
            param: self.param,
            value: self.value,
            extra: None,
        }
    }
}

/// A sequence as the engine plays it: tick-sorted events with room to record into, and the
/// buffers its playback schedule is built in.
#[derive(Debug, Clone, PartialEq)]
pub struct SeqData {
    pub bars: u32,
    pub bpm: f64,
    pub notes: Vec<Note>,
    pub autos: Vec<Auto>,
    pub(crate) sched: Vec<(f64, u32)>,
    pub(crate) auto_sched: Vec<u32>,
}

impl SeqData {
    pub fn from_sequence(s: &Sequence) -> SeqData {
        let notes: Vec<Note> = s
            .events
            .iter()
            .map(|e| Note::new(e.tick, e.pad, e.vel, e.dur, e.slice))
            .collect();
        let autos: Vec<Auto> = s
            .automation
            .iter()
            .map(|a| Auto {
                tick: a.tick,
                pad: a.pad,
                param: a.param,
                value: a.value,
                sets: Sets::default(),
            })
            .collect();
        let mut d = SeqData {
            bars: s.bars,
            bpm: s.bpm,
            notes,
            autos,
            sched: Vec::new(),
            auto_sched: Vec::new(),
        };
        d.reserve();
        d
    }

    /// Room to record into without allocating in the audio callback.
    pub fn reserve(&mut self) {
        self.notes.reserve(NOTE_HEADROOM);
        self.autos.reserve(AUTO_HEADROOM);
        self.sched = Vec::with_capacity(self.notes.capacity());
        self.auto_sched = Vec::with_capacity(self.autos.capacity());
    }

    pub fn note_room(&self) -> usize {
        self.notes.capacity().min(self.sched.capacity()) - self.notes.len()
    }

    pub fn auto_room(&self) -> usize {
        self.autos.capacity().min(self.auto_sched.capacity()) - self.autos.len()
    }

    /// After the events with the same tick, as term-mpc inserts. False when full.
    pub(crate) fn insert_note(&mut self, n: Note) -> bool {
        if self.note_room() == 0 {
            return false;
        }
        let at = self.notes.partition_point(|e| e.tick <= n.tick);
        self.notes.insert(at, n);
        true
    }

    pub(crate) fn insert_auto(&mut self, a: Auto) -> bool {
        if self.auto_room() == 0 {
            return false;
        }
        let at = self.autos.partition_point(|e| e.tick <= a.tick);
        self.autos.insert(at, a);
        true
    }
}

/// An edit the sequencer made while recording, reported to the app with a serial.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Edit {
    Note(Note),
    Auto(Auto),
    /// One erased event; the erases of one pad in one pass share a serial.
    Erase {
        pad: u8,
        tick: u32,
    },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Recorded {
    pub seq: usize,
    pub n: u64,
    pub edit: Edit,
}

impl Recorded {
    /// Applies the edit to the app's copy of the project, as the engine applied it.
    pub fn apply_to(&self, seqs: &mut [Sequence]) {
        let Some(s) = seqs.get_mut(self.seq) else {
            return;
        };
        match self.edit {
            Edit::Note(n) => s.insert(n.event()),
            Edit::Auto(a) => {
                let at = s.automation.partition_point(|e| e.tick <= a.tick);
                s.automation.insert(at, a.event());
            }
            Edit::Erase { pad, tick } => s.events.retain(|e| e.pad != pad || e.tick != tick),
        }
    }
}

const LOG_LIMIT: usize = 4096;

/// Port of term-mpc's RecordLog: edits kept until the app confirms it has them, so a
/// sequence it sends without them does not wipe them out. Fixed capacity: the oldest go.
pub(crate) struct RecordLog {
    serial: u64,
    entries: Vec<Recorded>,
    start: usize,
}

impl RecordLog {
    pub fn new() -> Self {
        RecordLog {
            serial: 0,
            entries: Vec::with_capacity(LOG_LIMIT),
            start: 0,
        }
    }

    pub fn next(&mut self) -> u64 {
        self.serial += 1;
        self.serial
    }

    pub fn add(&mut self, r: Recorded) {
        if self.entries.len() < LOG_LIMIT {
            self.entries.push(r);
        } else {
            self.entries[self.start] = r;
            self.start = (self.start + 1) % LOG_LIMIT;
        }
    }

    pub fn clear(&mut self) {
        self.entries.clear();
        self.start = 0;
    }

    fn get(&self, i: usize) -> &Recorded {
        &self.entries[(self.start + i) % self.entries.len()]
    }

    /// `seq` as the app sent it for slot `index`, plus the logged edits after serial `seen`
    /// (without `seen`, `seq` replaces everything and the log is emptied).
    pub fn merge(&mut self, index: usize, seq: &mut SeqData, seen: Option<u64>) {
        let Some(seen) = seen else {
            self.clear();
            return;
        };
        let keep = (0..self.entries.len()).find(|&i| self.get(i).n > seen);
        let Some(first) = keep else {
            self.clear();
            return;
        };
        let mut tmp = std::mem::take(&mut self.entries);
        tmp.rotate_left(self.start);
        tmp.drain(..first);
        self.entries = tmp;
        self.start = 0;
        for r in &self.entries {
            if r.seq != index {
                continue;
            }
            match r.edit {
                Edit::Note(note) => {
                    seq.insert_note(note);
                }
                Edit::Auto(a) => {
                    seq.insert_auto(a);
                }
                Edit::Erase { pad, tick } => seq.notes.retain(|e| e.pad != pad || e.tick != tick),
            }
        }
    }
}
