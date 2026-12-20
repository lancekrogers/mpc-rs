use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use mpc_core::midi::{Channel, MidiMap};

use super::*;

#[derive(Default)]
struct Bus {
    ports: Vec<String>,
    open: Vec<(String, Callback)>,
    refuse: bool,
    list_error: bool,
    connects: usize,
}

#[derive(Clone, Default)]
struct Fake(Arc<Mutex<Bus>>);

struct FakeConn {
    bus: Fake,
    port: String,
}

impl Drop for FakeConn {
    fn drop(&mut self) {
        lock(&self.bus.0).open.retain(|(p, _)| p != &self.port);
    }
}

impl Fake {
    fn with(ports: &[&str]) -> Fake {
        let f = Fake::default();
        f.set_ports(ports);
        f
    }

    fn set_ports(&self, ports: &[&str]) {
        lock(&self.0).ports = ports.iter().map(|s| s.to_string()).collect();
    }

    /// What a driver thread does: call the port's callback, if it is open.
    fn send(&self, port: &str, t: u64, bytes: &[u8]) -> bool {
        let mut bus = lock(&self.0);
        match bus.open.iter_mut().find(|(p, _)| p == port) {
            Some((_, cb)) => {
                cb(t, bytes);
                true
            }
            None => false,
        }
    }

    fn open_ports(&self) -> Vec<String> {
        lock(&self.0).open.iter().map(|(p, _)| p.clone()).collect()
    }
}

impl PortSource for Fake {
    type Connection = FakeConn;

    fn ports(&mut self) -> Result<Vec<String>, String> {
        let bus = lock(&self.0);
        if bus.list_error {
            return Err("no MIDI service".into());
        }
        Ok(bus.ports.clone())
    }

    fn connect(&mut self, port: &str, callback: Callback) -> Result<FakeConn, String> {
        let mut bus = lock(&self.0);
        if bus.refuse {
            return Err("busy".into());
        }
        bus.connects += 1;
        bus.open.push((port.to_string(), callback));
        Ok(FakeConn {
            bus: self.clone(),
            port: port.to_string(),
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Got {
    Hit(u8, u8, u64),
    Release(u8, u64),
}

#[derive(Clone, Default)]
struct Record {
    got: Arc<Mutex<Vec<Got>>>,
    full: bool,
}

impl Record {
    fn take(&self) -> Vec<Got> {
        std::mem::take(&mut *lock(&self.got))
    }
}

impl PadSink for Record {
    fn hit(&mut self, pad: u8, velocity: u8, time_us: u64) -> bool {
        lock(&self.got).push(Got::Hit(pad, velocity, time_us));
        !self.full
    }
    fn release(&mut self, pad: u8, time_us: u64) -> bool {
        lock(&self.got).push(Got::Release(pad, time_us));
        !self.full
    }
}

const PADS: &str = "Pad Controller MIDI 1";

fn watcher(fake: &Fake, spec: &str, map: MidiMap) -> (Watcher<Fake, Record>, Record) {
    let rec = Record::default();
    let w = Watcher::new(
        spec,
        fake.clone(),
        map,
        rec.clone(),
        Arc::new(MidiStatus::default()),
    );
    (w, rec)
}

fn names(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| s.to_string()).collect()
}

#[test]
fn port_names_win_over_indexes() {
    let ports = names(&["Keys:Keys MIDI 1 20:0", "1", "Pads:Pads MIDI 1 24:0"]);
    assert_eq!(resolve_port("1", &ports), Resolve::Found(1));
    assert_eq!(resolve_port("2", &ports), Resolve::Found(2));
    assert_eq!(resolve_port("pads midi 1", &ports), Resolve::Found(2));
    assert_eq!(
        resolve_port("Keys:Keys MIDI 1 20:0", &ports),
        Resolve::Found(0)
    );
    assert_eq!(resolve_port("9", &ports), Resolve::Missing);
    assert_eq!(resolve_port("drums", &ports), Resolve::Missing);
    assert_eq!(resolve_port("", &ports), Resolve::Missing);
    assert_eq!(
        resolve_port("MIDI 1", &ports),
        Resolve::Ambiguous(vec![ports[0].clone(), ports[2].clone()])
    );
    let replugged = names(&["Pads:Pads MIDI 1 28:0"]);
    assert_eq!(resolve_port("Pads MIDI 1", &replugged), Resolve::Found(0));
}

#[test]
fn connects_when_the_port_appears_and_delivers_hits_in_order_with_timestamps() {
    let fake = Fake::with(&["Other"]);
    let (mut w, rec) = watcher(&fake, PADS, MidiMap::default());
    w.poll();
    assert_eq!(w.connected(), None);
    assert!(!w.status.snapshot().connected);
    fake.set_ports(&["Other", PADS]);
    w.poll();
    assert_eq!(w.connected(), Some(PADS));
    w.poll();
    assert_eq!(lock(&fake.0).connects, 1, "an open port is not reopened");

    assert!(fake.send(PADS, 1_000, &[0x99, 36, 100]));
    assert!(fake.send(PADS, 1_250, &[38, 64, 36, 0]));
    assert!(fake.send(PADS, 1_500, &[0x89, 38, 0, 0x99, 60, 90]));
    assert_eq!(
        rec.take(),
        vec![
            Got::Hit(0, 100, 1_000),
            Got::Hit(2, 64, 1_250),
            Got::Release(0, 1_250),
            Got::Release(2, 1_500),
        ]
    );
    let s = w.status.snapshot();
    assert!(s.connected && s.port == PADS, "{s:?}");
    assert_eq!((s.hits, s.releases, s.unmapped, s.connects), (2, 2, 1, 1));
    assert_eq!(
        s.last,
        Some(LastNote {
            note: 60,
            velocity: 90,
            pad: None
        })
    );
    assert_eq!(s.last_time_us, 1_500);
}

#[test]
fn a_port_that_leaves_releases_held_pads_and_reconnects_when_it_returns() {
    let fake = Fake::with(&[PADS]);
    let (mut w, rec) = watcher(&fake, PADS, MidiMap::default());
    w.poll();
    fake.send(PADS, 10, &[0x90, 36, 100, 37, 90, 0x90, 37]);
    assert_eq!(rec.take(), vec![Got::Hit(0, 100, 10), Got::Hit(1, 90, 10)]);

    fake.set_ports(&[]);
    w.poll();
    assert_eq!(w.connected(), None);
    assert!(fake.open_ports().is_empty(), "the connection was closed");
    let mut lifted = rec.take();
    lifted.sort_by_key(|g| format!("{g:?}"));
    assert_eq!(lifted, vec![Got::Release(0, 10), Got::Release(1, 10)]);
    let s = w.status.snapshot();
    assert!(
        !s.connected && s.disconnects == 1 && s.note.contains("gone"),
        "{s:?}"
    );
    w.poll();
    assert_eq!(lock(&fake.0).connects, 1);

    fake.set_ports(&[PADS]);
    w.poll();
    assert_eq!(w.connected(), Some(PADS));
    fake.send(PADS, 5, &[50, 0x90, 37, 0]);
    assert_eq!(
        rec.take(),
        vec![],
        "no running status or held note survives"
    );
    fake.send(PADS, 6, &[0x90, 37, 70]);
    assert_eq!(rec.take(), vec![Got::Hit(1, 70, 6)]);
    let s = w.status.snapshot();
    assert_eq!((s.connects, s.disconnects), (2, 1));
}

#[test]
fn a_replugged_port_with_a_new_suffix_is_found_by_its_name() {
    let fake = Fake::with(&["Pads:Pads MIDI 1 24:0"]);
    let (mut w, rec) = watcher(&fake, "Pads MIDI 1", MidiMap::default());
    w.poll();
    assert_eq!(w.connected(), Some("Pads:Pads MIDI 1 24:0"));
    fake.set_ports(&["Pads:Pads MIDI 1 28:0"]);
    w.poll();
    assert_eq!(w.connected(), Some("Pads:Pads MIDI 1 28:0"));
    assert_eq!(w.status.snapshot().disconnects, 1);
    fake.send("Pads:Pads MIDI 1 28:0", 3, &[0x90, 51, 127]);
    assert_eq!(rec.take(), vec![Got::Hit(15, 127, 3)]);
}

#[test]
fn an_index_is_bound_to_the_port_it_opened() {
    assert_eq!(stable_name("Pads:Pads MIDI 1 24:0"), "Pads:Pads MIDI 1");
    assert_eq!(stable_name("Pad Controller"), "Pad Controller");
    assert_eq!(stable_name("Pads 1:x"), "Pads 1:x");
    assert_eq!(stable_name(" 1:2"), " 1:2");

    let fake = Fake::with(&["Pads:Pads MIDI 1 24:0", "Keys:Keys MIDI 1 20:0"]);
    let (mut w, rec) = watcher(&fake, "0", MidiMap::default());
    w.poll();
    assert_eq!(w.connected(), Some("Pads:Pads MIDI 1 24:0"));
    fake.set_ports(&["Keys:Keys MIDI 1 20:0"]);
    w.poll();
    assert_eq!(w.connected(), None, "another port at index 0 is not opened");
    w.poll();
    assert_eq!(lock(&fake.0).connects, 1);
    fake.set_ports(&["Keys:Keys MIDI 1 20:0", "Pads:Pads MIDI 1 28:0"]);
    w.poll();
    assert_eq!(w.connected(), Some("Pads:Pads MIDI 1 28:0"));
    fake.send("Pads:Pads MIDI 1 28:0", 1, &[0x90, 36, 1]);
    assert_eq!(rec.take(), vec![Got::Hit(0, 1, 1)]);
}

#[test]
fn errors_are_noted_and_retried() {
    let fake = Fake::with(&[PADS]);
    lock(&fake.0).refuse = true;
    let (mut w, _rec) = watcher(&fake, PADS, MidiMap::default());
    w.poll();
    assert_eq!(w.connected(), None);
    assert!(w.status.snapshot().note.contains("busy"));
    lock(&fake.0).refuse = false;
    lock(&fake.0).list_error = true;
    w.poll();
    assert!(w.status.snapshot().note.contains("no MIDI service"));
    lock(&fake.0).list_error = false;
    w.poll();
    assert_eq!(w.connected(), Some(PADS));

    let amb = Fake::with(&["Pads A", "Pads B"]);
    let (mut w, _) = watcher(&amb, "pads", MidiMap::default());
    w.poll();
    assert_eq!(w.connected(), None);
    assert!(w.status.snapshot().note.contains("Pads A, Pads B"));
}

#[test]
fn the_map_channel_cc_clock_and_drops_reach_the_status() {
    let fake = Fake::with(&[PADS]);
    let map = MidiMap {
        channel: Channel::Only(9),
        bank: 1,
        full_level: true,
        ..MidiMap::default()
    };
    let (mut w, rec) = watcher(&fake, PADS, map);
    w.poll();
    fake.send(PADS, 1, &[0x90, 36, 10, 0x99, 36, 10, 0xB9, 74, 33]);
    fake.send(PADS, 2, &[0xF8, 0xF8, 0xFA, 0xFC, 0xA9, 36, 5, 0xD9, 7]);
    assert_eq!(rec.take(), vec![Got::Hit(16, 127, 1)]);
    let s = w.status.snapshot();
    assert_eq!(s.last_cc, Some((74, 33)));
    assert_eq!((s.cc, s.clock, s.transport, s.aftertouch), (1, 2, 2, 2));
    assert_eq!((s.unmapped, s.hits, s.messages), (1, 1, 9));

    let fake = Fake::with(&[PADS]);
    let rec = Record {
        full: true,
        ..Record::default()
    };
    let mut w = Watcher::new(
        PADS,
        fake.clone(),
        MidiMap::default(),
        rec,
        Arc::new(MidiStatus::default()),
    );
    w.poll();
    fake.send(PADS, 1, &[0x90, 36, 10, 36, 0]);
    let s = w.status.snapshot();
    assert_eq!((s.hits, s.releases, s.dropped), (0, 0, 2));
}

fn wait_for(what: &str, mut f: impl FnMut() -> bool) {
    let start = Instant::now();
    while !f() {
        assert!(
            start.elapsed() < Duration::from_secs(5),
            "timed out: {what}"
        );
        std::thread::sleep(Duration::from_millis(2));
    }
}

#[test]
fn the_watcher_thread_follows_the_port_and_stops_when_dropped() {
    let fake = Fake::with(&[]);
    let rec = Record::default();
    let make = {
        let f = fake.clone();
        move || Ok(f)
    };
    let input = MidiInput::spawn(
        PADS,
        make,
        MidiMap::default(),
        rec.clone(),
        Duration::from_millis(5),
    );
    let status = input.status().clone();
    fake.set_ports(&[PADS]);
    wait_for("connect", || status.is_connected());
    fake.send(PADS, 7, &[0x90, 40, 99]);
    assert_eq!(rec.take(), vec![Got::Hit(4, 99, 7)]);
    fake.set_ports(&[]);
    wait_for("disconnect", || !status.is_connected());
    assert_eq!(rec.take(), vec![Got::Release(4, 7)]);
    fake.set_ports(&[PADS]);
    wait_for("reconnect", || status.snapshot().connects == 2);
    drop(input);
    assert!(fake.open_ports().is_empty());

    let failed = MidiInput::spawn::<Fake, _, _>(
        PADS,
        || Err("no MIDI on this system".into()),
        MidiMap::default(),
        Record::default(),
        Duration::from_millis(5),
    );
    let st = failed.status().clone();
    wait_for("error noted", || st.snapshot().note.contains("no MIDI"));
}

#[test]
fn midi_hits_sound_through_the_engine_without_a_ui_frame() {
    use mpc_core::{Kit, PadParams, Player, Sample};
    let mut kit = Kit {
        samples: vec![Arc::new(Sample::mono(48_000, vec![0.5; 4_000]))],
        sample_names: vec!["flat".into()],
        ..Kit::default()
    };
    kit.pads[1] = PadParams {
        sample: Some(0),
        ..PadParams::default()
    };
    let (mut ctl, mut null) = crate::NullBackend::new(Player::from_kit(kit, 48_000), 2);
    let sender = ctl.take_sender().expect("one sender");
    assert!(ctl.take_sender().is_none());
    let fake = Fake::with(&[PADS]);
    let mut w = Watcher::new(
        PADS,
        fake.clone(),
        MidiMap::default(),
        sender,
        Arc::new(MidiStatus::default()),
    );
    w.poll();
    assert!(null.pull(256).iter().all(|&x| x == 0.0));
    fake.send(PADS, 1, &[0x90, 37, 127]);
    let out = null.pull(256);
    assert!(out[0] > 0.1, "{}", out[0]);
    assert!(ctl.hit(0, 1), "the UI queue still works beside it");
    fake.send(PADS, 2, &[0x80, 37, 0]);
    null.pull(256);
    assert_eq!(ctl.status().dropped_commands(), 0);
}

#[test]
fn any_controller_is_the_first_thing_plugged_in() {
    let ports = |p: &[&str]| p.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    let quiet = ports(&["Network Session 1", "mpc-rs"]);
    assert_eq!(resolve_port(ANY, &quiet), Resolve::Missing);
    let two = ports(&["Network Session 1", "Pad Controller", "Keys"]);
    assert_eq!(resolve_port(ANY, &two), Resolve::Found(1));
}
