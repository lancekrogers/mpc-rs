//! The real MIDI backend against a virtual port held by a child process; no hardware.
//! Ignored by default because it talks to the system MIDI service:
//! `cargo test -p mpc-audio --test midi_virtual -- --ignored`.
//! One test only: CoreMIDI delivers port changes to the thread that made the process's
//! first MIDI client, so no other test here may make one first.
#![cfg(unix)]

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use midir::os::unix::VirtualOutput;
use mpc_audio::midi::{MidiInput, MidirSource, PadSink};
use mpc_core::midi::MidiMap;

#[derive(Clone, Default)]
struct Record(Arc<Mutex<Vec<(u8, u8, u64)>>>);

impl PadSink for Record {
    fn hit(&mut self, pad: u8, velocity: u8, time_us: u64) -> bool {
        self.0.lock().unwrap().push((pad, velocity, time_us));
        true
    }
    fn release(&mut self, _pad: u8, _time_us: u64) -> bool {
        true
    }
}

fn wait_for(what: &str, f: impl Fn() -> bool) {
    let start = Instant::now();
    while !f() {
        assert!(
            start.elapsed() < Duration::from_secs(10),
            "timed out: {what}"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
}

const HOLD: &str = "MPC_RS_MIDI_HOLD";

/// Run by the test below in a child process: holds a virtual port and plays notes
/// 36-51 in turn, one every 20 ms.
#[test]
#[ignore]
fn hold_a_virtual_port() {
    let Ok(name) = std::env::var(HOLD) else {
        return;
    };
    let mut out = midir::MidiOutput::new("mpc-rs-test")
        .unwrap()
        .create_virtual(&name)
        .unwrap();
    for i in 0..1_500u32 {
        let note = 36 + (i % 16) as u8;
        let _ = out.send(&[0x90, note, 100]);
        let _ = out.send(&[0x80, note, 0]);
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// Hits arrive in the order they were played, with timestamps that never go back.
fn check_order(hits: &[(u8, u8, u64)]) {
    for w in hits.windows(2) {
        assert_eq!(w[1].0, (w[0].0 + 1) % 16, "{hits:?}");
        assert!(w[1].2 >= w[0].2, "{hits:?}");
    }
}

fn holder(name: &str) -> std::process::Child {
    std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--ignored", "--exact", "hold_a_virtual_port", "--quiet"])
        .env(HOLD, name)
        .stdout(std::process::Stdio::null())
        .spawn()
        .unwrap()
}

#[test]
#[ignore]
fn a_port_from_another_process_comes_goes_and_comes_back() {
    let name = format!("mpc-rs other process {}", std::process::id());
    let rec = Record::default();
    let input = MidiInput::spawn(
        &name,
        MidirSource::new,
        MidiMap::default(),
        rec.clone(),
        Duration::from_millis(100),
    );
    let status = input.status().clone();
    std::thread::sleep(Duration::from_millis(300));
    assert!(!status.is_connected());
    let mut child = holder(&name);
    wait_for("late plug", || status.is_connected());
    wait_for("hits", || rec.0.lock().unwrap().len() >= 20);
    child.kill().unwrap();
    child.wait().unwrap();
    wait_for("unplug", || !status.is_connected());
    let first = std::mem::take(&mut *rec.0.lock().unwrap());
    check_order(&first);
    let mut child = holder(&name);
    wait_for("replug", || status.is_connected());
    wait_for("hits after replug", || rec.0.lock().unwrap().len() >= 20);
    child.kill().unwrap();
    child.wait().unwrap();
    check_order(&rec.0.lock().unwrap());
    eprintln!("{:?}", status.snapshot());
}
