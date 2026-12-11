//! Song: pads pick a sequence, B3 inserts it after the highlight, B2 removes, the ENCODER and
//! -/+ browse, PLAY plays the song from the top and SHIFT+PLAY from the highlight. B1 opens
//! export: B2 an audio mixdown to a named WAV, B3 a new sequence, B1 cancels.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread::JoinHandle;

use mpc_audio::Command;
use mpc_core::PADS;
use mpc_core::export::{ExportError, export_song};
use mpc_core::song::{song_bars, song_insert, song_remove, song_to_sequence};

use super::EngineModel;
use super::name::{self, NameFor};
use super::screen::{Button, PadUse, Screen};
use super::seq::{has_notes, seq_pad_look};
use crate::panel::data::{List, ScreenData};
use crate::panel::model::{Line, PadLook, Span, Tone};

pub struct Export {
    name: String,
    done: Arc<AtomicUsize>,
    total: Arc<AtomicUsize>,
    handle: JoinHandle<Result<PathBuf, ExportError>>,
}

impl std::fmt::Debug for Export {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Export").field("name", &self.name).finish()
    }
}

#[derive(Debug, Default)]
pub struct SongUi {
    pub cursor: usize,
    /// The sequence B3 inserts.
    pub pick: usize,
    /// B1 pressed: the export menu.
    pub menu: bool,
    pub export: Option<Export>,
    /// The last song written, for the status and tests.
    pub exported: Option<PathBuf>,
}

/// Where exports go: the project's `recordings` folder.
pub fn export_dir(dir: &Path) -> PathBuf {
    dir.join("recordings")
}

fn length_text(m: &EngineModel) -> String {
    let p = &m.session.project;
    let n = p.song.len();
    let bars = song_bars(p);
    format!(
        "song: {n} part{}, {bars} bar{}",
        if n == 1 { "" } else { "s" },
        if bars == 1 { "" } else { "s" }
    )
}

fn changed(m: &mut EngineModel) {
    m.session.dirty = true;
    let song = m.session.project.song.clone();
    m.send([Command::Song(song)]);
}

fn browse(m: &mut EngineModel, dir: i32) {
    let n = m.session.project.song.len();
    let ui = &mut m.ui.song;
    ui.cursor = (ui.cursor as i32 + dir).clamp(0, n.saturating_sub(1) as i32) as usize;
    let c = ui.cursor;
    if n == 0 {
        m.say("the song is empty");
    } else {
        let s = m.session.project.song[c];
        m.say(format!("entry {}/{n}: SEQ {}", c + 1, s + 1));
    }
}

fn insert(m: &mut EngineModel) {
    m.undo_point();
    let (song, cursor) = song_insert(&m.session.project.song, m.ui.song.cursor, m.ui.song.pick);
    m.session.project.song = song;
    m.ui.song.cursor = cursor;
    changed(m);
    let l = length_text(m);
    m.say(format!(
        "SEQ {} inserted as entry {} . {l}",
        m.ui.song.pick + 1,
        cursor + 1
    ));
}

fn remove(m: &mut EngineModel) {
    if m.session.project.song.is_empty() {
        m.say("the song is empty");
        return;
    }
    m.undo_point();
    let (song, cursor) = song_remove(&m.session.project.song, m.ui.song.cursor);
    m.session.project.song = song;
    m.ui.song.cursor = cursor;
    changed(m);
    let l = length_text(m);
    m.say(format!("entry removed . {l}"));
}

/// PLAY on the Song screen: from the top, or from the highlight with SHIFT.
pub fn play(m: &mut EngineModel, from_highlight: bool) {
    if m.session.project.song.is_empty() {
        m.say("the song is empty: pads pick a sequence, B3 inserts it");
        return;
    }
    if m.controller().is_none() {
        m.say("no audio device: nothing can play");
        return;
    }
    let from = if from_highlight { m.ui.song.cursor } else { 0 };
    let song = m.session.project.song.clone();
    m.send([Command::Song(song), Command::PlaySong { from }]);
    m.say(format!("playing the song from entry {}", from + 1));
}

fn to_sequence(m: &mut EngineModel) {
    let Some((project, index)) = song_to_sequence(&m.session.project) else {
        m.say(if m.session.project.song.is_empty() {
            "song is empty: nothing to export"
        } else {
            "no free sequence slot"
        });
        return;
    };
    m.undo_point();
    m.session.project = project;
    m.sequence_changed(index);
    let bars = m.session.project.sequences[index].bars;
    m.say(format!(
        "song to SEQ {} ({bars} bars{})",
        index + 1,
        if bars > 128 { ", length fixed" } else { "" }
    ));
}

fn ask_name(m: &mut EngineModel) {
    m.ui.song.menu = false;
    let Some(dir) = m.session.dir.clone() else {
        m.say("export needs a project folder (--project DIR)");
        return;
    };
    let hint = format!("to recordings/<name>.wav in {}", folder_name(&dir));
    name::open(m, "EXPORT SONG", "song", hint, NameFor::SongAudio);
}

fn folder_name(dir: &Path) -> String {
    dir.file_name().map_or_else(
        || "the project".into(),
        |n| n.to_string_lossy().into_owned(),
    )
}

/// Renders the song in the background and writes it as `<name>.wav`.
pub fn export_audio(m: &mut EngineModel, name: &str) {
    if m.ui.song.export.is_some() {
        m.say("an export is already rendering");
        return;
    }
    let Some(dir) = m.session.dir.as_ref().map(|d| export_dir(d)) else {
        m.say("export needs a project folder (--project DIR)");
        return;
    };
    let kit = m.kit.clone();
    let project = m.session.project.clone();
    let rate = m.rate;
    let done = Arc::new(AtomicUsize::new(0));
    let total = Arc::new(AtomicUsize::new(1));
    let (d, t) = (done.clone(), total.clone());
    let owned = name.to_string();
    let handle = std::thread::spawn(move || {
        let mut progress = |a: usize, b: usize| {
            d.store(a, Ordering::Relaxed);
            t.store(b.max(1), Ordering::Relaxed);
        };
        export_song(kit, &project, &owned, &dir, rate, Some(&mut progress))
    });
    m.ui.song.export = Some(Export {
        name: name.into(),
        done,
        total,
        handle,
    });
    m.say(format!("exporting {name}... 0%"));
}

/// Called every tick: progress, then the result once the render is written.
pub fn poll(m: &mut EngineModel) -> bool {
    let Some(e) = &m.ui.song.export else {
        return false;
    };
    if !e.handle.is_finished() {
        let pct = e.done.load(Ordering::Relaxed) * 100 / e.total.load(Ordering::Relaxed).max(1);
        let n = e.name.clone();
        m.say(format!("exporting {n}... {pct}%"));
        return true;
    }
    let Some(e) = m.ui.song.export.take() else {
        return false;
    };
    match e.handle.join() {
        Ok(Ok(path)) => {
            let file = path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();
            m.ui.song.exported = Some(path);
            m.say(format!("song exported to recordings/{file}"));
        }
        Ok(Err(err)) => m.say(format!("export failed: {}", err.err)),
        Err(_) => m.say("export failed"),
    }
    false
}

pub struct SongScreen;
pub static SONG: SongScreen = SongScreen;

impl Screen for SongScreen {
    fn title(&self, m: &EngineModel) -> String {
        format!("SONG  {}", length_text(m))
    }

    fn body(&self, m: &EngineModel, out: &mut Vec<Line>) {
        if m.ui.song.menu {
            out.push(Line::default());
            out.push(Line::plain("  EXPORT THE SONG"));
            out.push(Line::default());
            out.push(Line::plain("  B2  audio mixdown to a WAV"));
            out.push(Line::plain("  B3  a new sequence in the next free slot"));
            out.push(Line::plain("  B1  cancel"));
            return;
        }
        let p = &m.session.project;
        let live = m.controller().and_then(|c| c.status().song_pos());
        out.push(Line(vec![Span::new(
            format!("picked SEQ {}  (pads pick, B3 inserts)", m.ui.song.pick + 1),
            Tone::Dim,
        )]));
        if p.song.is_empty() {
            out.push(Line::default());
            out.push(Line(vec![Span::new("  the song is empty", Tone::Faint)]));
            return;
        }
        let rows = 8;
        let first = m.ui.song.cursor.saturating_sub(rows - 1);
        for (i, &s) in p.song.iter().enumerate().skip(first).take(rows) {
            let seq = &p.sequences[s];
            let line = format!(
                "{}{:>3}  SEQ {:>3}  {:>3} bars  {:.1}",
                if live == Some(i) { ">" } else { " " },
                i + 1,
                s + 1,
                seq.bars,
                p.sequence_bpm(s)
            );
            let span = Span::new(super::view::fit(&line, 40), Tone::Text);
            out.push(Line(vec![if i == m.ui.song.cursor {
                span.on(Tone::Cyan)
            } else {
                span
            }]));
        }
    }

    fn button(&self, m: &EngineModel, b: usize, _shift: bool) -> Option<Button> {
        Some(if m.ui.song.menu {
            match b {
                0 => Button::new("CANCEL", false),
                1 => Button::new("AUDIO", false),
                _ => Button::new("SEQUENCE", false),
            }
        } else {
            match b {
                0 => Button::new("EXPORT", m.ui.song.export.is_some()),
                1 => Button::new("REMOVE", false),
                _ => Button::new("INSERT", false),
            }
        })
    }

    fn press(&self, m: &mut EngineModel, b: usize, _shift: bool) {
        if m.ui.song.menu {
            match b {
                0 => {
                    m.ui.song.menu = false;
                    m.say("export cancelled");
                }
                1 => ask_name(m),
                _ => {
                    m.ui.song.menu = false;
                    to_sequence(m);
                }
            }
            return;
        }
        match b {
            0 if m.session.project.song.is_empty() => m.say("song is empty: nothing to export"),
            0 if m.ui.song.export.is_some() => m.say("an export is already rendering"),
            0 => {
                m.ui.song.menu = true;
                m.say("export the song: B2 audio mixdown, B3 new sequence, B1 cancel");
            }
            1 => remove(m),
            _ => insert(m),
        }
    }

    fn encoder(&self, _m: &EngineModel) -> Option<&'static str> {
        Some("entry")
    }

    fn turn_encoder(&self, m: &mut EngineModel, dir: i32, _shift: bool) {
        browse(m, dir);
    }

    fn push(&self, m: &mut EngineModel, _shift: bool) -> bool {
        insert(m);
        true
    }

    fn minus_plus(&self, m: &mut EngineModel, dir: i32) -> bool {
        browse(m, dir);
        true
    }

    fn pad(&self, m: &mut EngineModel, local: usize, _v: u8) -> PadUse {
        let i = m.bank * PADS + local;
        m.ui.song.pick = i;
        let empty = if has_notes(m, i) { "" } else { " (empty)" };
        m.say(format!("SEQ {} picked{empty}: B3 inserts it", i + 1));
        PadUse::Used
    }

    fn pad_look(&self, m: &EngineModel, local: usize) -> Option<PadLook> {
        Some(seq_pad_look(m, local, m.ui.song.pick))
    }

    fn data(&self, m: &EngineModel) -> ScreenData {
        let p = &m.session.project;
        ScreenData {
            page: if m.ui.song.menu { "EXPORT" } else { "SONG" }.into(),
            list: Some(List {
                title: length_text(m),
                rows: p
                    .song
                    .iter()
                    .map(|&s| format!("SEQ {} {} bars", s + 1, p.sequences[s].bars))
                    .collect(),
                selected: (!p.song.is_empty()).then_some(m.ui.song.cursor),
                marked: m
                    .controller()
                    .and_then(|c| c.status().song_pos())
                    .into_iter()
                    .collect(),
            }),
            ..ScreenData::default()
        }
    }

    fn enter(&self, m: &mut EngineModel) {
        m.ui.song.menu = false;
        let n = m.session.project.song.len();
        m.ui.song.cursor = m.ui.song.cursor.min(n.saturating_sub(1));
    }

    fn leave(&self, m: &mut EngineModel) {
        m.ui.song.menu = false;
    }
}
