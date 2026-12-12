//! The graphical display's data for each screen, filled from the session, the kit and the
//! engine's status: waveform pages, Sample Record, Sequence Mode, Step Edit and the
//! Compressor here; lists, grids and name entry in `paint_lists`.

use mpc_core::control::Arrow;
use mpc_core::project::{BpmMode, Metronome};
use mpc_core::record::RecState;
use mpc_core::timing::{PPQ, ticks_per_bar};
use mpc_core::{DecayFrom, FilterType, PADS};

use super::EngineModel;
use super::params::db_meter;
use super::screen::{self, ScreenId};
use super::seq::current;
use crate::panel::gfx::{
    self, CompressorScreen, FilterKind, Focus, Icon, Ink, Knob, Lane, Level, Note, Overlay,
    PadIcons, Params, Popup, RecordScreen, SampleScreen, SequenceScreen, StepEditScreen, StepEvent,
    TabCell, Takeover, Transport,
};

pub fn screen(m: &EngineModel, shift: bool) -> Option<gfx::Screen> {
    let under = base(m, shift)?;
    Some(match popup(m) {
        Some(popup) => gfx::Screen::Popup {
            under: Box::new(under),
            popup,
        },
        None => under,
    })
}

/// What a held button, a running export or a pending confirmation shows over the page.
fn popup(m: &EngineModel) -> Option<Popup> {
    let box_ = |title: &str, value: String, icon: Icon, ink: Ink| {
        Some(Popup {
            title: title.into(),
            value,
            icon,
            ink,
        })
    };
    if let Some(pct) = super::song::export_percent(m) {
        return box_("Exporting", format!("{pct}%"), Icon::Save, Ink::Accent);
    }
    if m.screen == ScreenId::Project && m.ui.project.confirm_new {
        return box_("New Project?", "B3 Do It".into(), Icon::Project, Ink::Red);
    }
    if m.holds.is_down("taptempo") || m.screen == ScreenId::Seq && m.ui.seq.bpm_window {
        let bpm = m.t().bpm.max(1.0);
        return box_("Tempo", format!("{bpm:.1}"), Icon::Metronome, Ink::Green);
    }
    if m.holds.is_down("noterepeat") {
        return box_(
            "Note Repeat",
            m.division.name().into(),
            Icon::Note,
            Ink::Accent,
        );
    }
    if let Some((_, mpc_core::project::AutoParam::Mute)) = m.ui.erase_auto {
        return box_(
            "Erase Mutes",
            format!("SEQ {:02}?", super::seq::current(m) + 1),
            Icon::None,
            Ink::Red,
        );
    }
    if let Some(pad) = m.ui.erase_events {
        return box_(
            "Erase Events",
            format!("Pad {}?", m.pad_label(pad as usize)),
            Icon::None,
            Ink::Red,
        );
    }
    if m.copy.is_some() {
        return box_(
            "COPY to the pads you tap",
            m.pad_label(m.sel),
            Icon::None,
            Ink::Amber,
        );
    }
    if m.holds.is_down("erase") {
        return box_(
            "ERASE: tap a pad",
            super::coach::erase_target(m).into(),
            Icon::None,
            Ink::Red,
        );
    }
    None
}

fn base(m: &EngineModel, shift: bool) -> Option<gfx::Screen> {
    Some(match m.screen {
        ScreenId::Sample | ScreenId::Chop => gfx::Screen::Sample(sample(m, shift)),
        ScreenId::Record | ScreenId::InputConfig => gfx::Screen::Record(record(m, shift)),
        ScreenId::Seq => gfx::Screen::Sequence(sequence(m, shift)),
        ScreenId::StepEdit => gfx::Screen::StepEdit(step_edit(m, shift)),
        ScreenId::Compressor => gfx::Screen::Compressor(compressor(m, shift)),
        _ => return super::paint_lists::screen(m, shift),
    })
}

pub fn status(m: &EngineModel) -> gfx::Status {
    let t = m.t();
    gfx::Status {
        progress: (t.playing && t.length > 0.0).then(|| (t.tick / t.length).clamp(0.0, 1.0) as f32),
        battery: None,
        charging: false,
    }
}

fn ink_for(label: &str) -> Ink {
    match label {
        "LOOP" | "ZOOM:LOOP" => Ink::Blue,
        "ATTACK" => Ink::Amber,
        "DECAY" | "RELEASE" => Ink::Green,
        _ => Ink::Text,
    }
}

/// K1-K3 as the current screen (or Knob FX) has them.
pub fn params(m: &EngineModel, shift: bool, selected: Option<usize>) -> Params {
    let knobs = std::array::from_fn(|k| {
        screen::knob_for(m, k, shift).map(|knob| Knob {
            ink: ink_for(&knob.label),
            value: knob.display,
            takeover: match super::takeover::arrow(m, k, knob.meter as f64) {
                Some(Arrow::Up) => Takeover::Up,
                Some(Arrow::Down) => Takeover::Down,
                None => Takeover::Caught,
            },
            ..Knob::new(knob.label, knob.meter)
        })
    });
    let has_shift = (0..3).any(|k| screen::get(m.screen).knob(m, k, true).is_some());
    Params {
        knobs,
        selected,
        shift: has_shift && !shift,
        band: super::fx::knob_fx_on(m).then_some(Ink::Magenta),
    }
}

pub fn tabs(m: &EngineModel, shift: bool) -> [TabCell; 3] {
    std::array::from_fn(|b| match screen::button_for(m, b, shift) {
        Some(btn) => TabCell {
            label: btn.label,
            active: btn.active,
            pages: 0,
            page: 0,
        },
        None => TabCell::default(),
    })
}

/// The take so far as a waveform: each envelope point drawn as a peak up and down.
fn take_envelope(m: &EngineModel) -> Option<std::sync::Arc<mpc_core::Sample>> {
    let (env, frames) = m.sampling.as_ref()?.take_envelope(1024);
    if env.is_empty() {
        return None;
    }
    let wave: Vec<f32> = env.iter().flat_map(|&p| [p, -p]).collect();
    Some(std::sync::Arc::new(mpc_core::Sample {
        rate: (2 * 48_000 / frames.max(1)).max(1) as u32,
        l: wave.clone(),
        r: wave,
    }))
}

fn sample(m: &EngineModel, shift: bool) -> SampleScreen {
    let chop = m.screen == ScreenId::Chop;
    let pad = if chop { m.ui.chop.source } else { m.sel };
    let p = m.pad(pad);
    let wave = p.sample.and_then(|i| m.kit.samples.get(i)).cloned();
    let mut tabs = tabs(m, shift);
    if !chop && !shift && !m.note_repeat_engaged() {
        let pages = super::params::PAGES;
        let current = m.ui.sample.page;
        for (b, tab) in tabs.iter_mut().enumerate() {
            let on: Vec<usize> = (0..pages.len()).filter(|&i| pages[i].button == b).collect();
            tab.pages = on.len() as u8;
            tab.page = on.iter().position(|&i| i == current).unwrap_or(0) as u8;
        }
    }
    let span = p.end - p.start;
    let (slices, slice, slice_label) = if chop {
        let pts = &m.session.project.pads[pad].chop.points;
        let n = pts.len().max(1);
        (
            pts.iter().map(|x| p.start + x * span).collect(),
            Some(m.ui.chop.slice),
            Some(format!("{}/{n}", m.ui.chop.slice + 1)),
        )
    } else {
        (Vec::new(), None, None)
    };
    let page = super::sample::page(m).name;
    let overlay = match (chop, page) {
        (false, "AMP ENV") => Overlay::Envelope {
            attack: (p.amp_attack / 127.0) as f32,
            decay: (p.amp_decay / 127.0) as f32,
            from_start: p.amp_decay_from == DecayFrom::Start,
        },
        (false, "FILTER") | (false, "FILT ENV") => Overlay::Filter {
            cutoff: (p.cutoff / 127.0) as f32,
            reso: (p.reso / 127.0) as f32,
            kind: match p.filter_type {
                FilterType::Off => FilterKind::Off,
                FilterType::Classic => FilterKind::Classic,
                FilterType::Lpf2 | FilterType::Lpf4 => FilterKind::Low,
                FilterType::Hpf2 | FilterType::Hpf4 => FilterKind::High,
                FilterType::Bpf2 | FilterType::Bpf4 => FilterKind::Band,
            },
        },
        _ => Overlay::None,
    };
    let focus = match m.ui.sample.focus {
        0 => Focus::Start,
        1 => Focus::End,
        _ => Focus::Loop,
    };
    let selected = (!chop).then_some(m.ui.sample.sel.0);
    SampleScreen {
        status: status(m),
        tabs,
        pad: m.pad_label(pad),
        name: m.sample_name(pad).unwrap_or("").to_string(),
        icons: PadIcons {
            note_on: p.note_on,
            reverse: p.reverse,
            looped: p.looping,
            levels: mpc_core::levels::from_project(&m.session.project).1.on,
        },
        slice_label,
        wave,
        muted: p.mute,
        start: p.start,
        end: p.end,
        loop_at: p
            .looping
            .then_some(if p.loop_lock { p.start } else { p.loop_point }),
        zoom: m.ui.sample.zoom.map(|z| z as f32),
        focus,
        slices,
        slice,
        playhead: m.controller().and_then(|c| c.status().playhead(pad)),
        level: db_meter(p.volume_db) as f32,
        pan: (p.pan / 50.0) as f32,
        overlay,
        params: params(m, shift, selected),
    }
}

fn record(m: &EngineModel, shift: bool) -> RecordScreen {
    let r = &m.ui.record;
    let state = m.sampling.as_ref().map_or(RecState::Idle, |s| s.state());
    let seconds = m.sampling.as_ref().map_or(0.0, |s| {
        let st = s.status();
        st.recorded_frames as f32 / st.rate.max(1) as f32
    });
    let mono = m
        .sampling
        .as_ref()
        .is_some_and(|s| s.status().open.is_some_and(|(_, ch)| ch == 1));
    let level = Level {
        level: r.peak.min(1.0),
        peak: r.hold.min(1.0),
        clip: r.clipped,
    };
    RecordScreen {
        status: status(m),
        monitor: format!("{:?}", r.monitor),
        speaker_off: super::record::speaker_off(m),
        above_threshold: r.peak as f64 >= 10f64.powf(r.threshold_db / 20.0),
        state: match state {
            RecState::Armed => gfx::RecState::Armed,
            RecState::Recording => gfx::RecState::Recording,
            _ => gfx::RecState::Waiting,
        },
        seconds,
        take: (state == RecState::Recording)
            .then(|| take_envelope(m))
            .flatten(),
        left: level,
        right: (!mono).then_some(level),
        threshold_db: r.threshold_db as f32,
        input: super::record::input_line(m),
        notice: super::record::notice(m),
        footnote: super::record::footnote(m),
        params: params(m, shift, None),
    }
}

fn transport(m: &EngineModel) -> Transport {
    let t = m.t();
    if t.count_in {
        let (beat, of) = m.count_in_beat();
        Transport::CountIn { beat, of }
    } else if t.recording {
        Transport::Recording
    } else if t.armed {
        Transport::Armed
    } else if t.playing {
        Transport::Playing
    } else {
        Transport::Stopped
    }
}

fn position(m: &EngineModel) -> (u32, u32, u32) {
    let t = m.t();
    let p = &m.session.project;
    let tpb = ticks_per_bar(p.time_sig).max(1);
    let beat = (PPQ * 4 / p.time_sig[1].max(1)).max(1);
    let tick = if t.count_in {
        0
    } else {
        t.tick.max(0.0) as u32
    };
    (tick / tpb + 1, tick % tpb / beat + 1, tick % beat)
}

const LANE_INKS: [Ink; 4] = [Ink::Blue, Ink::Green, Ink::Amber, Ink::Magenta];

fn sequence(m: &EngineModel, shift: bool) -> SequenceScreen {
    let p = &m.session.project;
    let i = current(m);
    let seq = &p.sequences[i];
    let t = m.t();
    let mut pads: Vec<u8> = seq.events.iter().map(|e| e.pad).collect();
    pads.sort_unstable();
    pads.dedup();
    let lanes = pads
        .iter()
        .enumerate()
        .map(|(n, &pad)| Lane {
            label: m.pad_label(pad as usize),
            ink: LANE_INKS[n % LANE_INKS.len()],
            notes: seq
                .events
                .iter()
                .filter(|e| e.pad == pad)
                .map(|e| Note {
                    tick: e.tick,
                    velocity: e.vel,
                })
                .collect(),
        })
        .collect();
    SequenceScreen {
        status: status(m),
        bpm: p.sequence_bpm(i),
        bpm_mode: if p.bpm_mode == BpmMode::Seq {
            "SEQ"
        } else {
            "GBL"
        }
        .into(),
        rec_quant: p.rec_quantize,
        name: format!("Sequence {:02}", i + 1),
        time_sig: format!("{}/{}", p.time_sig[0], p.time_sig[1]),
        metronome: match p.metronome {
            Metronome::Off => "Off",
            Metronome::On => "On",
            Metronome::Record => "Rec",
        }
        .into(),
        count_in: p.count_in,
        transport: transport(m),
        position: position(m),
        ticks_per_bar: ticks_per_bar(p.time_sig),
        beats_per_bar: p.time_sig[0],
        bars: seq.bars,
        playhead_tick: (t.playing && t.sequence == i).then_some(t.tick.max(0.0) as u32),
        lanes,
        queued: t
            .queued
            .filter(|q| t.playing && *q != t.sequence)
            .map(|q| format!("Seq {:02}", q + 1)),
        params: params(m, shift, None),
    }
}

fn step_edit(m: &EngineModel, shift: bool) -> StepEditScreen {
    let p = &m.session.project;
    let i = current(m);
    let seq = &p.sequences[i];
    let tpb = ticks_per_bar(p.time_sig).max(1);
    let beat = (PPQ * 4 / p.time_sig[1].max(1)).max(1);
    let lo = m.ui.step.step * p.q.ticks();
    let events: Vec<StepEvent> = seq
        .events
        .iter()
        .map(|e| StepEvent {
            pad: m.pad_label(e.pad as usize),
            time: format!(
                "{:03}:{:02}:{:03}",
                e.tick / tpb + 1,
                e.tick % tpb / beat + 1,
                e.tick % beat
            ),
            velocity: e.vel,
        })
        .collect();
    let on_step: Vec<usize> = (0..seq.events.len())
        .filter(|&x| seq.events[x].tick >= lo && seq.events[x].tick < lo + p.q.ticks())
        .collect();
    let selected = on_step
        .get(m.ui.step.pick.min(on_step.len().saturating_sub(1)))
        .copied();
    StepEditScreen {
        status: status(m),
        bpm: p.sequence_bpm(i),
        name: format!("Sequence {:02}", i + 1),
        position: (lo / tpb + 1, lo % tpb / beat + 1, lo % beat),
        top: selected.unwrap_or(0).saturating_sub(2),
        events,
        selected,
        params: params(m, shift, None),
    }
}

fn compressor(m: &EngineModel, shift: bool) -> CompressorScreen {
    let c = &m.session.fx.compressor;
    let level = |l: f32, h: f32| Level {
        level: l.min(1.0),
        peak: h.min(1.0),
        clip: false,
    };
    CompressorScreen {
        status: status(m),
        color: c.color,
        bypass: c.bypass,
        input: [
            level(m.meter.level.0, m.meter.hold.0),
            level(m.meter.level.1, m.meter.hold.1),
        ],
        reduction_db: m.controller().map_or(0.0, |c| c.status().reduction_db()) as f32,
        amount: c.amount as f32,
        params: params(m, shift, None),
    }
}

/// The pads of the current bank, for grids.
pub fn bank_pads(m: &EngineModel) -> std::ops::Range<usize> {
    m.bank * PADS..m.bank * PADS + PADS
}
