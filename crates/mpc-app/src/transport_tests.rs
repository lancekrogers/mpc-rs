use super::*;
use egui::Modifiers;
use mpc_audio::{Controller, NullBackend};
use mpc_core::Player;

const RATE: u32 = 44_100;
const BEAT: usize = 22_050;

struct Rig {
    deck: Deck,
    s: Session,
    kit: Kit,
    c: Controller,
    nb: NullBackend,
    now: f64,
}

impl Rig {
    fn new(name: &str) -> (Rig, std::path::PathBuf) {
        let dir = std::env::temp_dir().join(format!("mpc-rs-tp-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let (mut s, kit) = Session::open(&dir).unwrap();
        s.project.bpm = 120.0;
        s.project.bpm_mode = BpmMode::Gbl;
        s.project.count_in = false;
        s.project.metronome = Metronome::Off;
        s.project.sequences[0].bars = 1;
        s.project.sequences[0].events.clear();
        let (c, nb) = NullBackend::new(Player::new(kit.clone(), &s.project, RATE), 2);
        let rig = Rig {
            deck: Deck::default(),
            s,
            kit,
            c,
            nb,
            now: 0.0,
        };
        (rig, dir)
    }

    fn t(&self) -> Transport {
        self.c.status().transport()
    }

    fn press(&mut self, c: Control) {
        self.now += 1.0;
        let t = self.t();
        let cmds = self
            .deck
            .control(c, true, self.now, &t, &mut self.s, &self.kit, 0);
        self.send(cmds);
        self.run(256);
    }

    fn pad(&mut self, a: PadAction) {
        let t = self.t();
        let cmds = self.deck.pad(a, &t, &mut self.s);
        self.send(cmds);
    }

    fn send(&mut self, cmds: Vec<Command>) {
        for c in cmds {
            assert!(self.c.send(c));
        }
    }

    fn run(&mut self, frames: usize) {
        for _ in 0..frames.div_ceil(512) {
            self.nb.pull(512);
        }
        let (deck, s) = (&mut self.deck, &mut self.s);
        self.c.drain(|r| deck.recorded(r, s));
        let fresh = self.deck.refresh(&self.s, false);
        self.send(fresh);
        self.c.collect_trash();
    }

    fn engine_notes(&self) -> Vec<(u32, u8)> {
        let d = self.nb.engine().player().seq().sequence(0).unwrap();
        d.notes.iter().map(|n| (n.tick, n.pad)).collect()
    }

    fn project_notes(&self) -> Vec<(u32, u8)> {
        let ev = &self.s.project.sequences[0].events;
        ev.iter().map(|e| (e.tick, e.pad)).collect()
    }
}

fn key(key: Key, modifiers: Modifiers) -> Event {
    Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers,
    }
}

#[test]
fn term_mpc_keys_map_to_the_controls() {
    let shift = Modifiers::SHIFT;
    let ctrl = Modifiers::CTRL;
    let none = Modifiers::NONE;
    let events = vec![
        key(Key::Space, none),
        key(Key::Space, shift),
        key(Key::Period, none),
        key(Key::F10, none),
        key(Key::R, ctrl),
        key(Key::F10, shift),
        key(Key::Z, ctrl),
        key(Key::Y, ctrl),
        key(Key::S, ctrl),
        key(Key::Minus, none),
        key(Key::Equals, none),
        Event::Text("p".into()),
        Event::Text("P".into()),
        Event::Text("T".into()),
        Event::Text("V".into()),
        Event::Text("_".into()),
        Event::Text("+".into()),
        key(Key::Backspace, none),
        Event::Key {
            key: Key::Backspace,
            physical_key: None,
            pressed: false,
            repeat: false,
            modifiers: none,
        },
        key(Key::Z, none),
        Event::Text("z".into()),
    ];
    use Control::*;
    let want = [
        (PlayStop, true),
        (Continue, true),
        (Stop, true),
        (Record, true),
        (Record, true),
        (Recall, true),
        (Undo, true),
        (Redo, true),
        (Save, true),
        (SeqPrev, true),
        (SeqNext, true),
        (Play, true),
        (Continue, true),
        (Metronome, true),
        (CountIn, true),
        (Undo, true),
        (Redo, true),
        (Erase, true),
        (Erase, false),
    ];
    assert_eq!(key_controls(&events), want);
}

#[test]
fn the_banner_tells_armed_count_in_and_recording_apart() {
    let base = Transport::default();
    let armed = Transport {
        armed: true,
        ..base
    };
    let counting = Transport {
        armed: true,
        playing: true,
        count_in: true,
        ..base
    };
    let rec = Transport {
        playing: true,
        recording: true,
        ..base
    };
    let shown: Vec<_> = [None, Some(&base), Some(&armed), Some(&counting), Some(&rec)]
        .into_iter()
        .map(banner)
        .collect();
    assert_eq!(shown[2].0, ARMED);
    assert_eq!(shown[3].0, COUNT_IN);
    assert_eq!(shown[4].0, RECORDING);
    assert!(shown[0].0.contains("no audio"));
    for i in 0..shown.len() {
        for j in i + 1..shown.len() {
            assert_ne!(shown[i].0, shown[j].0);
            assert_ne!(shown[i].1, shown[j].1);
        }
    }
}

#[test]
fn a_take_recorded_through_the_engine_saves_reloads_and_undoes() {
    let (mut r, dir) = Rig::new("take");
    r.press(Control::Record);
    assert!(r.t().armed && !r.t().playing);
    assert_eq!(banner(Some(&r.t())).0, ARMED);
    r.press(Control::PlayStop);
    assert!(r.t().recording);
    r.run(BEAT - 512);
    r.pad(PadAction::Hit {
        pad: 0,
        velocity: 100,
    });
    r.run(BEAT);
    r.pad(PadAction::Release { pad: 0 });
    r.pad(PadAction::Hit {
        pad: 2,
        velocity: 80,
    });
    r.run(256);
    r.pad(PadAction::Release { pad: 2 });
    r.press(Control::Stop);
    assert!(!r.t().playing && !r.t().recording);
    let notes = r.project_notes();
    assert_eq!(notes.len(), 2, "{notes:?}");
    assert_eq!(notes, r.engine_notes());
    assert!((notes[0].0 as i64 - 960).abs() <= 24, "{notes:?}");
    assert!(r.s.dirty);

    r.s.save().unwrap();
    let (again, _) = Session::open(&dir).unwrap();
    assert_eq!(again.project.sequences[0], r.s.project.sequences[0]);

    r.press(Control::Undo);
    assert!(r.project_notes().is_empty());
    assert!(
        r.engine_notes().is_empty(),
        "the engine's copy is undone too"
    );
    r.press(Control::Redo);
    assert_eq!(r.project_notes(), notes);
    assert_eq!(r.engine_notes(), notes);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_second_take_overdubs_and_undo_removes_only_it() {
    let (mut r, dir) = Rig::new("overdub");
    r.press(Control::Record);
    r.press(Control::PlayStop);
    r.pad(PadAction::Hit {
        pad: 0,
        velocity: 100,
    });
    r.run(BEAT * 4 + 1024);
    r.press(Control::Record);
    assert!(r.t().playing && !r.t().recording);
    let first = r.project_notes();
    r.press(Control::Record);
    assert_eq!(banner(Some(&r.t())).0, RECORDING);
    r.pad(PadAction::Hit {
        pad: 1,
        velocity: 100,
    });
    r.run(BEAT);
    r.press(Control::Stop);
    assert_eq!(r.project_notes().len(), first.len() + 1);
    r.press(Control::Undo);
    assert_eq!(r.project_notes(), first);
    assert_eq!(r.engine_notes(), first);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn erase_held_while_playing_removes_the_pad_as_the_playhead_passes() {
    let (mut r, dir) = Rig::new("erase");
    r.s.project.sequences[0].insert(mpc_core::project::NoteEvent::new(960, 3, 100, 240));
    r.s.project.sequences[0].insert(mpc_core::project::NoteEvent::new(960, 4, 100, 240));
    let cmd = r.deck.sequence(0, &r.s);
    r.send(vec![cmd]);
    r.press(Control::PlayStop);
    let t = r.t();
    let cmds = r
        .deck
        .control(Control::Erase, true, 9.0, &t, &mut r.s, &r.kit, 0);
    r.send(cmds);
    r.pad(PadAction::Hit {
        pad: 3,
        velocity: 100,
    });
    r.run(BEAT * 2);
    r.pad(PadAction::Release { pad: 3 });
    let t = r.t();
    let cmds = r
        .deck
        .control(Control::Erase, false, 9.0, &t, &mut r.s, &r.kit, 0);
    r.send(cmds);
    r.run(256);
    assert_eq!(r.project_notes(), [(960, 4)]);
    assert_eq!(r.engine_notes(), [(960, 4)]);

    r.press(Control::Stop);
    let t = r.t();
    let cmds = r
        .deck
        .control(Control::Erase, true, 9.0, &t, &mut r.s, &r.kit, 0);
    assert!(cmds.is_empty());
    assert!(
        r.deck
            .pad(
                PadAction::Hit {
                    pad: 4,
                    velocity: 1
                },
                &t,
                &mut r.s
            )
            .is_empty()
    );
    assert!(r.s.message.contains("while playing"), "{}", r.s.message);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn tempo_metronome_count_in_and_sequence_select_reach_the_engine() {
    let (mut r, dir) = Rig::new("controls");
    r.press(Control::TempoUp);
    assert_eq!(r.s.project.bpm, 121.0);
    assert_eq!(r.t().bpm, 121.0);
    assert_eq!(r.nb.engine().status().warp_misses(), 0);
    r.press(Control::Metronome);
    assert_eq!(r.s.project.metronome, Metronome::On);
    assert_eq!(
        r.nb.engine().player().seq().config().metronome,
        Metronome::On
    );
    r.press(Control::CountIn);
    assert!(r.nb.engine().player().seq().config().count_in);
    r.press(Control::SeqNext);
    assert_eq!(r.t().sequence, 1);
    r.press(Control::SeqPrev);
    r.press(Control::SeqPrev);
    assert_eq!(r.t().sequence, 0);
    r.press(Control::Record);
    r.press(Control::PlayStop);
    assert_eq!(banner(Some(&r.t())).0, COUNT_IN);
    r.press(Control::Stop);
    r.now += 0.1;
    let t = r.t();
    let cmds = r
        .deck
        .control(Control::Stop, true, r.now, &t, &mut r.s, &r.kit, 0);
    assert!(matches!(cmds[..], [Command::Stop, Command::StopAll]));
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn a_held_key_does_its_control_once() {
    let mut held = key(Key::T, Modifiers::SHIFT);
    let first = vec![held.clone(), Event::Text("T".into())];
    if let Event::Key { repeat, .. } = &mut held {
        *repeat = true;
    }
    let again = vec![
        held.clone(),
        Event::Text("T".into()),
        held,
        Event::Text("T".into()),
    ];
    assert_eq!(key_controls(&first), [(Control::Metronome, true)]);
    assert!(key_controls(&again).is_empty());
    let tap = vec![key(Key::T, Modifiers::NONE), Event::Text("t".into())];
    assert_eq!(key_controls(&tap), [(Control::TapTempo, true)]);
}

#[test]
fn tap_tempo_averages_the_taps_and_tempo_stays_in_range() {
    let (mut r, dir) = Rig::new("tap");
    for i in 0..4 {
        r.now = 10.0 + i as f64 * 0.5;
        let t = r.t();
        let cmds = r
            .deck
            .control(Control::TapTempo, true, r.now, &t, &mut r.s, &r.kit, 0);
        r.send(cmds);
    }
    r.run(256);
    assert_eq!(r.s.project.bpm, 120.0);
    r.now = 20.0;
    let t = r.t();
    let cmds = r
        .deck
        .control(Control::TapTempo, true, r.now, &t, &mut r.s, &r.kit, 0);
    assert!(cmds.is_empty(), "taps more than 4 s apart start again");
    let t = r.t();
    let cmds = r
        .deck
        .control(Control::TapTempo, true, 20.3, &t, &mut r.s, &r.kit, 0);
    r.send(cmds);
    r.run(256);
    assert_eq!(r.s.project.bpm, 200.0);
    assert_eq!(r.t().bpm, 200.0);
    r.s.project.bpm = 300.0;
    r.press(Control::TempoUp);
    assert_eq!(r.s.project.bpm, 300.0);
    r.s.project.bpm = 30.0;
    r.press(Control::TempoDown);
    assert_eq!(r.s.project.bpm, 30.0);
    assert_eq!(r.nb.engine().status().warp_misses(), 0);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn a_long_take_keeps_recording_past_the_engines_spare_room() {
    let (mut r, dir) = Rig::new("long");
    r.press(Control::Record);
    r.press(Control::PlayStop);
    for i in 0..1500 {
        r.pad(PadAction::Hit {
            pad: i % 4,
            velocity: 100,
        });
        r.run(40);
    }
    r.press(Control::Stop);
    r.run(256);
    assert_eq!(r.c.status().not_recorded(), 0);
    assert_eq!(r.c.status().lost_events(), 0);
    assert_eq!(r.project_notes().len(), 1500);
    assert_eq!(r.engine_notes(), r.project_notes());
    std::fs::remove_dir_all(&dir).ok();
}
