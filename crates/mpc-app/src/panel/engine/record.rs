//! Sample Record (K1 source, K2 length, K3 threshold, B1 monitor; a pad tap records onto it,
//! a second tap or STOP stops, SAMPLE RECORD stops and goes to Sample Mode with the take),
//! Input Config (SHIFT+SAMPLE: the same settings, B3 closes) and Resample (SHIFT+PAD 11: the
//! current sequence rendered onto a tapped pad).

use mpc_audio::Source;
use mpc_core::PADS;
use mpc_core::record::{RecConfig, RecState, THRESHOLD_MIN_DB};
use mpc_core::record_source::{GuideSource, InputChannels, OnComputer};

use super::EngineModel;
use super::screen::{Button, Knob, PadUse, Screen, ScreenId};
use crate::panel::model::{PadLook, Tone};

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
    /// Index into the guide's source list.
    pub guide: usize,
    /// Recall's ring is on (a sampling screen is open).
    pub listening: bool,
    /// The id of the input chosen at launch or in Settings, which the Rear sources go back
    /// to after Mic.
    pub chosen: Option<String>,
    /// When the input was seen open, for the no-audio check.
    pub opened_at: Option<f64>,
    /// The last take that could not start, in plain words.
    pub notice: Option<String>,
    /// The REC GAIN the capture side was last given.
    pub applied_gain: Option<f64>,
    /// The state seen at the last tick, to say when an armed take starts.
    pub seen: RecState,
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
            guide: 1,
            listening: false,
            chosen: None,
            opened_at: None,
            notice: None,
            applied_gain: None,
            seen: RecState::Idle,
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

pub fn state(m: &EngineModel) -> RecState {
    m.sampling.as_ref().map_or(RecState::Idle, |s| s.state())
}

/// Seconds the running take has recorded.
pub fn take_seconds(m: &EngineModel) -> u32 {
    m.sampling.as_ref().map_or(0, |s| {
        let st = s.status();
        (st.recorded_frames / st.rate.max(1) as usize) as u32
    })
}

pub fn busy(m: &EngineModel) -> bool {
    matches!(state(m), RecState::Armed | RecState::Recording)
}

/// The input is a microphone: the guide's Mic source (the system's default input), or a
/// device whose name says it is one.
pub fn mic_like(m: &EngineModel) -> bool {
    if GuideSource::ALL.get(m.ui.record.guide) == Some(&GuideSource::Mic) {
        return true;
    }
    let label = m
        .sampling
        .as_ref()
        .and_then(|s| s.selected())
        .unwrap_or_default()
        .to_lowercase();
    label.contains("microphone")
        || label
            .split(|c: char| !c.is_alphanumeric())
            .any(|w| w == "mic")
}

/// What the Monitor setting asks for now: Auto while Sample Record is in focus (guide p.37).
fn monitor_asked(m: &EngineModel) -> bool {
    match m.ui.record.monitor {
        Monitor::Off => false,
        Monitor::On => true,
        Monitor::Auto => m.screen == ScreenId::Record,
    }
}

/// A microphone is never monitored through the output, so the speakers cannot feed back
/// into it; the guide turns the speaker off in that case.
fn monitor_wanted(m: &EngineModel) -> bool {
    monitor_asked(m) && !mic_like(m)
}

/// The speaker icon is crossed out: monitoring is asked for but held off for a microphone.
pub fn speaker_off(m: &EngineModel) -> bool {
    m.ui.record.source == Source::Input && monitor_asked(m) && mic_like(m)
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
    follow_listening(m);
    let is_open = m
        .sampling
        .as_ref()
        .is_some_and(|s| s.status().open.is_some());
    m.ui.record.opened_at = match (is_open, m.ui.record.opened_at) {
        (true, None) => Some(m.now),
        (true, at) => at,
        (false, _) => None,
    };
    let open =
        matches!(m.screen, ScreenId::Record | ScreenId::InputConfig) || super::settings::testing(m);
    if (open || busy(m))
        && let Some(s) = m.sampling.as_mut()
    {
        let r = s.meter();
        m.ui.record.peak = r.peak.max(m.ui.record.peak * 0.6);
        m.ui.record.hold = r.hold;
        m.ui.record.clipped = r.clipped;
    }
    let state = state(m);
    if m.ui.record.seen == RecState::Armed
        && state == RecState::Recording
        && let Some(p) = m.ui.record.target
    {
        m.say(format!(
            "recording to {}: tap it again or STOP to stop",
            m.pad_label(p)
        ));
    }
    m.ui.record.seen = state;
    if m.ui.record.monitor == Monitor::Auto {
        apply_monitor(m);
    }
}

/// Recall's ring is on exactly while a sampling screen is open, or Settings tests the input.
pub fn follow_listening(m: &mut EngineModel) {
    let gain = rec_gain_db(m);
    if m.ui.record.applied_gain != Some(gain)
        && let Some(s) = &m.sampling
    {
        s.set_gain_db(gain);
        m.ui.record.applied_gain = Some(gain);
    }
    let want = m.sampling.is_some()
        && (matches!(
            m.screen,
            ScreenId::Record | ScreenId::InputConfig | ScreenId::Resample
        ) || super::settings::testing(m));
    if want != m.ui.record.listening {
        m.ui.record.listening = want;
        if let Some(Err(e)) = m.sampling.as_mut().map(|s| s.set_listening(want)) {
            m.say(format!("Recall is not listening: {e}"));
        }
    }
}

pub const REC_GAIN_RANGE: (f64, f64) = (-24.0, 24.0);

/// REC GAIN in dB, from the project's app settings (0 when unset).
pub fn rec_gain_db(m: &EngineModel) -> f64 {
    m.session
        .project
        .app
        .as_ref()
        .and_then(|a| a.get(crate::capture::REC_GAIN_KEY))
        .and_then(|v| v.as_f64())
        .unwrap_or(0.0)
        .clamp(REC_GAIN_RANGE.0, REC_GAIN_RANGE.1)
}

/// REC GAIN up or down a dB.
pub fn rec_gain_step(m: &mut EngineModel, dir: i32) {
    let db = (rec_gain_db(m) + dir as f64).clamp(REC_GAIN_RANGE.0, REC_GAIN_RANGE.1);
    m.session
        .project
        .app
        .get_or_insert_with(Default::default)
        .insert(crate::capture::REC_GAIN_KEY.into(), db.into());
    m.session.dirty = true;
    follow_listening(m);
    m.say(format!("REC GAIN {db:+.0} dB"));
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
    GuideSource::ALL[m.ui.record.guide].label().to_uppercase()
}

/// The guide's source `at`: what it is on a computer, applied to the input and kept in
/// the project as `record.channels`.
fn choose_source(m: &mut EngineModel, at: usize) {
    let g = GuideSource::ALL[at.min(GuideSource::ALL.len() - 1)];
    let (source, channels) = match g.on_computer() {
        OnComputer::NeedsHardware => {
            m.say(format!(
                "{}: audio from a USB host needs the hardware; a computer has no such input",
                g.label()
            ));
            return;
        }
        OnComputer::Resample => (Source::Resample, None),
        OnComputer::DefaultInput(ch) | OnComputer::ChosenInput(ch) => (Source::Input, Some(ch)),
    };
    let device = match g.on_computer() {
        OnComputer::DefaultInput(_) => Some(mpc_audio::InputSpec::Default),
        OnComputer::ChosenInput(_) => m.ui.record.chosen.clone().map(mpc_audio::InputSpec::Name),
        _ => None,
    };
    let result = m.sampling.as_mut().map(|s| {
        if let Some(spec) = &device {
            s.select(spec)?;
        }
        s.set_source(source)?;
        if let Some(ch) = channels {
            s.set_channels(ch)?;
        }
        Ok::<(), mpc_audio::CaptureError>(())
    });
    if let Some(Err(e)) = result {
        m.say(format!("source {}: {e}", g.label()));
        return;
    }
    m.ui.record.guide = at;
    m.ui.record.source = source;
    if let Some(ch) = channels {
        keep_channels(m, ch);
    }
    apply_monitor(m);
    let input = m
        .sampling
        .as_ref()
        .and_then(|s| s.status().input)
        .unwrap_or_else(|| "no input".into());
    m.say(match source {
        Source::Resample => "source RESAMPLE: the app's own output".to_string(),
        Source::Input => format!(
            "source {}: {input}, channel{} {}",
            g.label(),
            if matches!(channels, Some(InputChannels::Mono(_))) {
                ""
            } else {
                "s"
            },
            channels.map(|c| c.key()).unwrap_or_default()
        ),
    });
}

/// Keeps the input channels in the project as `record.channels`.
pub fn keep_channels(m: &mut EngineModel, ch: InputChannels) {
    let record = m
        .session
        .project
        .rest
        .entry("record")
        .or_insert_with(|| serde_json::json!({}));
    if let Some(o) = record.as_object_mut() {
        o.insert("channels".into(), ch.key().into());
    }
    m.session.dirty = true;
}

/// The channels a project asked for, put on the input when sampling starts.
pub fn saved_channels(m: &EngineModel) -> Option<InputChannels> {
    m.session
        .project
        .rest
        .get("record")?
        .get("channels")?
        .as_str()
        .and_then(InputChannels::from_key)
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
            let n = GuideSource::ALL.len() as i32;
            let at = (m.ui.record.guide as i32 + dir).clamp(0, n - 1) as usize;
            choose_source(m, at);
        }
        1 => m.say("Rec Length Seq is not in this app yet: takes run free until stopped"),
        _ => {
            let db = (m.ui.record.threshold_db + dir as f64).clamp(THRESHOLD_MIN_DB, 0.0);
            m.ui.record.threshold_db = db;
            if let Some(s) = m.sampling.as_mut() {
                let config = RecConfig {
                    threshold_db: db,
                    ..s.config()
                };
                s.set_config(config);
            }
            m.say(format!("threshold {}", threshold_text(db)));
        }
    }
}

fn monitor_button(m: &mut EngineModel) {
    if no_input(m) {
        return;
    }
    let next = match m.ui.record.monitor {
        Monitor::Off => Monitor::Auto,
        Monitor::Auto => Monitor::On,
        Monitor::On => Monitor::Off,
    };
    set_monitor(m, next);
}

pub(super) fn set_monitor(m: &mut EngineModel, mode: Monitor) {
    m.ui.record.monitor = mode;
    apply_monitor(m);
    let name = monitor_name(m.ui.record.monitor);
    if mode != Monitor::Off && mic_like(m) {
        m.say(format!(
            "monitor {name}: not for a microphone, to keep the speakers from feeding back"
        ));
    } else {
        m.say(format!("monitor {name}"));
    }
}

/// Settings' Monitor row: -/+ walk Off, Auto, On without wrapping.
pub fn monitor_step(m: &mut EngineModel, dir: i32) {
    if no_input(m) {
        return;
    }
    let all = [Monitor::Off, Monitor::Auto, Monitor::On];
    let i = all
        .iter()
        .position(|&x| x == m.ui.record.monitor)
        .unwrap_or(0) as i32;
    set_monitor(m, all[(i + dir).clamp(0, 2) as usize]);
}

pub fn monitor_name(mon: Monitor) -> &'static str {
    match mon {
        Monitor::Off => "OFF",
        Monitor::Auto => "AUTO",
        Monitor::On => "ON",
    }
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

/// SHIFT+SAMPLE REC: the last 25 s the open sampling screen heard, onto the next free pad
/// of the bank.
pub fn recall(m: &mut EngineModel) {
    if no_input(m) {
        return;
    }
    if !m.ui.record.listening {
        m.say("RECALL keeps what a sampling screen hears: open SAMPLE RECORD first");
        return;
    }
    let Some(take) = m.sampling.as_mut().and_then(|s| s.recall()) else {
        m.say("RECALL: nothing heard yet");
        return;
    };
    let from = mpc_core::recall::bank_start(m.bank);
    let Some(pad) = mpc_core::recall::next_free_pad(&m.session.project, from) else {
        m.say("RECALL: no free pad from this bank on");
        return;
    };
    let label = m.pad_label(pad);
    m.undo_point(format!("recall onto pad {label}"));
    let note = crate::capture::store(&mut m.session, &mut m.kit, pad, &take, "recall");
    m.flush();
    match note {
        Ok(n) => {
            m.sel = pad;
            m.say(format!("RECALL {n}"));
        }
        Err(e) => m.say(format!("RECALL: {e}")),
    }
}

/// Points sampling at the project: long takes into its `samples/`, its saved channels.
pub fn attach(m: &mut EngineModel) {
    let samples = m.session.writable_dir().map(|d| d.join("samples"));
    let channels = saved_channels(m);
    let Some(s) = m.sampling.as_mut() else {
        return;
    };
    m.ui.record.chosen = s.selected_device().map(|d| d.id);
    if let Err(e) = s.set_take_dir(samples.as_deref()) {
        m.say(format!("long takes stay in memory: {e}"));
    }
    if let Some(ch) = channels {
        if let Some(Err(e)) = m.sampling.as_mut().map(|s| s.set_channels(ch)) {
            m.say(format!("input channels {}: {e}", ch.key()));
        }
        m.ui.record.guide = GuideSource::ALL
            .iter()
            .position(|g| g.on_computer() == OnComputer::ChosenInput(ch))
            .unwrap_or(1);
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

/// Seconds an open input may stay silent (no callbacks) before the screen says so.
pub const NO_AUDIO_AFTER: f64 = 1.0;

/// The input line of the Sample Record screen.
pub fn input_line(m: &EngineModel) -> String {
    match m.ui.record.source {
        Source::Resample => "IN: RESAMPLE (the app's own output)".into(),
        Source::Input => format!(
            "IN: {} - change in SETTINGS",
            super::settings::input_label(m)
        ),
    }
}

/// Why nothing records, in plain words with the input's label: no input, an open error, an
/// input that opened but sends nothing, or the last take that could not start.
pub fn notice(m: &EngineModel) -> Option<String> {
    let Some(s) = m.sampling.as_ref() else {
        return Some("Sampling is off: no input device could be used.".into());
    };
    if m.ui.record.source == Source::Resample {
        return m.ui.record.notice.clone();
    }
    let st = s.status();
    let Some(label) = st.input.clone() else {
        return Some("No input chosen. Pick one in SETTINGS.".into());
    };
    if let Some(e) = &st.error {
        return Some(format!(
            "Input {label} failed: {e}. Pick another in SETTINGS."
        ));
    }
    let silent = st.open.is_some()
        && st.callbacks == 0
        && m.ui
            .record
            .opened_at
            .is_some_and(|t| m.now - t >= NO_AUDIO_AFTER);
    if silent {
        return Some(format!(
            "Input {label} opened but sends no audio. Pick another in SETTINGS."
        ));
    }
    m.ui.record.notice.clone()
}

/// Said under the prompt when a take will not be kept.
pub fn footnote(m: &EngineModel) -> Option<String> {
    if m.session.read_only {
        Some("read-only: takes are not saved".into())
    } else if m.session.writable_dir().is_none() {
        Some("no project folder: takes stay in memory and are not saved".into())
    } else {
        None
    }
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
                m.ui.record.notice = None;
                apply_monitor(m);
                m.say(format!(
                    "{} {}: tap it again or STOP to stop",
                    if armed { "armed for" } else { "recording to" },
                    m.pad_label(pad)
                ));
            }
            Some(Err(e)) => {
                let label = super::settings::input_label(m);
                m.ui.record.notice = Some(format!("No take: {label} could not start ({e})."));
                m.say(format!("not recording: {e}"));
            }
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
            flash: match (target, state(m)) {
                (true, RecState::Armed) if !super::view::blink_phase(m.now) => 0.0,
                (true, _) => 0.9,
                _ => 0.0,
            },
            selected: target,
            muted: false,
            tags: String::new(),
            level: None,
        })
    }
}

pub struct InputScreen;
pub static INPUT_CONFIG: InputScreen = InputScreen;

impl Screen for InputScreen {
    fn title(&self, _m: &EngineModel) -> String {
        "INPUT CONFIG".into()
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
            1 => Some(Button::new("SETTINGS", false)),
            _ => Some(Button::new("CLOSE", false)),
        }
    }

    fn press(&self, m: &mut EngineModel, b: usize, _shift: bool) {
        match b {
            0 => monitor_button(m),
            1 => m.set_screen(ScreenId::Settings),
            _ => m.close_menu(),
        }
    }
}

pub struct ResampleScreen;
pub static RESAMPLE: ResampleScreen = ResampleScreen;

impl Screen for ResampleScreen {
    fn title(&self, m: &EngineModel) -> String {
        format!("RESAMPLE  SEQ {:02}", super::seq::current(m) + 1)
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
        let label = m.pad_label(pad);
        m.undo_point(format!("resample SEQ {} onto pad {label}", index + 1));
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
