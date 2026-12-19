//! MIDI input ports to pad hits: parse and map in the driver's callback, then push
//! straight into the audio command queue, so a hit never waits for a UI frame.

mod device;
mod status;
#[cfg(test)]
mod tests;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::JoinHandle;
use std::time::Duration;

use mpc_core::midi::{Held, MidiEvent, MidiMap, PadEvent, Parser};

pub use device::{MidirSource, list_ports};
pub use status::{LastNote, MidiSnapshot, MidiStatus};

use crate::Sender;

/// How often the port list is checked for a port that left or came back.
pub const POLL_INTERVAL: Duration = Duration::from_millis(500);

/// Where mapped hits go. `time_us` is the driver's timestamp in microseconds; its
/// origin is per connection and differs between backends.
pub trait PadSink {
    /// False if the hit was dropped.
    fn hit(&mut self, pad: u8, velocity: u8, time_us: u64) -> bool;
    fn release(&mut self, pad: u8, time_us: u64) -> bool;
}

/// Hits take effect at the start of the next audio block, as UI hits do.
impl PadSink for Sender {
    fn hit(&mut self, pad: u8, velocity: u8, _time_us: u64) -> bool {
        Sender::hit(self, pad, velocity)
    }
    fn release(&mut self, pad: u8, _time_us: u64) -> bool {
        Sender::release(self, pad)
    }
}

/// Parser, map and sink for one input; it outlives connections.
pub struct Handler<S> {
    parser: Parser,
    held: Held,
    map: MidiMap,
    sink: S,
    status: Arc<MidiStatus>,
    last_time: u64,
}

impl<S: PadSink> Handler<S> {
    pub fn new(map: MidiMap, sink: S, status: Arc<MidiStatus>) -> Self {
        Self {
            parser: Parser::new(),
            held: Held::default(),
            map,
            sink,
            status,
            last_time: 0,
        }
    }

    pub fn map(&self) -> &MidiMap {
        &self.map
    }

    pub fn sink(&self) -> &S {
        &self.sink
    }

    /// One driver callback: bytes as they came, in order.
    pub fn receive(&mut self, time_us: u64, bytes: &[u8]) {
        self.last_time = time_us;
        let Self {
            parser,
            held,
            map,
            sink,
            status,
            ..
        } = self;
        parser.feed(bytes, |e| {
            status.saw(&e, time_us);
            match map.apply(held, &e) {
                Some(PadEvent::Hit { pad, velocity }) => {
                    let ok = sink.hit(pad, velocity, time_us);
                    status.hit(&e, pad, velocity, ok);
                }
                Some(PadEvent::Release { pad }) => {
                    let ok = sink.release(pad, time_us);
                    status.release(ok);
                }
                None => {
                    if let MidiEvent::NoteOn { .. } = e {
                        status.unmapped(&e);
                    }
                }
            }
        });
    }

    /// The port went away: lift every pad it held so nothing hangs, and start parsing afresh.
    pub fn connection_lost(&mut self) {
        let Self {
            held,
            sink,
            status,
            last_time,
            ..
        } = self;
        held.release_all(|pad| {
            let ok = sink.release(pad, *last_time);
            status.release(ok);
        });
        self.parser.reset();
    }
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Driver callback: timestamp in microseconds and the bytes received.
pub type Callback = Box<dyn FnMut(u64, &[u8]) + Send>;

/// A provider of input ports: midir, or a fake in tests.
pub trait PortSource {
    /// Open connection; dropping it closes the port.
    type Connection;
    fn ports(&mut self) -> Result<Vec<String>, String>;
    fn connect(&mut self, port: &str, callback: Callback) -> Result<Self::Connection, String>;
    /// Sleeps between polls; a backend may process its system events here.
    fn wait(&mut self, interval: Duration) {
        std::thread::park_timeout(interval);
    }
}

fn shown(spec: &str) -> &str {
    if spec == ANY { "any controller" } else { spec }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Resolve {
    Found(usize),
    Missing,
    /// Several ports contain the name and none is an exact match.
    Ambiguous(Vec<String>),
}

/// The spec for whatever controller is plugged in.
pub const ANY: &str = "*";

/// A port of a thing plugged in: not the system's network session, nor the app's own port.
fn hardware(port: &str) -> bool {
    let p = port.to_lowercase();
    !["network", "session", "mpc-rs"]
        .iter()
        .any(|x| p.contains(x))
}

/// [`ANY`] is the first hardware port. Otherwise the exact name first, then a number as a port index, then the one port whose name contains
/// the text (case ignored; ALSA adds client:port numbers that change on replug).
pub fn resolve_port(spec: &str, ports: &[String]) -> Resolve {
    if spec == ANY {
        let first = ports.iter().position(|p| hardware(p));
        return first.map_or(Resolve::Missing, Resolve::Found);
    }
    if let Some(i) = ports.iter().position(|p| p == spec) {
        return Resolve::Found(i);
    }
    if let Ok(i) = spec.parse::<usize>() {
        return if i < ports.len() {
            Resolve::Found(i)
        } else {
            Resolve::Missing
        };
    }
    let want = spec.to_lowercase();
    let hits: Vec<usize> = (0..ports.len())
        .filter(|&i| !want.is_empty() && ports[i].to_lowercase().contains(&want))
        .collect();
    match hits.as_slice() {
        [i] => Resolve::Found(*i),
        [] => Resolve::Missing,
        many => Resolve::Ambiguous(many.iter().map(|&i| ports[i].clone()).collect()),
    }
}

/// The port name without ALSA's trailing `client:port` numbers, which change on replug.
pub fn stable_name(name: &str) -> &str {
    match name.rsplit_once(' ') {
        Some((head, tail))
            if !head.is_empty()
                && tail.split_once(':').is_some_and(|(a, b)| {
                    !a.is_empty()
                        && !b.is_empty()
                        && a.bytes().chain(b.bytes()).all(|c| c.is_ascii_digit())
                }) =>
        {
            head
        }
        _ => name,
    }
}

/// Keeps one port open by name: connects when it appears, lets go when it disappears.
pub struct Watcher<P: PortSource, S> {
    spec: String,
    source: P,
    handler: Arc<Mutex<Handler<S>>>,
    status: Arc<MidiStatus>,
    open: Option<(String, P::Connection)>,
}

impl<P: PortSource, S: PadSink + Send + 'static> Watcher<P, S> {
    pub fn new(spec: &str, source: P, map: MidiMap, sink: S, status: Arc<MidiStatus>) -> Self {
        status.set_port(shown(spec), false, "waiting for the port");
        Self {
            spec: spec.to_string(),
            source,
            handler: Arc::new(Mutex::new(Handler::new(map, sink, status.clone()))),
            status,
            open: None,
        }
    }

    pub fn connected(&self) -> Option<&str> {
        self.open.as_ref().map(|(name, _)| name.as_str())
    }

    pub fn handler(&self) -> MutexGuard<'_, Handler<S>> {
        lock(&self.handler)
    }

    /// One check of the port list; cheap enough to call twice a second.
    pub fn poll(&mut self) {
        let ports = match self.source.ports() {
            Ok(p) => p,
            Err(e) => {
                self.status.set_note(&format!("port list: {e}"));
                return;
            }
        };
        if let Some((name, _)) = &self.open {
            if ports.contains(name) {
                return;
            }
            let name = name.clone();
            self.open = None;
            lock(&self.handler).connection_lost();
            self.status
                .disconnected(&name, "port gone, waiting for it to return");
        }
        let name = match resolve_port(&self.spec, &ports) {
            Resolve::Found(i) => ports[i].clone(),
            Resolve::Missing => return,
            Resolve::Ambiguous(names) => {
                self.status
                    .set_note(&format!("several ports match: {}", names.join(", ")));
                return;
            }
        };
        let handler = self.handler.clone();
        let callback: Callback = Box::new(move |t, bytes| lock(&handler).receive(t, bytes));
        match self.source.connect(&name, callback) {
            Ok(conn) => {
                lock(&self.handler).parser.reset();
                if self.spec.parse::<usize>().is_ok() && self.spec != name {
                    self.spec = stable_name(&name).to_string();
                }
                self.status.connected(&name);
                self.open = Some((name, conn));
            }
            Err(e) => self.status.set_note(&format!("open {name}: {e}")),
        }
    }
}

/// A watcher on its own thread; stops and closes the port when dropped.
pub struct MidiInput {
    status: Arc<MidiStatus>,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl MidiInput {
    /// `make` builds the source on the watcher thread, so connections never cross threads.
    pub fn spawn<P, S, F>(
        spec: &str,
        make: F,
        map: MidiMap,
        sink: S,
        interval: Duration,
    ) -> MidiInput
    where
        P: PortSource,
        S: PadSink + Send + 'static,
        F: FnOnce() -> Result<P, String> + Send + 'static,
    {
        let status = Arc::new(MidiStatus::default());
        status.set_port(shown(spec), false, "starting");
        let stop = Arc::new(AtomicBool::new(false));
        let (st, flag, spec) = (status.clone(), stop.clone(), spec.to_string());
        let thread = std::thread::Builder::new()
            .name("midi-in".into())
            .spawn(move || {
                let source = match make() {
                    Ok(s) => s,
                    Err(e) => {
                        st.set_note(&format!("midi: {e}"));
                        return;
                    }
                };
                let mut watcher = Watcher::new(&spec, source, map, sink, st);
                while !flag.load(Ordering::Relaxed) {
                    watcher.poll();
                    watcher.source.wait(interval);
                }
            })
            .ok();
        if thread.is_none() {
            status.set_note("could not start the MIDI thread");
        }
        MidiInput {
            status,
            stop,
            thread,
        }
    }

    /// Opens `spec` through midir; hits go to `sender`.
    pub fn open(spec: &str, map: MidiMap, sender: Sender) -> MidiInput {
        MidiInput::spawn(spec, MidirSource::new, map, sender, POLL_INTERVAL)
    }

    pub fn status(&self) -> &Arc<MidiStatus> {
        &self.status
    }
}

impl Drop for MidiInput {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(t) = self.thread.take() {
            t.thread().unpark();
            let _ = t.join();
        }
    }
}
