//! Sample Record (K1 source, K2 length, K3 threshold, B1 monitor; a pad tap records onto it,
//! a second tap or STOP stops, SAMPLE RECORD stops and goes to Sample Mode with the take),
//! Input Config (SHIFT+SAMPLE: the same settings, B3 closes) and Resample (SHIFT+PAD 11: the
//! current sequence rendered onto a tapped pad).

use mpc_audio::Source;
use mpc_core::PADS;
use mpc_core::record::{RecConfig, RecState, THRESHOLD_MIN_DB};

use super::EngineModel;
use super::screen::{Button, Knob, PadUse, Screen, ScreenId};
use crate::panel::data::{ScreenData, Value};
use crate::panel::model::{Line, PadLook, Span, Tone};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Monitor {
    #[default]
    Off,
    Auto,
    On,
}

#[derive(Debug)]
pub struct RecordUi {
    pub threshold_db: f64,
    pub source: Source,
    pub monitor: Monitor,
    pub peak: f32,
    pub hold: f32,
    pub clipped: bool,
    /// The pad a take is going to.
    pub target: Option<usize>,
}

impl Default for RecordUi {
    fn default() -> Self {
        Self {
            threshold_db: THRESHOLD_MIN_DB,
            source: Source::Input,
            monitor: Monitor::Off,
            peak: 0.0,
            hold: 0.0,
            clipped: false,
            target: None,
        }
    }
}

fn no_input(m: &mut EngineModel) -> bool {
    if m.sampling.is_none() {
        m.say("sampling is off: no input device was opened");
        return true;
    }
    false
}

fn state(m: &EngineModel) -> RecState {
    m.sampling.as_ref().map_or(RecState::Idle, |s| s.state())
}

fn busy(m: &EngineModel) -> bool {
    matches!(state(m), RecState::Armed | RecState::Recording)
}

fn monitor_wanted(m: &EngineModel) -> bool {
    match m.ui.record.monitor {
        Monitor::Off => false,
        Monitor::On => true,
        Monitor::Auto => busy(m),
    }
}

fn apply_monitor(m: &mut EngineModel) {
    let on = monitor_wanted(m) && m.ui.record.source == Source::Input;
    if let Some(s) = m.sampling.as_mut()
        && let Err(e) = s.set_monitor(on)
    {
        m.say(format!("monitor: {e}"));
    }
}

/// Every tick: the input meter, and Auto monitoring following the take.
pub fn tick(m: &mut EngineModel) {
    if m.sampling.is_none() {
        return;
    }
    let open = matches!(m.screen, ScreenId::Record | ScreenId::InputConfig);
    if (open || busy(m))
        && let Some(s) = m.sampling.as_mut()
    {
        let r = s.meter();
        m.ui.record.peak = r.peak.max(m.ui.record.peak * 0.6);
        m.ui.record.hold = r.hold;
        m.ui.record.clipped = r.clipped;
    }
    if m.ui.record.monitor == Monitor::Auto {
        apply_monitor(m);
    }
}

/// The input level while sampling, in place of the output meters.
pub fn input_level(m: &EngineModel) -> Option<f32> {
    let open = matches!(m.screen, ScreenId::Record | ScreenId::InputConfig);
    (m.sampling.is_some() && (open || busy(m))).then_some(m.ui.record.peak.min(1.0))
}

fn threshold_text(db: f64) -> String {
    if db <= THRESHOLD_MIN_DB {
        "OFF".into()
    } else {
        format!("{db:.0}dB")
    }
}

fn source_text(m: &EngineModel) -> String {
    match m.ui.record.source {
        Source::Resample => "RESAMPLE".into(),
        Source::Input => m
            .sampling
            .as_ref()
            .and_then(|s| s.status().input)
            .unwrap_or_else(|| "INPUT".into()),
    }
}

fn settings_knob(m: &EngineModel, k: usize) -> Option<Knob> {
    let r = &m.ui.record;
    Some(match k {
        0 => Knob::new(
            "SOURCE",
            source_text(m),
            if r.source == Source::Resample {
                1.0
            } else {
                0.0
            },
        ),
        1 => Knob::new("LENGTH", "FREE", 0.0),
        _ => Knob::new(
            "THRESHOLD",
            threshold_text(r.threshold_db),
            (r.threshold_db - THRESHOLD_MIN_DB) / -THRESHOLD_MIN_DB,
        ),
    })
}

fn turn_setting(m: &mut EngineModel, k: usize, dir: i32) {
    if no_input(m) {
        return;
    }
    match k {
        0 => {
            let source = if dir > 0 {
                Source::Resample
            } else {
                Source::Input
            };
            m.ui.record.source = source;
            if let Some(s) = m.sampling.as_mut()
                && let Err(e) = s.set_source(source)
            {
                m.say(format!("source: {e}"));
                return;
            }
            apply_monitor(m);
            let t = source_text(m);
            m.say(format!("source {t}"));
        }
        1 => m.say("Rec Length Seq is not in this app yet: takes run free until stopped"),
        _ => {
            let db = (m.ui.record.threshold_db + dir as f64).clamp(THRESHOLD_MIN_DB, 0.0);
            m.ui.record.threshold_db = db;
            if let Some(s) = m.sampling.as_mut() {
                s.set_config(RecConfig {
                    threshold_db: db,
                    ..RecConfig::default()
                });
            }
            m.say(format!("threshold {}", threshold_text(db)));
        }
    }
}

fn monitor_button(m: &mut EngineModel) {
    if no_input(m) {
        return;
    }
    m.ui.record.monitor = match m.ui.record.monitor {
        Monitor::Off => Monitor::Auto,
        Monitor::Auto => Monitor::On,
        Monitor::On => Monitor::Off,
    };
    apply_monitor(m);
    let name = monitor_name(m.ui.record.monitor);
    m.say(format!("monitor {name}"));
}

fn monitor_name(mon: Monitor) -> &'static str {
    match mon {
        Monitor::Off => "OFF",
        Monitor::Auto => "AUTO",
        Monitor::On => "ON",
    }
}

fn meter_line(m: &EngineModel) -> Line {
    let r = &m.ui.record;
    let width = 32;
    let filled = ((r.peak.min(1.0)) * width as f32) as usize;
    let mark = if r.threshold_db <= THRESHOLD_MIN_DB {
        None
    } else {
        let lin = 10f64.powf(r.threshold_db / 20.0);
        Some(((lin * width as f64) as usize).min(width - 1))
    };
    let mut spans = vec![Span::new("IN ", Tone::Dim)];
    for i in 0..width {
        let span = if Some(i) == mark {
            Span::new("|", Tone::Yellow).bold()
        } else if i < filled {
            Span::new(
                "#",
                if r.clipped && i + 2 >= width {
                    Tone::Red
                } else {
                    Tone::Green
                },
            )
        } else {
            Span::new(".", Tone::Faint)
        };
        spans.push(span);
    }
    Line(spans)
}

/// SAMPLE RECORD: opens the page; while a take runs it stops it and lands in Sample Mode
/// with the take's pad selected.
pub fn sample_record_button(m: &mut EngineModel) {
    if m.screen == ScreenId::Record && busy(m) {
        let pad = m.ui.record.target;
        stop_take(m);
        if let Some(p) = pad {
            m.sel = p;
            m.bank = p / PADS;
        }
        m.set_screen(ScreenId::Sample);
        return;
    }
    m.set_screen(ScreenId::Record);
    if m.sampling.is_none() {
        m.say("SAMPLE RECORD: no input device was opened, nothing can record");
    }
}

/// STOP while a take runs: it stops and is stored on its pad.
pub fn stop_take(m: &mut EngineModel) {
    if !busy(m) {
        return;
    }
    if let Some(s) = m.sampling.as_mut() {
        s.stop();
    }
    if m.ui.record.monitor == Monitor::Auto {
        apply_monitor(m);
    }
    m.say("take stopped");
}

pub struct RecordScreen;
pub static RECORD: RecordScreen = RecordScreen;

impl Screen for RecordScreen {
    fn title(&self, m: &EngineModel) -> String {
        let s = match state(m) {
            RecState::Armed => " ARMED",
            RecState::Recording => " RECORDING",
            _ => "",
        };
        format!("SAMPLE RECORD{s}")
    }

    fn body(&self, m: &EngineModel, out: &mut Vec<Line>) {
        let r = &m.ui.record;
        out.push(Line::plain(format!(
            "SOURCE {}  MONITOR {}",
            source_text(m),
            monitor_name(r.monitor)
        )));
        out.push(Line::default());
        out.push(meter_line(m));
        out.push(Line::default());
        let line = match (state(m), m.sampling.as_ref()) {
            (_, None) => "no input device was opened".to_string(),
            (RecState::Armed, _) => "waiting for the threshold...".into(),
            (RecState::Recording, Some(s)) => {
                let st = s.status();
                format!(
                    "recording to {}: {:.1}s",
                    m.pad_label(st.target_pad),
                    st.recorded_frames as f64 / st.rate.max(1) as f64
                )
            }
            _ => "tap a pad to record onto it".into(),
        };
        out.push(Line(vec![Span::new(line, Tone::Text).bold()]));
    }

    fn knob(&self, m: &EngineModel, k: usize, shift: bool) -> Option<Knob> {
        (!shift).then(|| settings_knob(m, k)).flatten()
    }

    fn turn(&self, m: &mut EngineModel, k: usize, dir: i32, _shift: bool) {
        turn_setting(m, k, dir);
    }

    fn button(&self, m: &EngineModel, b: usize, _shift: bool) -> Option<Button> {
        (b == 0).then(|| {
            Button::new(
                format!("MON {}", monitor_name(m.ui.record.monitor)),
                m.ui.record.monitor != Monitor::Off,
            )
        })
    }

    fn press(&self, m: &mut EngineModel, _b: usize, _shift: bool) {
        monitor_button(m);
    }

    fn pad(&self, m: &mut EngineModel, local: usize, _v: u8) -> PadUse {
        if no_input(m) {
            return PadUse::Used;
        }
        let pad = m.bank * PADS + local;
        if busy(m) {
            if m.ui.record.target == Some(pad) {
                stop_take(m);
            } else {
                m.say("chopping by tapping other pads is not in this app yet");
            }
            return PadUse::Used;
        }
        m.ui.record.target = Some(pad);
        let armed = m.ui.record.threshold_db > THRESHOLD_MIN_DB;
        let result = m.sampling.as_mut().map(|s| {
            s.set_target_pad(pad);
            if armed { s.arm() } else { s.start() }
        });
        match result {
            Some(Ok(())) => {
                apply_monitor(m);
                m.say(format!(
                    "{} {}: tap it again or STOP to stop",
                    if armed { "armed for" } else { "recording to" },
                    m.pad_label(pad)
                ));
            }
            Some(Err(e)) => m.say(format!("not recording: {e}")),
            None => {}
        }
        PadUse::Used
    }

    fn pad_look(&self, m: &EngineModel, local: usize) -> Option<PadLook> {
        let pad = m.bank * PADS + local;
        let target = m.ui.record.target == Some(pad) && busy(m);
        Some(PadLook {
            name: m.sample_name(pad).unwrap_or("").to_string(),
            color: if target { Tone::Red } else { Tone::Blue },
            lit: target || m.kit.pads[pad].sample.is_some(),
            flash: if target { 0.9 } else { 0.0 },
            selected: target,
            muted: false,
            tags: String::new(),
        })
    }

    fn data(&self, m: &EngineModel) -> ScreenData {
        let values = (0..3)
            .filter_map(|k| settings_knob(m, k))
            .map(|k| Value {
                label: k.label,
                display: k.display,
                meter: k.meter,
                selected: false,
                shift: false,
            })
            .collect();
        ScreenData {
            page: format!("{:?}", state(m)),
            values,
            ..ScreenData::default()
        }
    }
}

pub struct InputScreen;
pub static INPUT_CONFIG: InputScreen = InputScreen;

impl Screen for InputScreen {
    fn title(&self, _m: &EngineModel) -> String {
        "INPUT CONFIG".into()
    }

    fn body(&self, m: &EngineModel, out: &mut Vec<Line>) {
        out.push(Line::plain(format!("SOURCE {}", source_text(m))));
        out.push(Line::plain(format!(
            "MONITOR {}  THRESHOLD {}",
            monitor_name(m.ui.record.monitor),
            threshold_text(m.ui.record.threshold_db)
        )));
        out.push(Line::default());
        out.push(meter_line(m));
        out.push(Line::default());
        out.push(Line(vec![Span::new(
            "shared with Sample Record; B3 closes",
            Tone::Faint,
        )]));
        out.push(Line(vec![Span::new(
            "Rec Input Effects is not in this app yet",
            Tone::Faint,
        )]));
    }

    fn knob(&self, m: &EngineModel, k: usize, shift: bool) -> Option<Knob> {
        (!shift).then(|| settings_knob(m, k)).flatten()
    }

    fn turn(&self, m: &mut EngineModel, k: usize, dir: i32, _shift: bool) {
        turn_setting(m, k, dir);
    }

    fn button(&self, m: &EngineModel, b: usize, _shift: bool) -> Option<Button> {
        match b {
            0 => Some(Button::new(
                format!("MON {}", monitor_name(m.ui.record.monitor)),
                m.ui.record.monitor != Monitor::Off,
            )),
            2 => Some(Button::new("CLOSE", false)),
            _ => None,
        }
    }

    fn press(&self, m: &mut EngineModel, b: usize, _shift: bool) {
        if b == 0 {
            monitor_button(m);
        } else {
            m.close_menu();
        }
    }
}

pub struct ResampleScreen;
pub static RESAMPLE: ResampleScreen = ResampleScreen;

impl Screen for ResampleScreen {
    fn title(&self, m: &EngineModel) -> String {
        format!("RESAMPLE  SEQ {:02}", super::seq::current(m) + 1)
    }

    fn body(&self, m: &EngineModel, out: &mut Vec<Line>) {
        out.push(Line::plain("tap a pad: the sequence is rendered onto it"));
        out.push(Line(vec![Span::new(
            if m.session.dir.is_some() {
                "written to the project's samples folder"
            } else {
                "needs a project folder (--project DIR)"
            },
            Tone::Dim,
        )]));
        out.push(Line(vec![Span::new("B1 cancels", Tone::Faint)]));
    }

    fn button(&self, _m: &EngineModel, b: usize, _shift: bool) -> Option<Button> {
        (b == 0).then(|| Button::new("CANCEL", false))
    }

    fn press(&self, m: &mut EngineModel, _b: usize, _shift: bool) {
        m.close_menu();
        m.say("resample cancelled");
    }

    fn pad(&self, m: &mut EngineModel, local: usize, _v: u8) -> PadUse {
        let pad = m.bank * PADS + local;
        let index = super::seq::current(m);
        m.undo_point();
        let result = crate::capture::resample(&mut m.session, &mut m.kit, index, pad);
        m.flush();
        match result {
            Ok(note) => {
                m.sel = pad;
                m.close_menu();
                m.say(note);
            }
            Err(e) => m.say(e),
        }
        PadUse::Used
    }
}
