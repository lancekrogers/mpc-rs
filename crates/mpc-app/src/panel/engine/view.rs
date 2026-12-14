//! The panel's picture of the engine: display text, pads, lights, dials, meters, transport.

use std::collections::BTreeMap;

use mpc_core::levels;
use mpc_core::project::{BpmMode, Metronome};
use mpc_core::timing::{PPQ, ticks_per_bar};
use mpc_core::{PADS, Warp};

use super::EngineModel;
use super::screen::{self, ScreenId};
use crate::panel::model::{
    DialLook, Light, Meters, PadLook, PanelView, Tone, Transport, TransportState,
};

pub fn build(m: &EngineModel) -> PanelView {
    let shift = m.shift();
    PanelView {
        pads: std::array::from_fn(|i| pad_look(m, i)),
        lights: lights(m, shift),
        dials: dials(m, shift),
        meters: meters(m),
        transport: transport(m),
        bank: m.bank as u8,
        shift,
        blink: blink_phase(m.now),
        coach: super::coach::line(m),
        power: m.controller().is_some(),
        project: format!(
            "{}{}",
            m.session.project.name,
            if m.session.dirty { " *" } else { "" }
        ),
        status: m.session.message.clone(),
        badges: if m.session.read_only {
            vec!["read-only".into()]
        } else if m.session.dir.is_none() {
            vec!["not saved: no project folder".into()]
        } else {
            Vec::new()
        },
        rows: screen::get(m.screen).rows(m),
        gfx: super::paint::screen(m, shift),
        display: Default::default(),
        sheet: super::big::sheet(m),
        pads_dim: asking(m),
        learn: super::learn::view(m),
    }
}

/// A pop-up asks a question: the device dims the pads under it.
fn asking(m: &EngineModel) -> bool {
    m.ui.erase_events.is_some()
        || m.ui.erase_auto.is_some()
        || m.screen == ScreenId::Project && m.ui.project.confirm_new
        || super::song::export_percent(m).is_some()
}

/// Seconds a blinking light stays lit, then unlit.
pub const BLINK: f64 = 0.25;

pub fn blink_phase(now: f64) -> bool {
    (now / BLINK).floor() as i64 % 2 == 0
}

/// Something on the panel blinks: the window keeps drawing.
pub fn blinking(m: &EngineModel) -> bool {
    lights(m, m.shift()).values().any(|l| *l == Light::Blink)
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
    let muted = p.mute || m.controller().is_some_and(|c| c.status().muted(source));
    let name = m.sample_name(source).unwrap_or("").to_string();
    let mut tags = String::new();
    if muted {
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
        if muted { Tone::Red } else { Tone::Yellow }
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
        muted,
        tags,
        level: None,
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
    if m.screen == ScreenId::Seq && super::seq::pads_play(m) {
        l.insert("seq", Light::Blink);
        l.insert("sample", Light::Blink);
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
        ("seqrecord", t.recording && !t.count_in),
        ("play", t.playing),
    ] {
        if on {
            l.insert(id, Light::Lit);
        }
    }
    if super::latch::armed(m).is_some() {
        l.insert("erase", Light::Blink);
    }
    if t.count_in || (t.armed && !t.recording) {
        l.insert("seqrecord", Light::Blink);
    }
    match super::record::state(m) {
        mpc_core::record::RecState::Armed => {
            l.insert("samplerecord", Light::Blink);
        }
        mpc_core::record::RecState::Recording => {
            l.insert("samplerecord", Light::Lit);
        }
        _ => {}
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
                value: super::takeover::knob_position(m, k, knob.meter),
                active: m.ui.menus.knob_sel == k,
                led: None,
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
            led: None,
        },
    );
    d.insert("fader", super::menus::fader_look(m));
    let encoder = if m.holds.is_down("taptempo") {
        Some("BPM")
    } else {
        screen::get(m.screen).encoder(m)
    };
    let mp = minus_plus(m).filter(|_| encoder != Some("BPM"));
    let label = match (encoder, mp) {
        (Some(e), Some(mp)) => format!("{e}  -/+ {mp}"),
        (Some(e), None) => e.to_string(),
        (None, Some(mp)) => format!("-/+ {mp}"),
        (None, None) => String::new(),
    };
    d.insert(
        "encoder",
        DialLook {
            label,
            ..DialLook::default()
        },
    );
    d
}

/// What -/+ change here, in words.
pub fn minus_plus(m: &EngineModel) -> Option<String> {
    if m.note_repeat {
        return Some("rates".into());
    }
    let word = match m.screen {
        ScreenId::Seq if m.ui.seq.bpm_window => Some("BPM"),
        ScreenId::Seq => Some("sequence"),
        ScreenId::Name => Some("cursor"),
        ScreenId::Settings if m.ui.settings.picking.is_none() => Some("value"),
        ScreenId::MidiConfig => Some("value"),
        s if screen::get(s).rows(m).is_some() => Some("move"),
        _ => None,
    };
    if let Some(w) = word {
        return Some(w.into());
    }
    let (k, shift) = if m.screen == ScreenId::Sample {
        m.ui.sample.sel
    } else {
        (m.ui.menus.knob_sel, false)
    };
    if let Some(knob) = screen::knob_for(m, k, shift) {
        return Some(format!("K{} {}", k + 1, knob.label));
    }
    None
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
    let take = super::record::state(m);
    let state = if take == mpc_core::record::RecState::Recording && !t.recording {
        TransportState::Sampling {
            seconds: super::record::take_seconds(m),
        }
    } else if take == mpc_core::record::RecState::Armed && !t.recording {
        TransportState::SampleArmed
    } else if m.controller().is_none() {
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
