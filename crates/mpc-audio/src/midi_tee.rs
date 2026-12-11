//! The MIDI Configuration rows on the input side, wrapped around any port source so the
//! pad handler is untouched: MIDI Sync In (clock, Start/Stop/Continue, Song Position, or
//! time code) drives the transport, Receive Program Change selects sequences, MIDI Thru forwards what came in,
//! and Pad MIDI In Off keeps notes from the pads. Also the app's own (virtual) ports.

use std::sync::mpsc;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use mpc_core::midi::{MidiEvent, Parser};
use mpc_core::midi_sync::{
    ClockFollower, MidiSettings, MtcAction, MtcFollower, PPQ_PER_PULSE, PULSES_PER_QUARTER,
    ProgramChange, SyncAction, ticks_at,
};
use mpc_core::project::SEQUENCE_COUNT;

use crate::engine::{Command, Status};
use crate::midi::{Callback, PadSink, PortSource, Resolve, resolve_port};
use crate::midi_out::MidiSink;
use crate::sender::Sender;

/// The playhead is moved when it is off the master by more than this, on average over a beat.
pub const PHASE_TOLERANCE_TICKS: f64 = PPQ_PER_PULSE;
const CLIENT: &str = "mpc-rs";

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// The engine's second queue, shared by the pad handler and the sync follower; both run on
/// the MIDI driver's thread, never the audio thread.
#[derive(Clone)]
pub struct SharedSender(Arc<Mutex<Sender>>);

impl SharedSender {
    pub fn new(sender: Sender) -> Self {
        Self(Arc::new(Mutex::new(sender)))
    }

    pub fn send(&self, cmd: Command) -> bool {
        lock(&self.0).send(cmd)
    }

    pub fn status(&self) -> Arc<Status> {
        lock(&self.0).status().clone()
    }
}

impl PadSink for SharedSender {
    fn hit(&mut self, pad: u8, velocity: u8, _time_us: u64) -> bool {
        lock(&self.0).hit(pad, velocity)
    }
    fn release(&mut self, pad: u8, _time_us: u64) -> bool {
        lock(&self.0).release(pad)
    }
}

/// Where the sync follower's transport goes.
pub trait TransportSink: Send {
    fn command(&mut self, cmd: Command) -> bool;
    /// A new tempo from the master (steps of `BPM_STEP`). Pads that stretch to the tempo
    /// need renders for it first (`Command::Warps`); a sink that can build them overrides
    /// this, otherwise those pads stay silent at a tempo they were not rendered for.
    fn tempo(&mut self, bpm: f64) -> bool {
        self.command(Command::Bpm(bpm))
    }
    /// Playing (and not counting in), the playhead tick and the sequence length.
    fn position(&self) -> Option<(f64, f64)>;
    /// The tempo, for time code (which carries none); 120 when unknown.
    fn bpm(&self) -> f64 {
        120.0
    }
}

/// Time code positions averaged before the playhead is moved (half a second).
const MTC_AVERAGE: usize = 8;

impl TransportSink for SharedSender {
    fn command(&mut self, cmd: Command) -> bool {
        self.send(cmd)
    }
    fn position(&self) -> Option<(f64, f64)> {
        let t = self.status().transport();
        (t.playing && !t.count_in).then_some((t.tick, t.length))
    }
    fn bpm(&self) -> f64 {
        self.status().transport().bpm
    }
}

/// Counters for a readout.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct SyncReport {
    pub following: bool,
    pub bpm: Option<f64>,
    /// Playhead moves made to stay with the master.
    pub corrections: u64,
    /// The last beat's average distance from the master, in ticks (positive: ahead).
    pub last_error: f64,
    pub program_changes: u64,
}

pub struct MidiIn<T> {
    settings: MidiSettings,
    follower: ClockFollower,
    time_code: MtcFollower,
    /// When the last bytes came, on the driver's clock and ours, for `poll`.
    last: Option<(Instant, u64)>,
    parser: Parser,
    strip: Parser,
    transport: T,
    thru: Option<mpsc::Sender<Vec<u8>>>,
    phase_sum: f64,
    phase_n: usize,
    report: SyncReport,
}

impl<T: TransportSink> MidiIn<T> {
    pub fn new(settings: MidiSettings, transport: T) -> Self {
        Self {
            settings,
            follower: ClockFollower::default(),
            time_code: MtcFollower::default(),
            last: None,
            parser: Parser::new(),
            strip: Parser::new(),
            transport,
            thru: None,
            phase_sum: 0.0,
            phase_n: 0,
            report: SyncReport::default(),
        }
    }

    pub fn set_settings(&mut self, settings: MidiSettings) {
        if !settings.sync_in.clock() {
            self.follower = ClockFollower::default();
        }
        if !settings.sync_in.mtc() {
            self.time_code = MtcFollower::default();
        }
        self.settings = settings;
    }

    /// Where MIDI Thru sends (the output thread's sender).
    pub fn set_thru(&mut self, thru: Option<mpsc::Sender<Vec<u8>>>) {
        self.thru = thru;
    }

    pub fn report(&self) -> SyncReport {
        SyncReport {
            following: (self.settings.sync_in.clock() && self.follower.running())
                || (self.settings.sync_in.mtc() && self.time_code.running()),
            bpm: self.follower.bpm(),
            ..self.report
        }
    }

    /// One driver callback. Returns the bytes the pad handler should see: all of them, or
    /// everything but notes when Pad MIDI In is Off.
    pub fn receive<'a>(
        &mut self,
        time_us: u64,
        bytes: &'a [u8],
        keep: &'a mut Vec<u8>,
    ) -> &'a [u8] {
        let s = self.settings;
        if s.thru
            && let Some(tx) = &self.thru
        {
            let fwd: Vec<u8> = if s.sync_out.mtc() && is_time_code(bytes) {
                Vec::new()
            } else if s.sync_out.clock() {
                bytes
                    .iter()
                    .copied()
                    .filter(|b| !matches!(b, 0xF8 | 0xFA | 0xFB | 0xFC))
                    .collect()
            } else {
                bytes.to_vec()
            };
            if !fwd.is_empty() {
                let _ = tx.send(fwd);
            }
        }
        if s.sync_in.clock() {
            let Self {
                follower,
                transport,
                ..
            } = self;
            follower.feed(time_us, bytes, |a| {
                let cmd = match a {
                    SyncAction::Start => Command::Play { cont: false },
                    SyncAction::Continue => Command::Play { cont: true },
                    SyncAction::Stop => Command::Stop,
                    SyncAction::Locate(tick) => Command::Locate {
                        tick: Some(tick),
                        delta: None,
                    },
                    SyncAction::Bpm(bpm) => {
                        transport.tempo(bpm);
                        return;
                    }
                };
                transport.command(cmd);
            });
            for _ in bytes.iter().filter(|&&b| b == 0xF8) {
                self.track_phase();
            }
        }
        if s.sync_in.mtc() {
            self.last = Some((Instant::now(), time_us));
            let bpm = self.transport.bpm();
            let mut actions = Vec::new();
            self.time_code.feed(time_us, bytes, |a| actions.push(a));
            for a in actions {
                self.time_code_action(a, bpm);
            }
        }
        if s.program_change == ProgramChange::Sequence {
            let Self {
                parser,
                transport,
                report,
                ..
            } = self;
            parser.feed(bytes, |e| {
                if let MidiEvent::ProgramChange { channel, program } = e
                    && s.in_channel.accepts(channel)
                    && (program as usize) < SEQUENCE_COUNT
                {
                    transport.command(Command::Select(program));
                    report.program_changes += 1;
                }
            });
        }
        if s.pad_in {
            return bytes;
        }
        keep.clear();
        self.strip.feed(bytes, |e| {
            if !matches!(
                e,
                MidiEvent::NoteOn { .. }
                    | MidiEvent::NoteOff { .. }
                    | MidiEvent::PolyAftertouch { .. }
            ) {
                let (b, n) = encode(&e);
                keep.extend_from_slice(&b[..n]);
            }
        });
        keep
    }

    /// Time code stops when it stops coming: call this now and then (the panel does, each
    /// frame) so a master that stopped stops the transport.
    pub fn poll(&mut self, now: Instant) {
        if !self.settings.sync_in.mtc() {
            return;
        }
        let Some((at, us)) = self.last else {
            return;
        };
        let us = us + now.saturating_duration_since(at).as_micros() as u64;
        let mut stop = false;
        self.time_code.idle(us, |a| stop = a == MtcAction::Stop);
        if stop {
            self.time_code_action(MtcAction::Stop, 0.0);
        }
    }

    fn time_code_action(&mut self, a: MtcAction, bpm: f64) {
        match a {
            MtcAction::Locate(secs) => {
                self.transport.command(Command::Locate {
                    tick: Some(ticks_at(secs, bpm)),
                    delta: None,
                });
            }
            MtcAction::Start(secs) => {
                self.phase_n = 0;
                self.phase_sum = 0.0;
                self.transport.command(Command::Locate {
                    tick: Some(ticks_at(secs, bpm)),
                    delta: None,
                });
                self.transport.command(Command::Play { cont: true });
            }
            MtcAction::Stop => {
                self.transport.command(Command::Stop);
            }
            MtcAction::Position(secs) => {
                let Some((tick, length)) = self.transport.position() else {
                    return;
                };
                if length <= 0.0 {
                    return;
                }
                let d = (tick - ticks_at(secs, bpm)).rem_euclid(length);
                self.phase_sum += if d > length / 2.0 { d - length } else { d };
                self.phase_n += 1;
                if self.phase_n >= MTC_AVERAGE {
                    self.correct();
                }
            }
        }
    }

    fn correct(&mut self) {
        let mean = self.phase_sum / self.phase_n as f64;
        self.report.last_error = mean;
        self.phase_sum = 0.0;
        self.phase_n = 0;
        if mean.abs() > PHASE_TOLERANCE_TICKS {
            self.transport.command(Command::Locate {
                tick: None,
                delta: Some(-mean),
            });
            self.report.corrections += 1;
        }
    }

    fn track_phase(&mut self) {
        let Some((tick, length)) = self.transport.position() else {
            self.phase_n = 0;
            self.phase_sum = 0.0;
            return;
        };
        let Some(err) = self.follower.phase_error(tick, length) else {
            return;
        };
        self.phase_sum += err;
        self.phase_n += 1;
        if self.phase_n >= PULSES_PER_QUARTER {
            self.correct();
        }
    }
}

/// A quarter frame or a full-frame time code message.
fn is_time_code(bytes: &[u8]) -> bool {
    matches!(bytes, [0xF1, _] | [0xF0, 0x7F, _, 0x01, 0x01, ..])
}

/// A message as bytes, with its status byte.
pub fn encode(e: &MidiEvent) -> ([u8; 3], usize) {
    match *e {
        MidiEvent::NoteOn {
            channel,
            note,
            velocity,
        } => ([0x90 | channel, note, velocity], 3),
        MidiEvent::NoteOff {
            channel,
            note,
            velocity,
        } => ([0x80 | channel, note, velocity], 3),
        MidiEvent::PolyAftertouch {
            channel,
            note,
            pressure,
        } => ([0xA0 | channel, note, pressure], 3),
        MidiEvent::ControlChange {
            channel,
            controller,
            value,
        } => ([0xB0 | channel, controller, value], 3),
        MidiEvent::ProgramChange { channel, program } => ([0xC0 | channel, program, 0], 2),
        MidiEvent::ChannelAftertouch { channel, pressure } => ([0xD0 | channel, pressure, 0], 2),
        MidiEvent::PitchBend { channel, value } => (
            [
                0xE0 | channel,
                (value & 0x7F) as u8,
                (value >> 7 & 0x7F) as u8,
            ],
            3,
        ),
        MidiEvent::Clock => ([0xF8, 0, 0], 1),
        MidiEvent::Start => ([0xFA, 0, 0], 1),
        MidiEvent::Continue => ([0xFB, 0, 0], 1),
        MidiEvent::Stop => ([0xFC, 0, 0], 1),
        MidiEvent::ActiveSensing => ([0xFE, 0, 0], 1),
        MidiEvent::Reset => ([0xFF, 0, 0], 1),
    }
}

/// Wraps a port source so every callback passes through a shared `MidiIn` first.
pub struct TeeSource<P, T> {
    inner: P,
    midi_in: Arc<Mutex<MidiIn<T>>>,
}

impl<P, T> TeeSource<P, T> {
    pub fn new(inner: P, midi_in: Arc<Mutex<MidiIn<T>>>) -> Self {
        Self { inner, midi_in }
    }
}

impl<P: PortSource, T: TransportSink + 'static> PortSource for TeeSource<P, T> {
    type Connection = P::Connection;

    fn ports(&mut self) -> Result<Vec<String>, String> {
        self.inner.ports()
    }

    fn connect(&mut self, port: &str, mut callback: Callback) -> Result<Self::Connection, String> {
        let midi_in = self.midi_in.clone();
        let mut keep = Vec::new();
        self.inner.connect(
            port,
            Box::new(move |t, bytes| {
                let pass = lock(&midi_in).receive(t, bytes, &mut keep).to_vec();
                if !pass.is_empty() {
                    callback(t, &pass);
                }
            }),
        )
    }

    fn wait(&mut self, interval: Duration) {
        self.inner.wait(interval)
    }
}

/// The app's own input port, which other software sends to (macOS and Linux).
#[cfg(unix)]
pub struct VirtualSource {
    name: String,
}

#[cfg(unix)]
impl VirtualSource {
    pub fn new(name: &str) -> Self {
        Self {
            name: name.to_string(),
        }
    }
}

#[cfg(unix)]
impl PortSource for VirtualSource {
    type Connection = midir::MidiInputConnection<()>;

    fn ports(&mut self) -> Result<Vec<String>, String> {
        Ok(vec![self.name.clone()])
    }

    fn connect(&mut self, port: &str, mut callback: Callback) -> Result<Self::Connection, String> {
        use midir::os::unix::VirtualInput;
        let mut input = midir::MidiInput::new(CLIENT).map_err(|e| e.to_string())?;
        input.ignore(midir::Ignore::Sysex | midir::Ignore::ActiveSense);
        input
            .create_virtual(port, move |t, bytes, _| callback(t, bytes), ())
            .map_err(|e| e.kind().to_string())
    }
}

/// An OS output port, or the app's own (virtual) output port.
pub struct MidirSink(midir::MidiOutputConnection);

impl MidirSink {
    /// The output port `spec` names (exact name, index, or a unique part of a name).
    pub fn connect(spec: &str) -> Result<MidirSink, String> {
        let out = midir::MidiOutput::new(CLIENT).map_err(|e| e.to_string())?;
        let ports = out.ports();
        let names: Vec<String> = ports.iter().filter_map(|p| out.port_name(p).ok()).collect();
        let i = match resolve_port(spec, &names) {
            Resolve::Found(i) => i,
            Resolve::Missing => return Err(format!("no MIDI output \"{spec}\"")),
            Resolve::Ambiguous(n) => {
                return Err(format!("several outputs match: {}", n.join(", ")));
            }
        };
        out.connect(&ports[i], "mpc-rs-out")
            .map(MidirSink)
            .map_err(|e| e.kind().to_string())
    }

    #[cfg(unix)]
    pub fn virtual_port(name: &str) -> Result<MidirSink, String> {
        use midir::os::unix::VirtualOutput;
        let out = midir::MidiOutput::new(CLIENT).map_err(|e| e.to_string())?;
        out.create_virtual(name)
            .map(MidirSink)
            .map_err(|e| e.kind().to_string())
    }
}

impl MidiSink for MidirSink {
    fn send(&mut self, message: &[u8]) -> Result<(), String> {
        self.0.send(message).map_err(|e| e.to_string())
    }
}

/// The output port names, in system order. Lists only; opens nothing.
pub fn list_output_ports() -> Result<Vec<String>, String> {
    let out = midir::MidiOutput::new(CLIENT).map_err(|e| e.to_string())?;
    Ok(out
        .ports()
        .iter()
        .filter_map(|p| out.port_name(p).ok())
        .collect())
}
