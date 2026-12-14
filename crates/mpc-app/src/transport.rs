//! Transport controls: what each control and key does to the session and which engine commands
//! it sends. Pure enough to test without a window or an audio device.

use egui::{Color32, Event, Key};
use mpc_audio::{Command, Transport};
use mpc_core::project::{BpmMode, Metronome, Project, SEQUENCE_COUNT};
use mpc_core::seq::{Recorded, SeqConfig, SeqData};
use mpc_core::seqedit::{History, erase_pad};
use mpc_core::timing::{PPQ, ticks_per_bar};
use mpc_core::{Kit, PAD_COUNT, WarpSet};

use crate::input::PadAction;
use crate::session::Session;

pub const ARMED: &str = "ARMED — not recording yet — space starts";
pub const COUNT_IN: &str = "COUNT-IN — recording starts on the next bar";
pub const RECORDING: &str = "RECORDING";
const NO_AUDIO: &str = "no audio device — playback and recording are off";
const DOUBLE_STOP: f64 = 0.4;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Control {
    PlayStop,
    Play,
    Continue,
    Stop,
    Record,
    Recall,
    Erase,
    Undo,
    Redo,
    SeqPrev,
    SeqNext,
    TempoDown,
    TempoUp,
    TapTempo,
    Metronome,
    CountIn,
    Save,
}

/// The on-screen row, left to right.
pub const BAR: [(Control, &str); 14] = [
    (Control::PlayStop, "PLAY"),
    (Control::Stop, "STOP"),
    (Control::Record, "REC"),
    (Control::Erase, "ERASE"),
    (Control::Undo, "UNDO"),
    (Control::Redo, "REDO"),
    (Control::SeqPrev, "SEQ −"),
    (Control::SeqNext, "SEQ +"),
    (Control::TempoDown, "BPM −"),
    (Control::TempoUp, "BPM +"),
    (Control::TapTempo, "TAP"),
    (Control::Metronome, "METRO"),
    (Control::CountIn, "COUNT"),
    (Control::Save, "SAVE"),
];

/// term-mpc's keys for these controls. Erase reports press and release. A typed character
/// that comes with a key's auto-repeat is ignored, so holding a key does one thing once.
pub fn key_controls(events: &[Event]) -> Vec<(Control, bool)> {
    let mut out = Vec::new();
    let mut repeating = false;
    for e in events {
        if let Event::Key {
            pressed: true,
            repeat,
            ..
        } = e
        {
            repeating = *repeat;
        }
        match e {
            Event::Key {
                key: Key::Backspace,
                pressed,
                repeat: false,
                ..
            } => out.push((Control::Erase, *pressed)),
            Event::Key {
                key,
                pressed: true,
                repeat: false,
                modifiers,
                ..
            } => {
                let ctrl = modifiers.ctrl || modifiers.command;
                let c = match key {
                    Key::Space if !ctrl => Some(if modifiers.shift {
                        Control::Continue
                    } else {
                        Control::PlayStop
                    }),
                    Key::Period if !ctrl && !modifiers.shift => Some(Control::Stop),
                    Key::F10 if modifiers.shift => Some(Control::Recall),
                    Key::F10 => Some(Control::Record),
                    Key::R if ctrl => Some(Control::Record),
                    Key::Z if ctrl && modifiers.shift => Some(Control::Redo),
                    Key::Z if ctrl => Some(Control::Undo),
                    Key::Y if ctrl => Some(Control::Redo),
                    Key::S if ctrl => Some(Control::Save),
                    Key::Minus if !ctrl && !modifiers.shift => Some(Control::SeqPrev),
                    Key::Equals if !ctrl && !modifiers.shift => Some(Control::SeqNext),
                    Key::T if !ctrl && !modifiers.shift && !modifiers.alt => {
                        Some(Control::TapTempo)
                    }
                    _ => None,
                };
                out.extend(c.map(|c| (c, true)));
            }
            Event::Text(t) if !std::mem::take(&mut repeating) => {
                let c = match t.as_str() {
                    "p" => Some(Control::Play),
                    "P" => Some(Control::Continue),
                    "T" => Some(Control::Metronome),
                    "V" => Some(Control::CountIn),
                    "_" => Some(Control::Undo),
                    "+" => Some(Control::Redo),
                    _ => None,
                };
                out.extend(c.map(|c| (c, true)));
            }
            _ => {}
        }
    }
    out
}

/// The transport banner: text and background. Armed, count-in and recording each look
/// different; with no audio device it says so.
pub fn banner(t: Option<&Transport>) -> (&'static str, Color32) {
    let Some(t) = t else {
        return (NO_AUDIO, Color32::from_rgb(90, 90, 96));
    };
    if t.count_in {
        (COUNT_IN, Color32::from_rgb(214, 120, 24))
    } else if t.recording {
        (RECORDING, Color32::from_rgb(200, 30, 40))
    } else if t.armed {
        (ARMED, Color32::from_rgb(196, 160, 20))
    } else if t.playing {
        ("PLAYING", Color32::from_rgb(40, 120, 70))
    } else {
        ("STOPPED", Color32::from_rgb(44, 44, 50))
    }
}

/// Sequence, tempo and playhead for the line beside the banner.
pub fn position(t: &Transport, p: &Project) -> String {
    let tpb = ticks_per_bar(p.time_sig) as f64;
    let beat = (PPQ * 4 / p.time_sig[1].max(1)) as f64;
    let tick = t.tick.max(0.0);
    let bar = (tick / tpb).floor();
    let in_bar = tick - bar * tpb;
    let next = t
        .queued
        .map_or(String::new(), |q| format!(" next {}", q + 1));
    format!(
        "SEQ {}{next}  {:.1} BPM  {}.{}.{:03}",
        t.sequence + 1,
        t.bpm,
        bar as u64 + 1,
        (in_bar / beat).floor() as u64 + 1,
        (in_bar % beat) as u64
    )
}

/// A pad as the panel names it: bank letter and number, "A03".
pub fn pad_label(pad: usize) -> String {
    format!(
        "{}{:02}",
        (b'A' + (pad / mpc_core::PADS) as u8) as char,
        pad % mpc_core::PADS + 1
    )
}

/// Undo history, ERASE state and the serial of the last recorded edit applied.
#[derive(Debug)]
pub struct Deck {
    history: History,
    seen: Option<u64>,
    erase: bool,
    erasing: [bool; PAD_COUNT],
    last_stop: f64,
    taps: Vec<f64>,
    /// Edits recorded into each sequence since the engine last got a fresh copy with room.
    since: std::collections::BTreeMap<usize, usize>,
    pub take_notes: usize,
}

/// After this many recorded edits a sequence is sent back to the engine with fresh room.
pub const REFRESH_AFTER: usize = 256;
const TAP_WINDOW: f64 = 4.0;

impl Default for Deck {
    fn default() -> Self {
        Self {
            history: History::default(),
            seen: None,
            erase: false,
            erasing: [false; PAD_COUNT],
            last_stop: f64::NEG_INFINITY,
            taps: Vec::new(),
            since: Default::default(),
            take_notes: 0,
        }
    }
}

impl Deck {
    /// A recorded edit from the engine goes into the project, as the engine applied it.
    pub fn recorded(&mut self, r: Recorded, s: &mut Session) {
        r.apply_to(&mut s.project.sequences);
        if matches!(r.edit, mpc_core::seq::Edit::Note(_)) {
            self.take_notes += 1;
        }
        self.seen = Some(self.seen.map_or(r.n, |n| n.max(r.n)));
        *self.since.entry(r.seq).or_default() += 1;
        s.dirty = true;
    }

    /// Sequences that recorded enough to need fresh room, or all that recorded at all when
    /// `all` (a take ended). Call after draining the engine's edits.
    pub fn refresh(&mut self, s: &Session, all: bool) -> Vec<Command> {
        let due: Vec<usize> = self
            .since
            .iter()
            .filter(|&(_, &n)| n >= REFRESH_AFTER || (all && n > 0))
            .map(|(&i, _)| i)
            .collect();
        due.into_iter()
            .filter(|&i| i < s.project.sequences.len())
            .map(|i| {
                self.since.remove(&i);
                self.sequence(i, s)
            })
            .collect()
    }

    fn set_bpm(&mut self, bpm: f64, seq: usize, s: &mut Session, kit: &Kit) -> Vec<Command> {
        let v = ((bpm * 10.0).round() / 10.0).clamp(30.0, 300.0);
        let seq_mode = s.project.bpm_mode == BpmMode::Seq;
        if seq_mode {
            s.project.sequences[seq].bpm = v;
        } else {
            s.project.bpm = v;
        }
        s.dirty = true;
        let warps = Command::Warps(Box::new(WarpSet::build(kit, &tempos(&s.project))));
        let tempo = if seq_mode {
            self.since.remove(&seq);
            self.sequence(seq, s)
        } else {
            Command::Bpm(v)
        };
        vec![warps, tempo]
    }

    pub fn erase_held(&self) -> bool {
        self.erase
    }

    /// An undo snapshot before an edit the app makes itself, named for the edit.
    pub fn push_undo(&mut self, p: &Project, name: impl Into<String>) {
        self.history.push(p, name);
    }

    pub fn history(&self) -> &History {
        &self.history
    }

    /// The engine's new copy of a sequence the app edited, with fresh room.
    pub fn sequence_command(&mut self, index: usize, s: &Session) -> Command {
        self.since.remove(&index);
        self.sequence(index, s)
    }

    fn sequence(&self, index: usize, s: &Session) -> Command {
        Command::SetSequence {
            index: index as u8,
            data: Box::new(SeqData::from_sequence(&s.project.sequences[index])),
            seen: self.seen,
        }
    }

    /// Undo or redo with nothing left that way, and what the other way would do.
    fn nothing_to(&self, undo: bool) -> String {
        let h = &self.history;
        let (word, other) = if undo {
            (
                "undo",
                h.next_redo().map(|(n, _)| format!("redo brings back {n}")),
            )
        } else {
            (
                "redo",
                h.next_undo().map(|(n, _)| format!("undo takes back {n}")),
            )
        };
        match other {
            Some(o) => format!(
                "nothing to {word} ({}/{}); {o}",
                h.next_undo().map_or(0, |u| u.1),
                h.len()
            ),
            None => format!("nothing to {word}"),
        }
    }

    fn configure(p: &Project, rec_offset: u32) -> Command {
        Command::Configure(Box::new(SeqConfig {
            rec_offset: rec_offset as f64,
            ..SeqConfig::of(p)
        }))
    }

    /// The engine's copy brought in line after an undo or redo.
    /// (The Knob FX routing follows in `knob_fx_routing`.)
    fn sync(&self, old: &Project, s: &Session, kit: &Kit, rec_offset: u32) -> Vec<Command> {
        let new = &s.project;
        let mut out = Vec::new();
        if tempos(old) != tempos(new) {
            out.push(Command::Warps(Box::new(WarpSet::build(kit, &tempos(new)))));
        }
        for i in 0..SEQUENCE_COUNT.min(new.sequences.len()) {
            if old.sequences.get(i) != new.sequences.get(i) {
                out.push(self.sequence(i, s));
            }
        }
        if SeqConfig::of(old) != SeqConfig::of(new) {
            out.push(Self::configure(new, rec_offset));
        }
        out
    }

    /// One control pressed (or, for ERASE, let go). Returns the commands for the engine.
    #[allow(clippy::too_many_arguments)]
    pub fn control(
        &mut self,
        c: Control,
        pressed: bool,
        now: f64,
        t: &Transport,
        s: &mut Session,
        kit: &Kit,
        rec_offset: u32,
    ) -> Vec<Command> {
        if c == Control::Erase {
            self.erase = pressed;
            if pressed {
                s.message = "ERASE: press a pad".into();
                return Vec::new();
            }
            return (0..PAD_COUNT)
                .filter(|&p| std::mem::take(&mut self.erasing[p]))
                .map(|pad| Command::EraseHold {
                    pad: pad as u8,
                    on: false,
                })
                .collect();
        }
        if !pressed {
            return Vec::new();
        }
        let seq = t.sequence.min(SEQUENCE_COUNT - 1);
        let mut out = Vec::new();
        match c {
            Control::PlayStop if t.playing => {
                return self.control(Control::Stop, true, now, t, s, kit, rec_offset);
            }
            Control::PlayStop | Control::Play => {
                if t.playing {
                    s.message = "playing — STOP (.) stops".into();
                } else {
                    out.push(Command::Play { cont: false });
                    s.message = if t.armed && s.project.count_in {
                        COUNT_IN.into()
                    } else {
                        format!("playing SEQ {}", seq + 1)
                    };
                }
            }
            Control::Continue => {
                if !t.playing {
                    out.push(Command::Play { cont: true });
                    s.message = format!("playing SEQ {} (continue)", seq + 1);
                }
            }
            Control::Stop => {
                let double = !t.playing && now - self.last_stop < DOUBLE_STOP;
                self.last_stop = now;
                out.push(Command::Stop);
                if double {
                    out.push(Command::StopAll);
                }
                s.message = if double {
                    "stop — all sound off".into()
                } else {
                    "stop".into()
                };
                if t.recording || t.count_in || t.armed {
                    s.message = format!("{} · {} notes recorded", s.message, self.take_notes);
                }
                out.extend(self.refresh(s, true));
            }
            Control::Record => {
                if t.recording || t.armed || t.count_in {
                    out.push(Command::Record(Some(false)));
                    s.message = if t.playing {
                        format!(
                            "recording stopped, still playing · {} notes kept",
                            self.take_notes
                        )
                    } else {
                        "record disarmed".into()
                    };
                    out.extend(self.refresh(s, true));
                } else {
                    self.history
                        .push(&s.project, format!("recording into SEQ {}", seq + 1));
                    self.take_notes = 0;
                    out.push(Command::Record(Some(true)));
                    s.message = if t.playing {
                        RECORDING.into()
                    } else {
                        ARMED.into()
                    };
                }
            }
            Control::Recall => {
                self.history
                    .push(&s.project, format!("recall into SEQ {}", seq + 1));
                out.push(Command::Recall);
                s.message = "recall: last loop's hits added".into();
            }
            Control::Undo | Control::Redo => {
                let old = s.project.clone();
                let restored = if c == Control::Undo {
                    self.history.undo(&s.project)
                } else {
                    self.history.redo(&s.project)
                };
                match restored {
                    Some(r) => {
                        s.project = r.project;
                        s.dirty = true;
                        out = self.sync(&old, s, kit, rec_offset);
                        if r.name.starts_with(RESAMPLE_PAD_STEP) {
                            out.extend(knob_fx_routing(&old, s));
                        }
                        s.message = format!(
                            "{}: {} ({} of {})",
                            if c == Control::Undo { "undid" } else { "redid" },
                            r.name,
                            r.at,
                            r.of
                        );
                    }
                    None => s.message = self.nothing_to(c == Control::Undo),
                }
            }
            Control::SeqPrev | Control::SeqNext => {
                let from = t.queued.unwrap_or(seq) as i64;
                let to = (from + if c == Control::SeqNext { 1 } else { -1 })
                    .clamp(0, SEQUENCE_COUNT as i64 - 1) as usize;
                out.push(Command::Select(to as u8));
                s.message = if t.playing && to != seq {
                    format!("SEQ {} next, after SEQ {}", to + 1, seq + 1)
                } else {
                    format!("SEQ {}", to + 1)
                };
            }
            Control::TempoDown | Control::TempoUp => {
                let d = if c == Control::TempoUp { 1.0 } else { -1.0 };
                let p = &s.project;
                let now_bpm = if p.bpm_mode == BpmMode::Seq {
                    p.sequences[seq].bpm
                } else {
                    p.bpm
                };
                out = self.set_bpm(now_bpm + d, seq, s, kit);
                s.message = format!("{:.1} BPM", t_bpm(s, seq));
            }
            Control::TapTempo => {
                self.taps.retain(|&x| now - x < TAP_WINDOW);
                self.taps.push(now);
                if self.taps.len() < 2 {
                    s.message = "tap tempo: keep tapping".into();
                } else {
                    let gaps = self.taps.len() - 1;
                    let avg = (self.taps[gaps] - self.taps[0]) / gaps as f64;
                    if avg < 0.001 {
                        s.message = "tap tempo: too fast".into();
                    } else {
                        out = self.set_bpm(60.0 / avg, seq, s, kit);
                        s.message = format!("tap tempo: {:.1} BPM", t_bpm(s, seq));
                    }
                }
            }
            Control::Metronome => {
                let p = &mut s.project;
                p.metronome = match p.metronome {
                    Metronome::Off => Metronome::On,
                    Metronome::On => Metronome::Record,
                    Metronome::Record => Metronome::Off,
                };
                s.dirty = true;
                out.push(Self::configure(&s.project, rec_offset));
                s.message = format!("metronome {}", metronome_name(s.project.metronome));
            }
            Control::CountIn => {
                s.project.count_in = !s.project.count_in;
                s.dirty = true;
                out.push(Self::configure(&s.project, rec_offset));
                s.message = format!(
                    "count-in {}",
                    if s.project.count_in {
                        "on (one bar)"
                    } else {
                        "off"
                    }
                );
            }
            Control::Save => {
                let _ = s.save();
            }
            Control::Erase => {}
        }
        out
    }

    /// ERASE and a pad, whether ERASE is held or was tapped: as a hit while ERASE is held.
    pub fn erase_hit(&mut self, pad: usize, t: &Transport, s: &mut Session) -> Vec<Command> {
        let held = std::mem::replace(&mut self.erase, true);
        let out = self.pad(PadAction::Hit { pad, velocity: 0 }, t, s);
        self.erase = held;
        out
    }

    /// A pad hit or release; while ERASE is held it erases instead of playing.
    pub fn pad(&mut self, a: PadAction, t: &Transport, s: &mut Session) -> Vec<Command> {
        match a {
            PadAction::Hit { pad, velocity } if !self.erase => vec![Command::Hit {
                pad: pad as u8,
                velocity,
            }],
            PadAction::Hit { pad, .. } => {
                let seq = t.sequence.min(SEQUENCE_COUNT - 1);
                if t.playing {
                    self.erasing[pad] = true;
                    s.message = format!("erasing pad {}'s hits while you hold it (ERASE)", pad + 1);
                    vec![Command::EraseHold {
                        pad: pad as u8,
                        on: true,
                    }]
                } else if t.armed {
                    self.history.push(
                        &s.project,
                        format!("erase pad {} events in SEQ {}", pad_label(pad), seq + 1),
                    );
                    let cur = &s.project.sequences[seq];
                    s.project.sequences[seq] = erase_pad(cur, pad as u8);
                    s.dirty = true;
                    s.message = format!("pad {} events erased from SEQ {}", pad + 1, seq + 1);
                    vec![self.sequence(seq, s)]
                } else {
                    s.message = "ERASE + pad works while playing or with SEQ REC armed".into();
                    Vec::new()
                }
            }
            PadAction::Release { pad } if std::mem::take(&mut self.erasing[pad]) => {
                vec![Command::EraseHold {
                    pad: pad as u8,
                    on: false,
                }]
            }
            PadAction::Release { pad } => vec![Command::Release { pad: pad as u8 }],
        }
    }
}

fn t_bpm(s: &Session, seq: usize) -> f64 {
    if s.project.bpm_mode == BpmMode::Seq {
        s.project.sequences[seq].bpm
    } else {
        s.project.bpm
    }
}

/// Every tempo the project can play at, for warp renders.
pub fn tempos(p: &Project) -> Vec<f64> {
    let mut out = vec![p.bpm];
    for s in &p.sequences {
        if !out.contains(&s.bpm) {
            out.push(s.bpm);
        }
    }
    out
}

pub fn metronome_name(m: Metronome) -> &'static str {
    match m {
        Metronome::Off => "off",
        Metronome::On => "on",
        Metronome::Record => "record",
    }
}

#[cfg(test)]
#[path = "transport_tests.rs"]
mod tests;

/// How a one-pad resample's undo step is named. Only that step changes a pad's Knob FX routing,
/// so only its undo and redo carry the routing back; other steps leave the live routing alone.
pub const RESAMPLE_PAD_STEP: &str = "resample pad ";

/// Pads whose Knob FX routing an undo or redo changed, sent to the engine and the session.
fn knob_fx_routing(old: &Project, s: &mut Session) -> Vec<Command> {
    use mpc_core::fx::FxCommand;
    use mpc_core::fx::settings::FxSettings;
    let (was, now) = (
        FxSettings::of_project(old),
        FxSettings::of_project(&s.project),
    );
    let mut out = Vec::new();
    for (pad, (&a, &b)) in was.knob_fx.pads.iter().zip(&now.knob_fx.pads).enumerate() {
        if a != b {
            let cmd = FxCommand::KnobFxPad { pad, on: Some(b) };
            s.fx.apply(&cmd);
            out.push(Command::Fx(cmd));
        }
    }
    out
}
