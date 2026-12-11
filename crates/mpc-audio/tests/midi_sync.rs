use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

use mpc_audio::midi::{Callback, MidiStatus, PadSink, PortSource, Watcher};
use mpc_audio::{
    Command, MidiIn, MidiOut, MidiSink, NullBackend, PadNotes, TeeSource, TransportSink, clock_pair,
};
use mpc_core::midi::MidiMap;
use mpc_core::midi_sync::{MidiSettings, PadMidiOut, ProgramChange, SyncMode};
use mpc_core::{Kit, Player};

type Log = Vec<(Instant, Vec<u8>)>;

#[derive(Clone, Default)]
struct Sent(Arc<Mutex<Log>>);

impl MidiSink for Sent {
    fn send(&mut self, m: &[u8]) -> Result<(), String> {
        self.0.lock().unwrap().push((Instant::now(), m.to_vec()));
        Ok(())
    }
}

#[derive(Clone, Default)]
struct Transport {
    cmds: Arc<Mutex<Vec<String>>>,
    at: Arc<Mutex<Option<(f64, f64)>>>,
}

impl TransportSink for Transport {
    fn command(&mut self, cmd: Command) -> bool {
        self.cmds.lock().unwrap().push(format!("{cmd:?}"));
        true
    }
    fn position(&self) -> Option<(f64, f64)> {
        *self.at.lock().unwrap()
    }
}

impl Transport {
    fn take(&self) -> Vec<String> {
        std::mem::take(&mut *self.cmds.lock().unwrap())
    }
}

#[test]
fn the_engine_stamps_clock_with_the_frames_it_renders() {
    let (mut ctl, mut null) = NullBackend::new(Player::from_kit(Kit::default(), 48_000), 2);
    let (clock, mut feed) = clock_pair(48_000);
    clock.shared().set_enabled(true);
    null.engine_mut().set_clock_out(clock);
    ctl.send(Command::Bpm(120.0));
    let mut out = vec![0.0f32; 700 * 2];
    null.pull_into(&mut out);
    ctl.send(Command::Play { cont: false });
    for _ in 0..20 {
        null.pull_into(&mut out);
    }
    let mut msgs = Vec::new();
    while let Ok(m) = feed.rx.pop() {
        msgs.push((m.frame, m.bytes().to_vec()));
    }
    let start = msgs.iter().position(|(_, m)| m == &[0xFA]).expect("Start");
    let at = msgs[start].0;
    assert_eq!(at % 256, 0, "Start lands on a block boundary");
    assert!(
        (700..700 + 256 + 700).contains(&at),
        "first block after the command: {at}"
    );
    let pulses: Vec<u64> = msgs[start..]
        .iter()
        .filter(|(_, m)| m == &[0xF8])
        .map(|(f, _)| *f)
        .collect();
    assert_eq!(pulses[0], at);
    assert!(pulses.windows(2).all(|w| w[1] - w[0] == 1000), "{pulses:?}");
    assert!(
        msgs[..start].iter().all(|(_, m)| m == &[0xF8]),
        "clock runs before Start"
    );
    assert!(feed.shared.due(at).is_some());

    ctl.send(Command::Stop);
    null.pull_into(&mut out);
    assert!(std::iter::from_fn(|| feed.rx.pop().ok()).any(|m| m.bytes() == [0xFC]));
    feed.shared.set_enabled(false);
    null.pull_into(&mut out);
    assert!(feed.rx.pop().is_err(), "nothing while Sync Out is off");
}

#[test]
fn the_output_thread_sends_clock_on_time_and_notes_at_once() {
    let (clock, feed) = clock_pair(48_000);
    let shared = feed.shared.clone();
    let sent = Sent::default();
    let mut gen_ = clock;
    shared.set_enabled(true);
    let t0 = Instant::now() + Duration::from_millis(50);
    shared.anchor(0, t0);
    let state = mpc_core::seq::SeqState {
        tick: 0.0,
        playing: true,
        recording: false,
        count_in: false,
        armed: false,
        sequence: 0,
        queued: None,
        bpm: 120.0,
        length: 3840.0,
        note_repeat: false,
        can_recall: false,
    };
    for _ in 0..(48_000 / 10 / 256) {
        gen_.block(&state, 256);
    }
    let out = MidiOut::spawn(Box::new(sent.clone()), Some(feed)).unwrap();
    let notes = PadNotes {
        channel: 9,
        mode: PadMidiOut::Empty,
    };
    out.pad_hit(notes, 36, 100, false);
    out.pad_hit(notes, 37, 100, true);
    out.pad_release(notes, 36, false);
    std::thread::sleep(Duration::from_millis(150));
    let stats = out.stats().clone();
    drop(out);
    let got = sent.0.lock().unwrap().clone();
    assert_eq!(
        got[0].1,
        vec![0x99, 36, 100],
        "notes go before the clock is due"
    );
    assert_eq!(got[1].1, vec![0x89, 36, 0]);
    assert!(got[0].0 < t0);
    let clock: Vec<_> = got.iter().filter(|(_, m)| m[0] >= 0xF8).collect();
    assert_eq!(clock[0].1, vec![0xFA]);
    let pulses: Vec<Instant> = clock
        .iter()
        .filter(|(_, m)| m == &[0xF8])
        .map(|(t, _)| *t)
        .collect();
    assert_eq!(pulses.len(), 5, "18 blocks: pulses at 0 to 4000 frames");
    for (k, t) in pulses.iter().enumerate() {
        let due = t0 + Duration::from_micros(k as u64 * 20_833);
        assert!(*t >= due, "pulse {k} early");
        assert!(
            *t - due < Duration::from_millis(20),
            "pulse {k} late by {:?}",
            *t - due
        );
    }
    assert_eq!(stats.errors(), 0);
    assert!(stats.worst_late_us() < 20_000);
}

fn settings() -> MidiSettings {
    MidiSettings {
        sync_in: SyncMode::MidiClock,
        program_change: ProgramChange::Sequence,
        ..MidiSettings::default()
    }
}

#[test]
fn an_external_clock_drives_the_transport() {
    let t = Transport::default();
    let mut m = MidiIn::new(settings(), t.clone());
    let mut keep = Vec::new();
    m.receive(0, &[0xF2, 8, 0], &mut keep);
    m.receive(1, &[0xFA], &mut keep);
    let step = 60_000_000 / (128 * 24);
    for i in 0..48u64 {
        m.receive(10 + i * step, &[0xF8], &mut keep);
    }
    m.receive(10 + 48 * step, &[0xC0, 4], &mut keep);
    m.receive(10 + 48 * step, &[0xC0, 200 & 0x7F], &mut keep);
    m.receive(10 + 49 * step, &[0xFC], &mut keep);
    let cmds = t.take();
    assert_eq!(cmds[0], "Locate { tick: Some(1920.0), delta: None }");
    assert_eq!(cmds[1], "Play { cont: false }");
    assert!(
        cmds[2].starts_with("Bpm(127.99") || cmds[2].starts_with("Bpm(128"),
        "{cmds:?}"
    );
    assert_eq!(
        cmds.iter().filter(|c| c.starts_with("Bpm")).count(),
        1,
        "steady tempo sent once"
    );
    assert!(cmds.contains(&"Select(4)".to_string()));
    assert!(cmds.contains(&"Select(72)".to_string()));
    assert_eq!(cmds.last().unwrap(), "Stop");
    let r = m.report();
    assert_eq!(r.program_changes, 2);
    assert!(!r.following);

    m.set_settings(MidiSettings::default());
    m.receive(0, &[0xFA, 0xF8, 0xC0, 1], &mut keep);
    assert!(t.take().is_empty(), "Sync In and Program Change off");
}

#[test]
fn a_playhead_off_the_master_is_moved_back_once_a_beat() {
    let t = Transport::default();
    let mut m = MidiIn::new(settings(), t.clone());
    let mut keep = Vec::new();
    m.receive(0, &[0xFA], &mut keep);
    let step = 20_833;
    for i in 0..24u64 {
        *t.at.lock().unwrap() = Some((i as f64 * 40.0 + 2.0, 3840.0));
        m.receive(i * step, &[0xF8], &mut keep);
    }
    assert!(
        t.take().iter().all(|c| !c.starts_with("Locate")),
        "2 ticks is within tolerance"
    );
    for i in 24..48u64 {
        *t.at.lock().unwrap() = Some((i as f64 * 40.0 + 100.0, 3840.0));
        m.receive(i * step, &[0xF8], &mut keep);
    }
    let cmds = t.take();
    assert_eq!(
        cmds.iter()
            .filter(|c| c.starts_with("Locate"))
            .collect::<Vec<_>>(),
        vec!["Locate { tick: None, delta: Some(-100.0) }"]
    );
    assert_eq!(m.report().corrections, 1);
    assert!(m.report().following);
}

#[derive(Clone, Default)]
struct Bus(Arc<Mutex<Option<Callback>>>);

impl PortSource for Bus {
    type Connection = ();
    fn ports(&mut self) -> Result<Vec<String>, String> {
        Ok(vec!["Keys".into()])
    }
    fn connect(&mut self, _: &str, cb: Callback) -> Result<(), String> {
        *self.0.lock().unwrap() = Some(cb);
        Ok(())
    }
}

#[derive(Clone, Default)]
struct Hits(Arc<Mutex<Vec<u8>>>);

impl PadSink for Hits {
    fn hit(&mut self, pad: u8, _: u8, _: u64) -> bool {
        self.0.lock().unwrap().push(pad);
        true
    }
    fn release(&mut self, _: u8, _: u64) -> bool {
        true
    }
}

#[test]
fn pad_midi_in_and_thru_wrap_any_port() {
    let t = Transport::default();
    let midi_in = Arc::new(Mutex::new(MidiIn::new(
        MidiSettings {
            thru: true,
            sync_out: SyncMode::MidiClock,
            ..settings()
        },
        t.clone(),
    )));
    let (tx, rx) = mpsc::channel();
    midi_in.lock().unwrap().set_thru(Some(tx));
    let bus = Bus::default();
    let hits = Hits::default();
    let mut w = Watcher::new(
        "Keys",
        TeeSource::new(bus.clone(), midi_in.clone()),
        MidiMap::default(),
        hits.clone(),
        Arc::new(MidiStatus::default()),
    );
    w.poll();
    let send = |b: &[u8]| (bus.0.lock().unwrap().as_mut().unwrap())(0, b);
    send(&[0x90, 36, 100, 0xF8, 37, 90]);
    assert_eq!(
        *hits.0.lock().unwrap(),
        vec![0, 1],
        "running status across a clock byte"
    );
    assert_eq!(
        rx.try_recv().unwrap(),
        vec![0x90, 36, 100, 37, 90],
        "Thru without our own clock"
    );

    let off = MidiSettings {
        pad_in: false,
        ..settings()
    };
    midi_in.lock().unwrap().set_settings(off);
    send(&[0x90, 38, 100, 0xB0, 1, 64]);
    assert_eq!(hits.0.lock().unwrap().len(), 2, "Pad MIDI In Off");
    assert!(rx.try_recv().is_err(), "Thru Off");
}

#[test]
fn pad_midi_out_modes() {
    let on = |mode, has| PadNotes { channel: 0, mode }.sends(has);
    assert!(!on(PadMidiOut::Never, false));
    assert!(on(PadMidiOut::Always, true) && on(PadMidiOut::Always, false));
    assert!(on(PadMidiOut::Empty, false) && !on(PadMidiOut::Empty, true));
}

#[test]
fn a_device_buffer_rendered_in_chunks_is_anchored_once() {
    let (_ctl, mut engine) = mpc_audio::engine_pair(Player::from_kit(Kit::default(), 48_000));
    let (clock, feed) = clock_pair(48_000);
    clock.shared().set_enabled(true);
    engine.set_clock_out(clock);
    engine.set_latency(480);
    let mut scratch = vec![0.0f32; 256 * 2];
    let mut data = vec![0.0f32; 2048 * 2];
    let before = Instant::now();
    mpc_audio::write_converted(&mut engine, &mut scratch, &mut data, 2);
    assert_eq!(feed.shared.anchors(), 1, "eight chunks, one anchor");
    let due = feed.shared.due(0).unwrap();
    let ahead = due.saturating_duration_since(before);
    assert!(
        ahead >= Duration::from_millis(10) && ahead < Duration::from_millis(30),
        "{ahead:?}"
    );
    mpc_audio::write_converted(&mut engine, &mut scratch, &mut data, 2);
    assert_eq!(feed.shared.anchors(), 2);
    let next = feed.shared.due(2048).unwrap();
    assert!(next >= due, "the second buffer starts at frame 2048");
}
