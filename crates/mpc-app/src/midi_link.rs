//! The MIDI Configuration rows at work: the input wrapped by `MidiIn` (sync in, Program
//! Change, Thru, Pad MIDI In), the output thread (pad notes, Thru, clock out), and what the
//! panel must see from the driver thread: aftertouch, CC and notes for pressure and the
//! knobs, and an external tempo, which the panel applies with its warp renders.

use std::sync::mpsc::{self, Receiver, Sender as MpscSender};
use std::sync::{Arc, Mutex, MutexGuard};

use mpc_audio::midi::{Callback, MidiInput, POLL_INTERVAL, PortSource};
use mpc_audio::{
    ClockFeed, ClockShared, Command, MidiIn, MidiOut, MidirSink, PadNotes, SharedSender,
    TransportSink,
};
use mpc_core::midi::MidiMap;
use mpc_core::midi_sync::{MidiPort, MidiSettings};

/// What the driver thread hands the panel.
#[derive(Debug, Clone, PartialEq)]
pub enum FromMidi {
    /// One callback's bytes, without clock and other real-time bytes.
    Bytes(Vec<u8>),
    /// The master's tempo while following MIDI clock.
    Tempo(f64),
}

/// The name of the app's own ports.
pub const VIRTUAL_PORT: &str = "mpc-rs";

/// The systems where the app can make MIDI ports of its own.
pub const OWN_PORT: bool = cfg!(all(unix, not(target_os = "android")));

/// Why MIDI Port USB does nothing on the others.
#[cfg(windows)]
pub const NO_OWN_PORT: &str = "Windows lets no app make a port; use --midi and --midi-out";
#[cfg(target_os = "android")]
pub const NO_OWN_PORT: &str = "not on Android yet; set MIDI Port to 5-Pin";

/// Key of the rows in the project's app settings.
pub const SETTINGS_KEY: &str = "midi";

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// The follower's transport: commands straight to the engine, the tempo to the panel.
pub struct UiTransport {
    sender: SharedSender,
    ui: MpscSender<FromMidi>,
}

impl TransportSink for UiTransport {
    fn command(&mut self, cmd: Command) -> bool {
        self.sender.send(cmd)
    }

    fn tempo(&mut self, bpm: f64) -> bool {
        self.ui.send(FromMidi::Tempo(bpm)).is_ok()
    }

    fn position(&self) -> Option<(f64, f64)> {
        let t = self.sender.status().transport();
        (t.playing && !t.count_in).then_some((t.tick, t.length))
    }

    fn bpm(&self) -> f64 {
        self.sender.status().transport().bpm
    }
}

/// A port source whose callbacks also go to the panel.
pub struct UiTap<P> {
    inner: P,
    ui: MpscSender<FromMidi>,
}

impl<P: PortSource> PortSource for UiTap<P> {
    type Connection = P::Connection;

    fn ports(&mut self) -> Result<Vec<String>, String> {
        self.inner.ports()
    }

    fn connect(&mut self, port: &str, mut callback: Callback) -> Result<Self::Connection, String> {
        let ui = self.ui.clone();
        self.inner.connect(
            port,
            Box::new(move |t, bytes| {
                let kept: Vec<u8> = bytes.iter().copied().filter(|&b| b < 0xF8).collect();
                if !kept.is_empty() {
                    let _ = ui.send(FromMidi::Bytes(kept));
                }
                callback(t, bytes);
            }),
        )
    }

    fn wait(&mut self, interval: std::time::Duration) {
        self.inner.wait(interval)
    }
}

/// The running MIDI side the panel adjusts.
pub struct MidiLink {
    midi_in: Option<Arc<Mutex<MidiIn<UiTransport>>>>,
    clock: Option<Arc<ClockShared>>,
    out: Option<MidiOut>,
    rx: Receiver<FromMidi>,
    pub settings: MidiSettings,
    /// Notes to pads, for aftertouch on the pad a note holds.
    pub map: MidiMap,
    /// What opened and what did not, for MIDI Config.
    pub notes: Vec<String>,
}

impl MidiLink {
    /// Nothing open; `tx` feeds the panel (tests send through it).
    pub fn idle(settings: MidiSettings) -> (MidiLink, MpscSender<FromMidi>) {
        let (tx, rx) = mpsc::channel();
        (
            MidiLink {
                midi_in: None,
                clock: None,
                out: None,
                rx,
                settings,
                map: MidiMap::default(),
                notes: Vec::new(),
            },
            tx,
        )
    }

    /// Opens what the settings ask for: the input (`in_spec`, or the app's own port when
    /// MIDI Port is USB) through `MidiIn`, and the output (`out_spec`, or the own port) with
    /// the clock feed. The input comes back for the panel's MIDI readout.
    pub fn start(
        settings: MidiSettings,
        in_spec: Option<&str>,
        out_spec: Option<&str>,
        map: MidiMap,
        sender: Option<mpc_audio::Sender>,
        clock: Option<ClockFeed>,
    ) -> (MidiLink, Option<MidiInput>) {
        let (mut link, tx) = MidiLink::idle(settings);
        link.map = map.clone();
        let mut opened = None;
        let usb = settings.port == MidiPort::Usb;
        link.clock = clock.as_ref().map(|f| f.shared.clone());
        let sink: Option<Result<MidirSink, String>> = match (usb, out_spec) {
            #[cfg(all(unix, not(target_os = "android")))]
            (true, _) => Some(MidirSink::virtual_port(VIRTUAL_PORT)),
            #[cfg(not(all(unix, not(target_os = "android"))))]
            (true, None) => Some(Err(NO_OWN_PORT.into())),
            (_, Some(spec)) => Some(MidirSink::connect(spec)),
            _ => None,
        };
        match sink {
            Some(Ok(s)) => match MidiOut::spawn(Box::new(s), clock) {
                Ok(out) => {
                    link.notes.push("MIDI out open".into());
                    link.out = Some(out);
                }
                Err(e) => link.notes.push(format!("MIDI out: {e}")),
            },
            Some(Err(e)) => link.notes.push(format!("MIDI out: {e}")),
            None => link.notes.push(if crate::host::DESKTOP {
                "MIDI out off (--midi-out <port>)".into()
            } else {
                "MIDI out off".into()
            }),
        }
        if let Some(sender) = sender {
            let shared = SharedSender::new(sender);
            let transport = UiTransport {
                sender: shared.clone(),
                ui: tx.clone(),
            };
            let mut mi = MidiIn::new(settings, transport);
            mi.set_thru(link.out.as_ref().and_then(MidiOut::sender));
            let mi = Arc::new(Mutex::new(mi));
            let spec = if usb { Some(VIRTUAL_PORT) } else { in_spec };
            if let Some(spec) = spec {
                let (tee, ui) = (mi.clone(), tx.clone());
                let input = if usb {
                    open_virtual(spec, tee, ui, map, shared)
                } else {
                    Some(MidiInput::spawn(
                        spec,
                        move || {
                            mpc_audio::midi::MidirSource::new().map(|s| UiTap {
                                inner: mpc_audio::TeeSource::new(s, tee),
                                ui,
                            })
                        },
                        map,
                        shared,
                        POLL_INTERVAL,
                    ))
                };
                opened = input;
            }
            link.midi_in = Some(mi);
        }
        link.apply(settings);
        (link, opened)
    }

    #[cfg(test)]
    pub fn set_out(&mut self, out: MidiOut) {
        self.out = Some(out);
    }

    /// The driver side wired to `sender`, with Thru going to the output set by `set_out`.
    #[cfg(test)]
    pub fn listen(&mut self, sender: mpc_audio::Sender, ui: MpscSender<FromMidi>) {
        let transport = UiTransport {
            sender: SharedSender::new(sender),
            ui,
        };
        let mut mi = MidiIn::new(self.settings, transport);
        mi.set_thru(self.out.as_ref().and_then(MidiOut::sender));
        self.midi_in = Some(Arc::new(Mutex::new(mi)));
    }

    /// One driver callback's bytes, as the input thread would hand them over.
    #[cfg(test)]
    pub fn receive(&self, bytes: &[u8]) {
        if let Some(mi) = &self.midi_in {
            let mut keep = Vec::new();
            lock(mi).receive(0, bytes, &mut keep);
        }
    }

    /// A row changed in MIDI Config.
    pub fn apply(&mut self, settings: MidiSettings) {
        self.settings = settings;
        if let Some(mi) = &self.midi_in {
            lock(mi).set_settings(settings);
        }
        if let Some(c) = &self.clock {
            c.set_enabled(settings.sync_out.clock());
            c.set_mtc(settings.sync_out.mtc());
            let sends = settings.pad_out != mpc_core::midi_sync::PadMidiOut::Never;
            c.set_pad_notes(sends.then(|| self.pad_notes()));
            for pad in 0..mpc_core::PAD_COUNT {
                c.set_pad_note(pad, self.map.notes.notes_for(pad as u8).next());
            }
        }
    }

    /// The engine's clock, for sequenced pad notes and MIDI clock (tests wire their own).
    #[cfg(test)]
    pub fn set_clock(&mut self, clock: Arc<ClockShared>) {
        self.clock = Some(clock);
        self.apply(self.settings);
    }

    /// Lets time code in notice a master that stopped sending.
    pub fn poll(&self) {
        if let Some(mi) = &self.midi_in {
            lock(mi).poll(std::time::Instant::now());
        }
    }

    /// The next message from the driver thread, if any.
    pub fn next(&mut self) -> Option<FromMidi> {
        self.rx.try_recv().ok()
    }

    /// Following an external clock or time code now.
    pub fn following(&self) -> bool {
        self.midi_in
            .as_ref()
            .is_some_and(|mi| lock(mi).report().following)
    }

    /// A pad played on the panel, for Pad MIDI Out (sequenced notes go out from the engine).
    pub fn pad_hit(&self, note: u8, velocity: u8, has_sample: bool) {
        if let Some(out) = &self.out {
            out.pad_hit(self.pad_notes(), note, velocity, has_sample);
        }
    }

    pub fn pad_release(&self, note: u8, has_sample: bool) {
        if let Some(out) = &self.out {
            out.pad_release(self.pad_notes(), note, has_sample);
        }
    }

    fn pad_notes(&self) -> PadNotes {
        PadNotes {
            channel: self.settings.out_channel,
            mode: self.settings.pad_out,
        }
    }
}

#[cfg(all(unix, not(target_os = "android")))]
fn open_virtual(
    spec: &str,
    tee: Arc<Mutex<MidiIn<UiTransport>>>,
    ui: MpscSender<FromMidi>,
    map: MidiMap,
    shared: SharedSender,
) -> Option<MidiInput> {
    Some(MidiInput::spawn(
        spec,
        move || {
            Ok(UiTap {
                inner: mpc_audio::TeeSource::new(mpc_audio::VirtualSource::new(VIRTUAL_PORT), tee),
                ui,
            })
        },
        map,
        shared,
        POLL_INTERVAL,
    ))
}

#[cfg(not(all(unix, not(target_os = "android"))))]
fn open_virtual(
    _spec: &str,
    _tee: Arc<Mutex<MidiIn<UiTransport>>>,
    _ui: MpscSender<FromMidi>,
    _map: MidiMap,
    _shared: SharedSender,
) -> Option<MidiInput> {
    None
}
