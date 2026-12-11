//! MIDI clock through the system MIDI service: a child process sends clock and notes from
//! the app's own virtual output port, and this process follows it through the real input
//! backend. No hardware. Ignored by default:
//! `cargo test -p mpc-audio --test midi_virtual_clock -- --ignored`.
//! One test only, as in `midi_virtual.rs` (CoreMIDI's first-client thread).
#![cfg(unix)]

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use mpc_audio::midi::{MidiInput, MidirSource, PadSink};
use mpc_audio::{
    Command, MidiIn, MidiOut, MidirSink, PadNotes, TeeSource, TransportSink, clock_pair,
};
use mpc_core::midi::MidiMap;
use mpc_core::midi_sync::{MidiSettings, PadMidiOut, SyncMode};
use mpc_core::seq::SeqState;

const HOLD: &str = "MPC_RS_CLOCK_HOLD";

#[derive(Clone, Default)]
struct Record(Arc<Mutex<Vec<String>>>);

impl TransportSink for Record {
    fn command(&mut self, cmd: Command) -> bool {
        self.0.lock().unwrap().push(format!("{cmd:?}"));
        true
    }
    fn position(&self) -> Option<(f64, f64)> {
        None
    }
}

#[derive(Clone, Default)]
struct Hits(Arc<Mutex<usize>>);

impl PadSink for Hits {
    fn hit(&mut self, _: u8, _: u8, _: u64) -> bool {
        *self.0.lock().unwrap() += 1;
        true
    }
    fn release(&mut self, _: u8, _: u64) -> bool {
        true
    }
}

/// Run by the test below in a child process: 125 BPM clock from frame-stamped messages,
/// as the engine makes them, with a pad note every beat.
#[test]
#[ignore]
fn send_clock_from_a_virtual_port() {
    let Ok(name) = std::env::var(HOLD) else {
        return;
    };
    let sink = MidirSink::virtual_port(&name).unwrap();
    let (mut clock, feed) = clock_pair(48_000);
    let shared = feed.shared.clone();
    shared.set_enabled(true);
    let out = MidiOut::spawn(Box::new(sink), Some(feed)).unwrap();
    std::thread::sleep(Duration::from_millis(500));
    let start = Instant::now();
    shared.anchor(0, start);
    let mut state = SeqState {
        tick: 0.0,
        playing: false,
        recording: false,
        count_in: false,
        armed: false,
        sequence: 0,
        queued: None,
        bpm: 125.0,
        length: 3840.0,
        note_repeat: false,
        can_recall: false,
    };
    let notes = PadNotes {
        channel: 0,
        mode: PadMidiOut::Always,
    };
    for block in 0..(48_000 * 20 / 256) {
        state.playing = block >= 100;
        clock.block(&state, 256);
        if block % 90 == 0 {
            out.pad_hit(notes, 36, 100, true);
        }
        let due = start + Duration::from_secs_f64((block * 256) as f64 / 48_000.0);
        std::thread::sleep(due.saturating_duration_since(Instant::now()));
    }
}

#[test]
#[ignore]
fn clock_from_another_process_sets_tempo_and_transport() {
    let name = format!("mpc-rs clock {}", std::process::id());
    let rec = Record::default();
    let hits = Hits::default();
    let settings = MidiSettings {
        sync_in: SyncMode::MidiClock,
        ..MidiSettings::default()
    };
    let midi_in = Arc::new(Mutex::new(MidiIn::new(settings, rec.clone())));
    let tee = midi_in.clone();
    let input = MidiInput::spawn(
        &name,
        move || MidirSource::new().map(|s| TeeSource::new(s, tee)),
        MidiMap::default(),
        hits.clone(),
        Duration::from_millis(100),
    );
    let mut child = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "--ignored",
            "--exact",
            "send_clock_from_a_virtual_port",
            "--quiet",
        ])
        .env(HOLD, &name)
        .stdout(std::process::Stdio::null())
        .spawn()
        .unwrap();
    let started = Instant::now();
    while started.elapsed() < Duration::from_secs(8) {
        std::thread::sleep(Duration::from_millis(100));
    }
    let report = midi_in.lock().unwrap().report();
    child.kill().unwrap();
    child.wait().unwrap();
    let cmds = rec.0.lock().unwrap().clone();
    eprintln!(
        "{report:?} {:?} hits {}",
        input.status().snapshot(),
        hits.0.lock().unwrap()
    );
    assert!(
        cmds.contains(&"Play { cont: false }".to_string()),
        "{cmds:?}"
    );
    let bpm = report.bpm.expect("a tempo");
    assert!((bpm - 125.0).abs() < 0.5, "{bpm}");
    assert!(*hits.0.lock().unwrap() >= 3, "pad notes reach the pads");
}
