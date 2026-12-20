//! The practice project lessons run on: a fresh copy of the bundled kit in a folder of its
//! own, set up for the lesson. The user's project, its kit and its undo history wait in memory
//! untouched and come back when the lesson ends, with the state of their screens.

use std::path::{Path, PathBuf};

use mpc_core::project::{NoteEvent, Project};
use mpc_core::sample_edit::PadPatch;
use mpc_core::timing::PPQ;
use mpc_core::{Kit, Sample};

use super::super::EngineModel;
use super::super::screen::{ScreenId, UiState};
use super::lessons::Setup;
use crate::session::Session;
use crate::transport::Deck;

/// The practice project's folder name, inside the practice folder.
pub const NAME: &str = "Practice";
/// The practice folder's own name; only a folder with this name is ever cleared.
pub const FOLDER: &str = "practice";

/// The user's project while a lesson runs.
pub struct Stash {
    session: Session,
    kit: Kit,
    deck: Deck,
    screen: ScreenId,
    back: ScreenId,
    sel: usize,
    bank: usize,
    ui: UiState,
    mute_mode: bool,
    note_repeat: bool,
}

/// `ui` in place of the screens' state, keeping the lesson's own, whether touch was seen and
/// this computer's settings; the old state is handed back.
fn swap_ui(m: &mut EngineModel, mut ui: UiState) -> UiState {
    ui.learn = std::mem::take(&mut m.ui.learn);
    ui.big.touch = m.ui.big.touch;
    ui.touch_fell_back = m.ui.touch_fell_back;
    let old = std::mem::replace(&mut m.ui, ui);
    super::super::machine_sync::restore(m);
    old
}

/// Where practice projects go: the folder given, or one under the system's temp folder.
pub fn root(given: Option<&Path>) -> PathBuf {
    given.map_or_else(
        || {
            std::env::temp_dir()
                .join(format!("mpc-rs-{}", std::process::id()))
                .join(FOLDER)
        },
        Path::to_path_buf,
    )
}

/// Clears the practice folder (it holds nothing but practice projects).
fn clear(root: &Path) {
    if root.file_name().is_some_and(|n| n == FOLDER) && root.is_dir() {
        let _ = std::fs::remove_dir_all(root);
    }
}

fn shape(p: &mut Project, setup: Setup) {
    p.name = NAME.into();
    p.bpm = 100.0;
    p.count_in = false;
    if setup == Setup::Blank {
        for q in &mut p.sequences {
            q.events.clear();
            q.bars = 1;
        }
    }
    if setup == Setup::Messy {
        for q in &mut p.sequences {
            q.events.clear();
            q.bars = 1;
        }
        let q = &mut p.sequences[0];
        let late = PPQ / 10;
        for beat in [0, 2] {
            q.events
                .push(NoteEvent::new(beat * PPQ + late, 0, 110, PPQ / 4));
        }
        for beat in [1, 3] {
            q.events.push(NoteEvent::new(beat * PPQ, 1, 105, PPQ / 4));
        }
        for half in 0..8 {
            q.events
                .push(NoteEvent::new(half * PPQ / 2 + 7, 2, 90, PPQ / 8));
        }
        q.events.sort_by_key(|e| e.tick);
    }
    let bank_b = [
        ("clap", 5.0),
        ("hihat", -5.0),
        ("snare", 7.0),
        ("kick", -3.0),
    ];
    for (i, (id, semi)) in bank_b.into_iter().enumerate() {
        let pad = &mut p.pads[16 + i];
        pad.sample = Some(id.into());
        pad.params.semi = semi;
    }
    if matches!(setup, Setup::Take | Setup::Riff) {
        p.pads[12].sample = None;
    }
    p.song = if setup == Setup::Song {
        vec![0, 1]
    } else {
        Vec::new()
    };
}

/// A short plucked melody, mono at 48 kHz.
pub fn riff() -> Sample {
    let rate = 48_000.0;
    let notes = [220.0, 261.63, 329.63, 392.0, 329.63, 261.63, 293.66, 196.0];
    let step = 0.25;
    let len = (notes.len() as f64 * step * rate) as usize;
    let mut out = vec![0.0f32; len + 12_000];
    for (i, f) in notes.iter().enumerate() {
        let start = (i as f64 * step * rate) as usize;
        for n in 0..(0.45 * rate) as usize {
            let t = n as f64 / rate;
            let env = (-t * 7.0).exp() * (t * 400.0).min(1.0);
            let w = 2.0 * std::f64::consts::PI * f * t;
            let v = env * (w.sin() + 0.35 * (2.0 * w).sin() + 0.15 * (3.0 * w).sin());
            out[start + n] += (0.5 * v) as f32;
        }
    }
    Sample::mono(48_000, out)
}

/// A fresh practice project for `setup` in place of whatever is open; the user's project is
/// kept aside the first time.
pub fn open(m: &mut EngineModel, setup: Setup) -> Result<(), String> {
    let root = root(m.ui.learn.practice.as_deref());
    let keep_user = m.ui.learn.stash.is_none();
    clear(&root);
    let dir = root.join(NAME);
    let (mut session, kit) = Session::open(&dir).map_err(|e| e.to_string())?;
    shape(&mut session.project, setup);
    session.fx.knob_fx.on = false;
    session.fx.knob_fx.pads = [false; mpc_core::PAD_COUNT];
    if !m.session.read_only {
        session.save()?;
    }
    let screen = if matches!(m.screen, ScreenId::Lessons | ScreenId::Menu) {
        m.back
    } else {
        m.screen
    };
    let (back, sel, bank) = (m.back, m.sel, m.bank);
    let (old, old_kit, old_deck) = m.install(session, kit, Deck::default());
    let old_ui = swap_ui(m, UiState::default());
    let (mute_mode, note_repeat) = (m.mute_mode, m.note_repeat);
    m.mute_mode = false;
    if m.note_repeat {
        m.set_note_repeat(false);
    }
    if keep_user {
        m.ui.learn.stash = Some(Box::new(Stash {
            session: old,
            kit: old_kit,
            deck: old_deck,
            screen,
            back,
            sel,
            bank,
            ui: old_ui,
            mute_mode,
            note_repeat,
        }));
    }
    m.kit_from_project();
    if setup == Setup::Riff {
        let patch = PadPatch {
            defaults: true,
            ..PadPatch::default()
        };
        super::super::sample::put_sample(m, 12, riff(), "melody", &patch)?;
        m.deck = Deck::default();
        let _ = m.session.save();
    }
    m.session.dirty = false;
    m.flush();
    m.set_screen(ScreenId::Sample);
    m.ui.sample.page = 0;
    m.ui.sample.sel = (0, false);
    Ok(())
}

/// The user's project back, as it was: nothing of the lesson is kept in it.
pub fn close(m: &mut EngineModel) {
    let Some(s) = m.ui.learn.stash.take().map(|s| *s) else {
        return;
    };
    if m.session.dirty && !m.session.read_only {
        let _ = m.session.save();
    }
    m.install(s.session, s.kit, s.deck);
    m.kit_from_project();
    m.flush();
    swap_ui(m, s.ui);
    m.mute_mode = s.mute_mode;
    if s.note_repeat != m.note_repeat {
        m.set_note_repeat(s.note_repeat);
    }
    m.set_screen(s.back);
    m.set_screen(s.screen);
    m.sel = s.sel;
    m.bank = s.bank;
}

/// Saves the user's project waiting behind a lesson, when it has changes not yet saved.
pub fn save_waiting(m: &mut EngineModel) {
    if let Some(s) = m.ui.learn.stash.as_mut()
        && s.session.dirty
        && s.session.dir.is_some()
        && !s.session.read_only
    {
        let _ = s.session.save();
    }
}

pub fn active(m: &EngineModel) -> bool {
    m.ui.learn.stash.is_some()
}
