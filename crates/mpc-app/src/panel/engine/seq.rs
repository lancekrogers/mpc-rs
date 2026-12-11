//! Sequence Mode (pads pick sequences, K1 length, K2 Q, K3 RT swing, hold B1 for BPM, B2
//! SEQ/GBL, B3 Rec Quantize, the encoder moves the playhead) and Time Correct.

use std::collections::BTreeSet;

use mpc_audio::Command;
use mpc_core::project::{BpmMode, Metronome, SEQUENCE_COUNT};
use mpc_core::seqedit::time_correct;
use mpc_core::seqtools::{set_bars, step_bars};
use mpc_core::timing::{Division, PPQ, ticks_per_bar};
use mpc_core::{PADS, song};

use super::EngineModel;
use super::screen::{Button, Knob, PadUse, Screen, ScreenId};
use crate::panel::data::{Grid, ScreenData, Value};
use crate::panel::model::{Line, PadLook, Span, Tone};

pub const TIME_SIGS: [[u32; 2]; 12] = [
    [2, 4],
    [3, 4],
    [4, 4],
    [5, 4],
    [6, 4],
    [7, 4],
    [3, 8],
    [5, 8],
    [6, 8],
    [7, 8],
    [9, 8],
    [12, 8],
];
const SHIFT_MAX: i64 = 240;
const BLINK: f64 = 0.25;

#[derive(Debug, Default)]
pub struct SeqUi {
    /// B1 held: the encoder and -/+ set the tempo.
    pub bpm_window: bool,
    pub bpm_fine: bool,
    /// SEQ + SAMPLE held: pads play samples under the Sequence display.
    pub sample_seq: bool,
    pub tc_pads: BTreeSet<u8>,
    pub tc_all: bool,
    pub tc_shift: i64,
}

fn bars_text(b: u32) -> String {
    format!("{b} bar{}", if b == 1 { "" } else { "s" })
}

pub fn has_notes(m: &EngineModel, i: usize) -> bool {
    m.session
        .project
        .sequences
        .get(i)
        .is_some_and(|s| !song::is_empty_sequence(s))
}

/// The sequence the pads, knobs and display act on: the queued one while playing.
pub fn current(m: &EngineModel) -> usize {
    m.seq_index()
}

pub fn select(m: &mut EngineModel, i: usize) {
    let i = i.min(SEQUENCE_COUNT - 1);
    let t = m.t();
    if t.playing
        && m.controller()
            .is_some_and(|c| c.status().song_pos().is_some())
    {
        m.say("the song is playing: stop it to pick a sequence");
        return;
    }
    m.send([Command::Select(i as u8)]);
    let empty = if has_notes(m, i) { "" } else { " (empty)" };
    if t.playing && i != t.sequence {
        m.say(format!(
            "SEQ {} queued: plays after SEQ {}",
            i + 1,
            t.sequence + 1
        ));
    } else {
        m.say(format!("SEQ {}{empty}", i + 1));
    }
}

pub fn pads_play(m: &EngineModel) -> bool {
    let t = m.t();
    m.ui.seq.sample_seq || t.armed || t.count_in || t.recording
}

fn length_knob(m: &EngineModel, any: bool) -> Knob {
    let bars = m.session.project.sequences[current(m)].bars;
    Knob::new(
        if any { "LENGTH ANY" } else { "LENGTH" },
        bars_text(bars),
        (bars.clamp(1, 128) as f64).log2() / 7.0,
    )
}

fn set_length(m: &mut EngineModel, dir: i32, any: bool) {
    let i = current(m);
    let seq = &m.session.project.sequences[i];
    let want = if any {
        seq.bars as i64 + dir as i64
    } else {
        step_bars(seq.bars, dir) as i64
    };
    match set_bars(seq, want) {
        Some(next) => {
            m.undo_point();
            let b = next.bars;
            m.session.project.sequences[i] = next;
            m.sequence_changed(i);
            m.say(format!("SEQ {} length {}", i + 1, bars_text(b)));
        }
        None => {
            let b = seq.bars;
            m.say(format!("SEQ {} stays {}", i + 1, bars_text(b)));
        }
    }
}

pub fn q_knob(m: &EngineModel) -> Knob {
    let q = m.session.project.q;
    let at = Division::ALL.iter().position(|d| *d == q).unwrap_or(4);
    Knob::new("Q", q.name(), at as f64 / 7.0)
}

pub fn step_q(m: &mut EngineModel, dir: i32) {
    let q = m.session.project.q;
    let at = Division::ALL.iter().position(|d| *d == q).unwrap_or(4) as i32;
    let next = Division::ALL[(at + dir).clamp(0, 7) as usize];
    m.session.project.q = next;
    m.session.dirty = true;
    m.configure();
    m.say(format!("Q {}", next.name()));
}

fn sig_at(m: &EngineModel) -> usize {
    TIME_SIGS
        .iter()
        .position(|s| *s == m.session.project.time_sig)
        .unwrap_or(2)
}

fn step_sig(m: &mut EngineModel, dir: i32) {
    let next = TIME_SIGS[(sig_at(m) as i32 + dir).clamp(0, 11) as usize];
    m.session.project.time_sig = next;
    m.session.dirty = true;
    m.configure();
    m.say(format!(
        "time signature {}/{} (every sequence)",
        next[0], next[1]
    ));
}

fn seq_knob(m: &EngineModel, k: usize, shift: bool) -> Option<Knob> {
    let p = &m.session.project;
    Some(match (k, shift) {
        (0, any) => length_knob(m, any),
        (1, false) => q_knob(m),
        (1, true) => Knob::new(
            "TIME SIG",
            format!("{}/{}", p.time_sig[0], p.time_sig[1]),
            sig_at(m) as f64 / 11.0,
        ),
        (2, false) => Knob::new(
            "RT SWING",
            format!("{}%", p.rt_swing),
            (p.rt_swing - 50.0) / 25.0,
        ),
        (2, true) => Knob::new(
            "METRO VOL",
            format!("{:.0}%", p.metro_volume * 100.0),
            p.metro_volume,
        ),
        _ => return None,
    })
}

fn turn_seq_knob(m: &mut EngineModel, k: usize, dir: i32, shift: bool) {
    match (k, shift) {
        (0, any) => set_length(m, dir, any),
        (1, false) => step_q(m, dir),
        (1, true) => step_sig(m, dir),
        (2, false) => {
            let p = &mut m.session.project;
            p.rt_swing = (p.rt_swing + dir as f64).clamp(50.0, 75.0);
            let v = p.rt_swing;
            m.session.dirty = true;
            m.configure();
            m.say(format!("RT swing {v}%"));
        }
        (2, true) => {
            let p = &mut m.session.project;
            p.metro_volume =
                ((p.metro_volume * 100.0 + dir as f64 * 5.0).round() / 100.0).clamp(0.0, 1.0);
            let v = p.metro_volume;
            m.session.dirty = true;
            m.configure();
            m.say(format!("metronome volume {:.0}%", v * 100.0));
        }
        _ => {}
    }
}

fn move_playhead(m: &mut EngineModel, dir: i32, by_q: bool) {
    let sig = m.session.project.time_sig;
    let step = if by_q {
        m.session.project.q.ticks() as f64
    } else {
        (PPQ * 4 / sig[1].max(1)) as f64
    };
    m.send([Command::Locate {
        tick: None,
        delta: Some(dir as f64 * step),
    }]);
    m.say(format!(
        "playhead {}{} {}",
        if dir > 0 { "+" } else { "-" },
        dir.abs(),
        if by_q {
            m.session.project.q.name()
        } else {
            "beat"
        }
    ));
}

pub fn tempo_text(m: &EngineModel) -> String {
    format!("{:.2}", m.session.project.sequence_bpm(current(m)))
}

pub fn seq_pad_look(m: &EngineModel, local: usize, current: usize) -> PadLook {
    let i = m.bank * PADS + local;
    let t = m.t();
    let blink = (m.now / BLINK) as i64 % 2 == 0;
    let flash_on = (m.now / (BLINK * 2.0)) as i64 % 2 == 0;
    let hot = (t.playing && i == t.sequence)
        || (t.playing && t.queued == Some(i) && blink)
        || (!t.playing && i == current && flash_on);
    let marked = m.copy.as_ref().is_some_and(|c| c.seq && c.to.contains(&i));
    PadLook {
        name: format!("SEQ {}", i + 1),
        color: if marked {
            Tone::Red
        } else if has_notes(m, i) {
            Tone::Green
        } else {
            Tone::Faint
        },
        lit: has_notes(m, i) || marked,
        flash: if hot { 0.8 } else { 0.0 },
        selected: i == current,
        muted: false,
        tags: String::new(),
    }
}

/// Pad lanes of a sequence: which pads have events in each sixteenth of the bar shown.
pub fn lanes(m: &EngineModel, index: usize, columns: usize, rows: usize) -> Grid {
    let p = &m.session.project;
    let seq = &p.sequences[index];
    let len = (seq.bars.max(1) * ticks_per_bar(p.time_sig)) as f64;
    let mut pads: Vec<u8> = seq.events.iter().map(|e| e.pad).collect();
    pads.sort_unstable();
    pads.dedup();
    pads.truncate(rows);
    let rows = pads
        .iter()
        .map(|&pad| {
            let mut cells = vec![false; columns];
            for e in seq.events.iter().filter(|e| e.pad == pad) {
                let c = ((e.tick as f64 / len) * columns as f64) as usize;
                if let Some(x) = cells.get_mut(c.min(columns - 1)) {
                    *x = true;
                }
            }
            (m.pad_label(pad as usize), cells)
        })
        .collect();
    let t = m.t();
    Grid {
        rows,
        playhead: (t.sequence == index && t.length > 0.0)
            .then(|| ((t.tick / t.length) * columns as f64) as usize),
        cursor: None,
    }
}

pub fn grid_lines(g: &Grid, out: &mut Vec<Line>) {
    for (label, cells) in &g.rows {
        let mut spans = vec![Span::new(format!("{label} "), Tone::Dim)];
        let text: String = cells
            .iter()
            .enumerate()
            .map(|(c, on)| match (on, Some(c) == g.playhead) {
                (true, _) => '#',
                (false, true) => '|',
                _ => '.',
            })
            .collect();
        spans.push(Span::new(text, Tone::Green));
        out.push(Line(spans));
    }
}

pub struct SeqScreen;
pub static SEQ: SeqScreen = SeqScreen;

impl Screen for SeqScreen {
    fn title(&self, m: &EngineModel) -> String {
        let i = current(m);
        format!("SEQUENCE {:02}", i + 1)
    }

    fn body(&self, m: &EngineModel, out: &mut Vec<Line>) {
        let p = &m.session.project;
        let t = m.t();
        let i = current(m);
        let metro = match p.metronome {
            Metronome::Off => "Off",
            Metronome::On => "On",
            Metronome::Record => "Rec",
        };
        let mut l1 = vec![
            Span::new(format!("{}/{}  ", p.time_sig[0], p.time_sig[1]), Tone::Cyan).bold(),
            Span::new(format!("METRO {metro}  "), Tone::Text),
            Span::new("1234", if p.count_in { Tone::Red } else { Tone::Faint }).bold(),
        ];
        if m.ui.seq.sample_seq {
            l1.push(Span::new("  SAMPLE/SEQ", Tone::Green).bold());
        }
        out.push(Line(l1));
        let state = if t.count_in {
            "COUNT-IN"
        } else if t.recording {
            "REC"
        } else if t.armed {
            "ARMED"
        } else if t.playing {
            "PLAY"
        } else {
            "STOP"
        };
        let next = match t.queued {
            Some(q) if t.playing && q != t.sequence => format!("  next SEQ {}", q + 1),
            _ => String::new(),
        };
        out.push(Line(vec![
            Span::new(format!(" {state} "), Tone::White)
                .on(if t.recording || t.armed || t.count_in {
                    Tone::Red
                } else {
                    Tone::Blue
                })
                .bold(),
            Span::new(format!("  {}{next}", super::view::position(m)), Tone::Text).bold(),
        ]));
        if m.ui.seq.bpm_window {
            out.push(Line::default());
            out.push(Line(vec![
                Span::new(format!("  BPM {}  ", tempo_text(m)), Tone::Black)
                    .on(Tone::Yellow)
                    .bold(),
                Span::new(
                    if m.ui.seq.bpm_fine {
                        "  encoder: decimals"
                    } else {
                        "  encoder: whole numbers"
                    },
                    Tone::Dim,
                ),
            ]));
            out.push(Line::plain("  push the encoder for whole/decimal"));
            return;
        }
        let bpm_kind = if p.bpm_mode == BpmMode::Seq {
            "SEQ"
        } else {
            "GBL"
        };
        out.push(Line::plain(format!(
            "{}  {} BPM {}  Q {}  RQ {}",
            bars_text(p.sequences[i].bars),
            tempo_text(m),
            bpm_kind,
            p.q.name(),
            if p.rec_quantize { "on" } else { "off" }
        )));
        let g = lanes(m, i, 40, 6);
        if g.rows.is_empty() {
            out.push(Line(vec![Span::new(
                "no events: SEQ REC then PLAY records the pads",
                Tone::Dim,
            )]));
        } else {
            grid_lines(&g, out);
        }
    }

    fn knob(&self, m: &EngineModel, k: usize, shift: bool) -> Option<Knob> {
        seq_knob(m, k, shift)
    }

    fn turn(&self, m: &mut EngineModel, k: usize, dir: i32, shift: bool) {
        turn_seq_knob(m, k, dir, shift);
    }

    fn set_knob(&self, m: &mut EngineModel, k: usize, v: f64, shift: bool) -> bool {
        let p = &mut m.session.project;
        match (k, shift) {
            (2, false) => p.rt_swing = (50.0 + v.clamp(0.0, 1.0) * 25.0).round(),
            (2, true) => p.metro_volume = (v.clamp(0.0, 1.0) * 100.0).round() / 100.0,
            _ => return false,
        }
        m.session.dirty = true;
        m.configure();
        true
    }

    fn button(&self, m: &EngineModel, b: usize, _shift: bool) -> Option<Button> {
        let p = &m.session.project;
        Some(match b {
            0 => Button::new(format!("BPM {}", tempo_text(m)), m.ui.seq.bpm_window),
            1 => Button::new(
                if p.bpm_mode == BpmMode::Seq {
                    "SEQ BPM"
                } else {
                    "GBL BPM"
                },
                p.bpm_mode == BpmMode::Seq,
            ),
            _ => Button::new("REC QNT", p.rec_quantize),
        })
    }

    fn press(&self, m: &mut EngineModel, b: usize, _shift: bool) {
        match b {
            0 => {
                m.ui.seq.bpm_window = true;
                m.say(format!(
                    "BPM {}: the encoder sets it while B1 is held",
                    tempo_text(m)
                ));
            }
            1 => {
                let p = &mut m.session.project;
                p.bpm_mode = if p.bpm_mode == BpmMode::Seq {
                    BpmMode::Gbl
                } else {
                    BpmMode::Seq
                };
                let seq = p.bpm_mode == BpmMode::Seq;
                m.session.dirty = true;
                m.configure();
                let bpm = m.session.project.sequence_bpm(current(m));
                m.set_bpm(bpm);
                m.say(if seq {
                    "BPM: each sequence has its own (SEQ)"
                } else {
                    "BPM: one tempo for every sequence (GBL)"
                });
            }
            _ => {
                let p = &mut m.session.project;
                p.rec_quantize = !p.rec_quantize;
                let (on, q) = (p.rec_quantize, p.q.name());
                m.session.dirty = true;
                m.configure();
                m.say(if on {
                    format!("rec quantize on ({q})")
                } else {
                    "rec quantize off".into()
                });
            }
        }
    }

    fn release(&self, m: &mut EngineModel, b: usize) {
        if b == 0 {
            m.ui.seq.bpm_window = false;
            m.ui.seq.bpm_fine = false;
            m.say(format!("BPM {}", tempo_text(m)));
        }
    }

    fn encoder(&self, m: &EngineModel) -> Option<&'static str> {
        Some(if m.ui.seq.bpm_window {
            "BPM"
        } else {
            "playhead"
        })
    }

    fn turn_encoder(&self, m: &mut EngineModel, dir: i32, shift: bool) {
        if m.ui.seq.bpm_window {
            let fine = m.ui.seq.bpm_fine;
            let now = m.session.project.sequence_bpm(current(m));
            m.set_bpm(if fine {
                now + dir as f64 * 0.1
            } else {
                now.round() + dir as f64
            });
            m.say(format!("BPM {}", tempo_text(m)));
        } else {
            move_playhead(m, dir, shift);
        }
    }

    fn push(&self, m: &mut EngineModel, _shift: bool) -> bool {
        if !m.ui.seq.bpm_window {
            m.say("hold B1 to set the BPM");
            return true;
        }
        m.ui.seq.bpm_fine = !m.ui.seq.bpm_fine;
        let fine = m.ui.seq.bpm_fine;
        m.say(if fine {
            "BPM encoder: decimals"
        } else {
            "BPM encoder: whole numbers"
        });
        true
    }

    fn minus_plus(&self, m: &mut EngineModel, dir: i32) -> bool {
        if m.ui.seq.bpm_window {
            self.turn_encoder(m, dir, false);
        } else {
            let t = m.t();
            let from = t.queued.unwrap_or(t.sequence) as i32;
            select(m, (from + dir).clamp(0, SEQUENCE_COUNT as i32 - 1) as usize);
        }
        true
    }

    fn pad(&self, m: &mut EngineModel, local: usize, _velocity: u8) -> PadUse {
        if pads_play(m) {
            return PadUse::Play;
        }
        select(m, m.bank * PADS + local);
        PadUse::Used
    }

    fn pad_look(&self, m: &EngineModel, local: usize) -> Option<PadLook> {
        (!pads_play(m)).then(|| seq_pad_look(m, local, current(m)))
    }

    fn data(&self, m: &EngineModel) -> ScreenData {
        let values = (0..3)
            .flat_map(|k| [(k, false), (k, true)])
            .filter_map(|(k, s)| {
                seq_knob(m, k, s).map(|knob| Value {
                    label: knob.label,
                    display: knob.display,
                    meter: knob.meter,
                    selected: false,
                    shift: s,
                })
            })
            .collect();
        ScreenData {
            page: if m.ui.seq.bpm_window { "BPM" } else { "SEQ" }.into(),
            values,
            grid: Some(lanes(m, current(m), 64, 16)),
            ..ScreenData::default()
        }
    }

    fn enter(&self, m: &mut EngineModel) {
        m.ui.seq.bpm_window = false;
    }

    fn leave(&self, m: &mut EngineModel) {
        m.ui.seq.sample_seq = false;
        m.ui.seq.bpm_window = false;
        m.ui.seq.bpm_fine = false;
    }
}

pub struct TcScreen;
pub static TIME_CORRECT: TcScreen = TcScreen;

fn tc_count(m: &EngineModel) -> String {
    if m.ui.seq.tc_all {
        "ALL pads".into()
    } else {
        let n = m.ui.seq.tc_pads.len();
        format!("{n} pad{}", if n == 1 { "" } else { "s" })
    }
}

fn do_time_correct(m: &mut EngineModel) {
    if !m.ui.seq.tc_all && m.ui.seq.tc_pads.is_empty() {
        m.say("pick pads to correct (or B2 all)");
        return;
    }
    let i = current(m);
    let pads: Vec<u8> = m.ui.seq.tc_pads.iter().copied().collect();
    let p = &m.session.project;
    let next = time_correct(
        &p.sequences[i],
        (!m.ui.seq.tc_all).then_some(pads.as_slice()),
        p.q,
        m.ui.seq.tc_shift as f64,
        p.swing,
        p.time_sig,
    );
    m.undo_point();
    m.session.project.sequences[i] = next;
    m.sequence_changed(i);
    let which = tc_count(m);
    let q = m.session.project.q.name();
    m.set_screen(ScreenId::Seq);
    m.say(format!("time corrected SEQ {}: {which} to {q}", i + 1));
}

impl Screen for TcScreen {
    fn title(&self, m: &EngineModel) -> String {
        format!("TIME CORRECT  SEQ {:02}", current(m) + 1)
    }

    fn body(&self, m: &EngineModel, out: &mut Vec<Line>) {
        let p = &m.session.project;
        out.push(Line::plain(format!(
            "Q {}  SHIFT {:+}  SWING {}%  {}",
            p.q.name(),
            m.ui.seq.tc_shift,
            p.swing,
            tc_count(m)
        )));
        out.push(Line::default());
        let seq = &p.sequences[current(m)];
        for row in (0..4).rev() {
            let mut spans = Vec::new();
            for col in 0..4 {
                let local = row * 4 + col;
                let pad = m.bank * PADS + local;
                let picked = m.ui.seq.tc_all || m.ui.seq.tc_pads.contains(&(pad as u8));
                let used = seq.events.iter().any(|e| e.pad as usize == pad);
                let name = m.sample_name(pad).unwrap_or("");
                let cell = super::view::fit(&format!("{} {name}", m.pad_label(pad)), 11);
                let span = Span::new(
                    cell,
                    if picked {
                        Tone::Black
                    } else if used {
                        Tone::Text
                    } else {
                        Tone::Faint
                    },
                );
                spans.push(if picked { span.on(Tone::Cyan) } else { span });
                spans.push(Span::new(" ", Tone::Text));
            }
            out.push(Line(spans));
        }
    }

    fn knob(&self, m: &EngineModel, k: usize, shift: bool) -> Option<Knob> {
        let p = &m.session.project;
        let sh = m.ui.seq.tc_shift;
        match (k, shift) {
            (0, false) => Some(q_knob(m)),
            (1, any) => Some(Knob::new(
                if any { "SHIFT FINE" } else { "SHIFT" },
                format!("{sh:+}"),
                (sh + SHIFT_MAX) as f64 / (2 * SHIFT_MAX) as f64,
            )),
            (2, false) => Some(Knob::new(
                "SWING",
                format!("{}%", p.swing),
                (p.swing - 50.0) / 25.0,
            )),
            _ => None,
        }
    }

    fn turn(&self, m: &mut EngineModel, k: usize, dir: i32, shift: bool) {
        match k {
            0 => step_q(m, dir),
            1 => {
                let step = if shift { 1 } else { 5 };
                m.ui.seq.tc_shift =
                    (m.ui.seq.tc_shift + dir as i64 * step).clamp(-SHIFT_MAX, SHIFT_MAX);
                let v = m.ui.seq.tc_shift;
                m.say(format!("shift {v} ticks"));
            }
            _ => {
                let p = &mut m.session.project;
                p.swing = (p.swing + dir as f64).clamp(50.0, 75.0);
                let v = p.swing;
                m.session.dirty = true;
                m.configure();
                m.say(format!("swing {v}% (also Note Repeat)"));
            }
        }
    }

    fn button(&self, m: &EngineModel, b: usize, _shift: bool) -> Option<Button> {
        Some(match b {
            0 => Button::new("CANCEL", false),
            1 => Button::new("ALL", m.ui.seq.tc_all),
            _ => Button::new("DO IT", false),
        })
    }

    fn press(&self, m: &mut EngineModel, b: usize, _shift: bool) {
        match b {
            0 => {
                m.set_screen(ScreenId::Seq);
                m.say("time correct cancelled");
            }
            1 => {
                m.ui.seq.tc_all = !m.ui.seq.tc_all;
                if !m.ui.seq.tc_all {
                    m.ui.seq.tc_pads.clear();
                }
                m.say(if m.ui.seq.tc_all {
                    "time correct: all pads, B3 Do It"
                } else {
                    "time correct: no pads"
                });
            }
            _ => do_time_correct(m),
        }
    }

    fn encoder(&self, _m: &EngineModel) -> Option<&'static str> {
        Some("Q")
    }

    fn turn_encoder(&self, m: &mut EngineModel, dir: i32, _shift: bool) {
        step_q(m, dir);
    }

    fn pad(&self, m: &mut EngineModel, local: usize, _velocity: u8) -> PadUse {
        let pad = (m.bank * PADS + local) as u8;
        m.ui.seq.tc_all = false;
        if !m.ui.seq.tc_pads.remove(&pad) {
            m.ui.seq.tc_pads.insert(pad);
        }
        let n = tc_count(m);
        m.say(format!("time correct: {n}"));
        PadUse::Used
    }

    fn pad_look(&self, m: &EngineModel, local: usize) -> Option<PadLook> {
        let pad = m.bank * PADS + local;
        let picked = m.ui.seq.tc_all || m.ui.seq.tc_pads.contains(&(pad as u8));
        let used = m.session.project.sequences[current(m)]
            .events
            .iter()
            .any(|e| e.pad as usize == pad);
        Some(PadLook {
            name: m.sample_name(pad).unwrap_or("").to_string(),
            color: if picked { Tone::Cyan } else { Tone::Blue },
            lit: picked || used,
            flash: if picked { 0.6 } else { 0.0 },
            selected: picked,
            muted: false,
            tags: String::new(),
        })
    }

    fn enter(&self, m: &mut EngineModel) {
        m.ui.seq.tc_pads.clear();
        m.ui.seq.tc_all = false;
        m.ui.seq.tc_shift = 0;
    }
}
