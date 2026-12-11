//! The real MIDI backend against a virtual port this test creates; no hardware.
//! Ignored by default because it talks to the system MIDI service:
//! `cargo test -p mpc-audio --test midi_virtual -- --ignored`.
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

fn virtual_port(name: &str) -> midir::MidiOutputConnection {
    midir::MidiOutput::new("mpc-rs-test")
        .unwrap()
        .create_virtual(name)
        .unwrap()
}

#[test]
#[ignore]
fn a_virtual_port_connects_delivers_and_reconnects() {
    let name = format!("mpc-rs virtual pads {}", std::process::id());
    let mut out = virtual_port(&name);
    let rec = Record::default();
    let input = MidiInput::spawn(
        &name,
        MidirSource::new,
        MidiMap::default(),
        rec.clone(),
        Duration::from_millis(50),
    );
    let status = input.status().clone();
    wait_for("connect", || status.is_connected());
    out.send(&[0x90, 36, 100]).unwrap();
    out.send(&[0x90, 38, 50]).unwrap();
    wait_for("two hits", || rec.0.lock().unwrap().len() == 2);
    {
        let got = rec.0.lock().unwrap();
        assert_eq!((got[0].0, got[0].1), (0, 100));
        assert_eq!((got[1].0, got[1].1), (2, 50));
        assert!(got[1].2 >= got[0].2, "{got:?}");
        eprintln!("hits {got:?}");
    }

    drop(out);
    wait_for("disconnect", || !status.is_connected());
    let mut out = virtual_port(&name);
    wait_for("reconnect", || status.is_connected());
    out.send(&[0x90, 51, 127]).unwrap();
    wait_for("hit after reconnect", || rec.0.lock().unwrap().len() == 3);
    assert_eq!(rec.0.lock().unwrap()[2].0, 15);
    eprintln!("{:?}", status.snapshot());
}
