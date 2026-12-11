use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};

use mpc_core::midi::MidiEvent;

const NONE: u32 = u32::MAX;
const NO_PAD: u32 = 0xFF;

/// What the input has seen, for the probe readout. Written from the driver and watcher
/// threads with atomics; the names behind a lock change only on connect and disconnect.
#[derive(Debug)]
pub struct MidiStatus {
    connected: AtomicBool,
    port: Mutex<String>,
    note: Mutex<String>,
    /// note | velocity << 8 | pad << 16 (0xFF: not mapped); NONE before the first note.
    last: AtomicU32,
    last_cc: AtomicU32,
    last_time_us: AtomicU64,
    messages: AtomicU64,
    hits: AtomicU64,
    releases: AtomicU64,
    unmapped: AtomicU64,
    dropped: AtomicU64,
    cc: AtomicU64,
    aftertouch: AtomicU64,
    clock: AtomicU64,
    transport: AtomicU64,
    connects: AtomicU64,
    disconnects: AtomicU64,
}

impl Default for MidiStatus {
    fn default() -> Self {
        Self {
            connected: AtomicBool::new(false),
            port: Mutex::new(String::new()),
            note: Mutex::new(String::new()),
            last: AtomicU32::new(NONE),
            last_cc: AtomicU32::new(NONE),
            last_time_us: AtomicU64::new(0),
            messages: AtomicU64::new(0),
            hits: AtomicU64::new(0),
            releases: AtomicU64::new(0),
            unmapped: AtomicU64::new(0),
            dropped: AtomicU64::new(0),
            cc: AtomicU64::new(0),
            aftertouch: AtomicU64::new(0),
            clock: AtomicU64::new(0),
            transport: AtomicU64::new(0),
            connects: AtomicU64::new(0),
            disconnects: AtomicU64::new(0),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LastNote {
    pub note: u8,
    pub velocity: u8,
    /// None: the note is on no pad (or filtered by channel).
    pub pad: Option<u8>,
}

/// A copy of the counters at one moment.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MidiSnapshot {
    pub connected: bool,
    /// The open port, or what is being waited for.
    pub port: String,
    pub note: String,
    pub last: Option<LastNote>,
    /// (controller, value)
    pub last_cc: Option<(u8, u8)>,
    pub last_time_us: u64,
    pub messages: u64,
    pub hits: u64,
    pub releases: u64,
    pub unmapped: u64,
    pub dropped: u64,
    pub cc: u64,
    pub aftertouch: u64,
    pub clock: u64,
    /// Start, Continue and Stop.
    pub transport: u64,
    pub connects: u64,
    pub disconnects: u64,
}

fn inc(a: &AtomicU64) {
    a.fetch_add(1, Ordering::Relaxed);
}

fn note_of(e: &MidiEvent) -> (u32, u32) {
    match *e {
        MidiEvent::NoteOn { note, velocity, .. } => (note as u32, velocity as u32),
        _ => (0, 0),
    }
}

fn set(m: &Mutex<String>, s: &str) {
    let mut g = m.lock().unwrap_or_else(|e| e.into_inner());
    g.clear();
    g.push_str(s);
}

fn get(m: &Mutex<String>) -> String {
    m.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

impl MidiStatus {
    pub(crate) fn saw(&self, e: &MidiEvent, time_us: u64) {
        inc(&self.messages);
        self.last_time_us.store(time_us, Ordering::Relaxed);
        match *e {
            MidiEvent::ControlChange {
                controller, value, ..
            } => {
                inc(&self.cc);
                self.last_cc
                    .store(controller as u32 | (value as u32) << 8, Ordering::Relaxed);
            }
            MidiEvent::PolyAftertouch { .. } | MidiEvent::ChannelAftertouch { .. } => {
                inc(&self.aftertouch)
            }
            MidiEvent::Clock => inc(&self.clock),
            MidiEvent::Start | MidiEvent::Continue | MidiEvent::Stop => inc(&self.transport),
            _ => {}
        }
    }

    pub(crate) fn hit(&self, e: &MidiEvent, pad: u8, velocity: u8, ok: bool) {
        let (note, _) = note_of(e);
        self.last.store(
            note | (velocity as u32) << 8 | (pad as u32) << 16,
            Ordering::Relaxed,
        );
        inc(if ok { &self.hits } else { &self.dropped });
    }

    pub(crate) fn release(&self, ok: bool) {
        inc(if ok { &self.releases } else { &self.dropped });
    }

    pub(crate) fn unmapped(&self, e: &MidiEvent) {
        let (note, velocity) = note_of(e);
        self.last
            .store(note | velocity << 8 | NO_PAD << 16, Ordering::Relaxed);
        inc(&self.unmapped);
    }

    pub(crate) fn set_port(&self, port: &str, connected: bool, note: &str) {
        set(&self.port, port);
        set(&self.note, note);
        self.connected.store(connected, Ordering::Relaxed);
    }

    pub(crate) fn set_note(&self, note: &str) {
        set(&self.note, note);
    }

    pub(crate) fn connected(&self, port: &str) {
        self.set_port(port, true, "");
        inc(&self.connects);
    }

    pub(crate) fn disconnected(&self, port: &str, note: &str) {
        self.set_port(port, false, note);
        inc(&self.disconnects);
    }

    pub fn is_connected(&self) -> bool {
        self.connected.load(Ordering::Relaxed)
    }

    pub fn snapshot(&self) -> MidiSnapshot {
        let n = |a: &AtomicU64| a.load(Ordering::Relaxed);
        let last = self.last.load(Ordering::Relaxed);
        let cc = self.last_cc.load(Ordering::Relaxed);
        MidiSnapshot {
            connected: self.connected.load(Ordering::Relaxed),
            port: get(&self.port),
            note: get(&self.note),
            last: (last != NONE).then(|| LastNote {
                note: last as u8,
                velocity: (last >> 8) as u8,
                pad: ((last >> 16) & 0xFF != NO_PAD).then_some((last >> 16) as u8),
            }),
            last_cc: (cc != NONE).then_some((cc as u8, (cc >> 8) as u8)),
            last_time_us: n(&self.last_time_us),
            messages: n(&self.messages),
            hits: n(&self.hits),
            releases: n(&self.releases),
            unmapped: n(&self.unmapped),
            dropped: n(&self.dropped),
            cc: n(&self.cc),
            aftertouch: n(&self.aftertouch),
            clock: n(&self.clock),
            transport: n(&self.transport),
            connects: n(&self.connects),
            disconnects: n(&self.disconnects),
        }
    }
}
