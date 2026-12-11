//! The panel's picture of the engine: display text, pads, lights, dials, meters, transport.

use std::collections::BTreeMap;

use mpc_core::levels;
use mpc_core::project::{BpmMode, Metronome};
use mpc_core::timing::{PPQ, ticks_per_bar};
use mpc_core::{PADS, Warp};

use super::EngineModel;
use super::screen::{self, ScreenId};
use crate::panel::model::{
    DialLook, Display, Light, Line, Meters, PadLook, PanelView, Span, Tab, Tone, Transport,
    TransportState,
};

pub const COLS: usize = 48;
pub const ROWS: usize = 12;

pub fn build(m: &EngineModel) -> PanelView {
    let shift = m.shift();
    let s = screen::get(m.screen);
    let mut data = s.data(m);
    data.screen = m.screen.id();
    PanelView {
        display: display(m, shift),
        pads: std::array::from_fn(|i| pad_look(m, i)),
        lights: lights(m, shift),
        dials: dials(m, shift),
        meters: meters(m),
        transport: transport(m),
        bank: m.bank as u8,
        shift,
        power: m.controller().is_some(),
        project: format!(
            "{}{}",
            m.session.project.name,
            if m.session.dirty { " *" } else { "" }
        ),
        status: m.session.message.clone(),
        screen: data,
        gfx: None,
    }
}

/// Text cut or padded to `width` characters.
pub fn fit(text: &str, width: usize) -> String {
    let mut s: String = text.chars().take(width).collect();
    let n = s.chars().count();
    s.extend(std::iter::repeat_n(' ', width - n));
    s
}

fn display(m: &EngineModel, shift: bool) -> Display {
    let s = screen::get(m.screen);
    let title = s.title(m);
    let mut flags: Vec<(String, Tone)> = Vec::new();
    if m.copy.is_some() {
        flags.push(("COPY".into(), Tone::Red));
    }
    if m.holds.is_down("erase") {
        flags.push(("ERASE".into(), Tone::Red));
    }
    if m.mute_mode {
        flags.push(("MUTE".into(), Tone::Yellow));
    }
    if m.note_repeat {
        flags.push((format!("NR {}", m.division.name()), Tone::Cyan));
    }
    if m.holds.is_down("taptempo") {
        flags.push((format!("{:.1} BPM", m.t().bpm.max(1.0)), Tone::Green));
    }
    if shift {
        flags.push(("SHIFT".into(), Tone::Red));
    }
    let flag_text: usize = flags.iter().map(|(t, _)| t.chars().count() + 3).sum();
    let room = COLS.saturating_sub(flag_text);
    let mut head = vec![Span::new(fit(&title, room), Tone::Yellow).bold()];
    for (text, tone) in flags {
        head.push(Span::new(" ", Tone::Text));
        head.push(Span::new(format!(" {text} "), Tone::White).on(tone).bold());
    }
    let mut lines = vec![Line(head)];
    let mut body = Vec::new();
    s.body(m, &mut body);
    body.truncate(ROWS - 2);
    lines.extend(body);
    while lines.len() < ROWS - 1 {
        lines.push(Line::default());
    }
    lines.push(knob_row(m, shift));
    let tabs = std::array::from_fn(|b| match screen::button_for(m, b, shift) {
        Some(btn) => Tab {
            label: btn.label,
            active: btn.active,
        },
        None => Tab::default(),
    });
    Display {
        tabs,
        cols: COLS,
        rows: ROWS,
        lines,
    }
}

fn knob_row(m: &EngineModel, shift: bool) -> Line {
    let w = COLS / 3;
    let mut spans = Vec::new();
    for k in 0..3 {
        match screen::knob_for(m, k, shift) {
            Some(knob) => {
                let value = fit(&knob.display, 7.min(w - 2));
                let value = value.trim_end();
                let room = w - 1 - value.chars().count();
                let label = fit(&knob.label, room);
                let sel = m.ui.menus.knob_sel == k;
                let span = Span::new(format!("{label}{value} "), Tone::Text);
                spans.push(if sel { span.bold() } else { span });
            }
            None => spans.push(Span::new(fit("", w), Tone::Dim)),
        }
    }
    Line(spans)
}

fn pad_look(m: &EngineModel, local: usize) -> PadLook {
    let s = screen::get(m.screen);
    if let Some(look) = s.pad_look(m, local) {
        return look;
    }
    let abs = m.bank * PADS + local;
    let six = levels::from_project(&m.session.project).1;
    let source = if six.on { six.pad } else { abs };
    let p = m.pad(source);
    let name = m.sample_name(source).unwrap_or("").to_string();
    let mut tags = String::new();
    if p.mute {
        tags.push('M');
    }
    if p.looping {
        tags.push('L');
    }
    if p.reverse {
        tags.push('R');
    }
    if p.note_on {
        tags.push('H');
    }
    let marked = m.copy.as_ref().is_some_and(|c| c.to.contains(&abs));
    let colour = if marked {
        Tone::Red
    } else if m.mute_mode {
        if p.mute { Tone::Red } else { Tone::Yellow }
    } else {
        Tone::Blue
    };
    let age = m.now - m.flash[abs];
    let flash = if (0.0..super::FLASH).contains(&age) {
        (1.0 - age / super::FLASH) as f32
    } else if m.controller().is_some_and(|c| c.status().sounding(abs)) {
        0.5
    } else {
        0.0
    };
    PadLook {
        name,
        color: colour,
        lit: m.kit.pads[source].sample.is_some() || marked || m.mute_mode,
        flash,
        selected: abs == m.sel,
        muted: p.mute,
        tags,
    }
}

fn lights(m: &EngineModel, shift: bool) -> BTreeMap<&'static str, Light> {
    let mut l = BTreeMap::new();
    let t = m.t();
    let sel = m.pad(m.sel);
    let six = levels::from_project(&m.session.project).1;
    let mode = match m.screen {
        ScreenId::Sample | ScreenId::Chop | ScreenId::InputConfig | ScreenId::Browser => {
            Some("sample")
        }
        ScreenId::Seq | ScreenId::StepEdit | ScreenId::TimeCorrect => Some("seq"),
        ScreenId::PadFx | ScreenId::FlexBeat => Some("padfx"),
        ScreenId::FxSelect => Some("knobfx"),
        ScreenId::Record | ScreenId::Resample => Some("samplerecord"),
        _ => None,
    };
    if let Some(mode) = mode {
        l.insert(mode, Light::Lit);
    }
    let sample_mode = matches!(m.screen, ScreenId::Sample | ScreenId::Chop);
    for (id, on) in [
        ("shift", shift),
        ("chop", m.screen == ScreenId::Chop),
        ("loop", sel.looping),
        ("mute", m.mute_mode),
        ("16levels", six.on),
        ("noterepeat", m.note_repeat),
        ("erase", m.holds.is_down("erase") || m.copy.is_some()),
        ("padbank", m.holds.is_down("padbank")),
        ("taptempo", m.holds.is_down("taptempo")),
        ("knobfx", super::fx::knob_fx_on(m)),
        ("seqrecord", t.armed || t.count_in || t.recording),
        ("play", t.playing),
    ] {
        if on {
            l.insert(id, Light::Lit);
        }
    }
    if !sample_mode {
        for id in ["chop", "loop", "16levels"] {
            l.insert(id, Light::Dead);
        }
    }
    for k in 0..3 {
        let id = ["k1", "k2", "k3"][k];
        if screen::knob_for(m, k, shift).is_none() {
            l.insert(id, Light::Dead);
        }
        let b = ["b1", "b2", "b3"][k];
        match screen::button_for(m, b_index(b), shift) {
            None => {
                l.insert(b, Light::Dead);
            }
            Some(btn) if btn.active => {
                l.insert(b, Light::Lit);
            }
            _ => {}
        }
    }
    if screen::get(m.screen).encoder(m).is_none() && !m.holds.is_down("taptempo") {
        l.insert("encoder", Light::Dead);
    }
    l
}

fn b_index(id: &str) -> usize {
    usize::from(id.as_bytes()[1] - b'1')
}

fn dials(m: &EngineModel, shift: bool) -> BTreeMap<&'static str, DialLook> {
    let mut d = BTreeMap::new();
    for k in 0..3 {
        let look = match screen::knob_for(m, k, shift) {
            Some(knob) => DialLook {
                label: knob.label,
                display: knob.display,
                value: knob.meter,
                active: m.ui.menus.knob_sel == k,
            },
            None => DialLook::default(),
        };
        d.insert(["k1", "k2", "k3"][k], look);
    }
    let v = m.session.project.main_volume;
    d.insert(
        "mainvolume",
        DialLook {
            label: "MAIN VOL".into(),
            display: format!("{:.0}%", v * 100.0),
            value: v as f32,
            active: false,
        },
    );
    d.insert("fader", super::menus::fader_look(m));
    let encoder = if m.holds.is_down("taptempo") {
        Some("BPM")
    } else {
        screen::get(m.screen).encoder(m)
    };
    d.insert(
        "encoder",
        DialLook {
            label: encoder.unwrap_or("").into(),
            ..DialLook::default()
        },
    );
    d
}

fn meters(m: &EngineModel) -> Meters {
    let input = super::record::input_level(m);
    if let Some(level) = input {
        let r = &m.ui.record;
        return Meters {
            left: level,
            right: level,
            input,
            hold_left: r.hold.min(1.0),
            hold_right: r.hold.min(1.0),
            clip: r.clipped,
        };
    }
    Meters {
        left: m.meter.level.0.min(1.0),
        right: m.meter.level.1.min(1.0),
        input,
        hold_left: m.meter.hold.0.min(1.0),
        hold_right: m.meter.hold.1.min(1.0),
        clip: m.now - m.meter.clip_at < super::PEAK_HOLD,
    }
}

/// "001.01.000": bar, beat, tick of the playhead.
pub fn position(m: &EngineModel) -> String {
    let t = m.t();
    let p = &m.session.project;
    let tpb = ticks_per_bar(p.time_sig) as f64;
    let beat = (PPQ * 4 / p.time_sig[1].max(1)) as f64;
    let tick = if t.count_in { 0.0 } else { t.tick.max(0.0) };
    let bar = (tick / tpb).floor();
    let in_bar = tick - bar * tpb;
    format!(
        "{:03}.{:02}.{:03}",
        bar as u64 + 1,
        (in_bar / beat).floor() as u64 + 1,
        (in_bar % beat) as u64
    )
}

fn transport(m: &EngineModel) -> Transport {
    let t = m.t();
    let state = if m.controller().is_none() {
        TransportState::Stopped
    } else if t.count_in {
        let (beat, of) = m.count_in_beat();
        TransportState::CountIn { beat, of }
    } else if t.recording {
        TransportState::Recording
    } else if t.armed {
        TransportState::Armed
    } else if t.playing {
        TransportState::Playing
    } else {
        TransportState::Stopped
    };
    let p = &m.session.project;
    let bpm = if t.bpm > 0.0 {
        t.bpm
    } else {
        p.sequence_bpm(t.sequence)
    };
    let next = t
        .queued
        .filter(|&q| q != t.sequence)
        .map_or(String::new(), |q| format!(" > {:02}", q + 1));
    let mut sequence = format!("Seq {:02}{next}", t.sequence + 1);
    if let Some(pos) = m.controller().and_then(|c| c.status().song_pos()) {
        sequence = format!("Song {}  {sequence}", pos + 1);
    }
    let metro = match p.metronome {
        Metronome::Off => "",
        Metronome::On => "  Click",
        Metronome::Record => "  Click Rec",
    };
    Transport {
        state,
        position: position(m),
        sequence,
        bpm: format!(
            "{bpm:.1} BPM{}{metro}{}",
            if p.bpm_mode == BpmMode::Seq {
                " SEQ"
            } else {
                ""
            },
            if p.count_in { "  1234" } else { "" }
        ),
    }
}

/// The warp of a pad, as the Tune page shows it.
pub fn warp_text(w: Warp) -> String {
    match w {
        Warp::Off => "OFF".into(),
        Warp::Seq => "SEQ".into(),
        Warp::Percent(p) => format!("{p:.0}%"),
    }
}
