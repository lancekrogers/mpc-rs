//! The panel over the real engine. Pads, transport and every screen act on the session and
//! reach the audio thread only through commands; the view reads the project and the engine's
//! published status.

mod big;
mod browser;
mod chop;
mod coach;
mod controls;
mod copy_with;
mod erase_auto;
mod files_io;
mod fx;
mod holds;
mod knob_pick;
mod latch;
pub mod learn;
mod machine_sync;
mod menu;
mod menus;
mod midi_config;
mod midi_in;
mod name;
mod pad_fx;
mod pads;
mod paint;
mod paint_lists;
mod params;
mod preview;
mod project;
mod rec_length;
mod record;
mod resample;
mod resample_pads;
mod rows;
mod sample;
mod sample_files;
mod screen;
mod seq;
mod settings;
mod silent;
mod song;
mod stepedit;
mod takeover;
mod undo;
mod view;

#[cfg(test)]
#[path = "tests/browser_files.rs"]
mod browser_file_tests;
#[cfg(test)]
#[path = "tests/guide_gaps.rs"]
mod guide_gap_tests;
#[cfg(test)]
#[path = "tests/lights.rs"]
mod lights_tests;
#[cfg(test)]
#[path = "tests/lists.rs"]
mod list_tests;
#[cfg(test)]
#[path = "tests/row_nav.rs"]
mod row_nav_tests;
#[cfg(test)]
#[path = "tests/settings_input.rs"]
mod settings_input_tests;
#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, VecDeque};

use mpc_audio::{Command, Controller, Transport};
use mpc_core::fx::FxCommand;
use mpc_core::project::SEQUENCE_COUNT;
use mpc_core::timing::Division;
use mpc_core::{Kit, PAD_COUNT, PadParams};

use super::model::{Contact, PanelAction, PanelModel, PanelView};
use crate::app::Audio;
use crate::capture::Sampling;
use crate::live::Live;
use crate::midi::Midi;
use crate::session::Session;
use crate::transport::Deck;

use holds::Holds;
use pads::Role;
use screen::ScreenId;

/// Seconds a hit lights its pad.
const FLASH: f64 = 0.15;
/// Seconds a changed project waits before it is saved by itself.
const AUTOSAVE_AFTER: f64 = 2.0;
/// Commands sent per tick from the backlog a project switch leaves.
const BACKLOG_PER_TICK: usize = 24;
/// Seconds a meter peak is held.
const PEAK_HOLD: f64 = 1.5;

#[derive(Debug, Clone, PartialEq)]
pub(super) struct Copy {
    pub seq: bool,
    pub from: usize,
    pub to: Vec<usize>,
}

#[derive(Debug, Default)]
struct MeterHold {
    level: (f32, f32),
    hold: (f32, f32),
    held_at: f64,
    clip_at: f64,
}

pub struct EngineModel {
    session: Session,
    kit: Kit,
    audio: Audio,
    rate: u32,
    deck: Deck,
    live: Live,
    sampling: Option<Sampling>,
    midi: Midi,
    now: f64,
    screen: ScreenId,
    /// Where a menu opened from returns to.
    back: ScreenId,
    bank: usize,
    /// The selected pad, 0..128.
    sel: usize,
    holds: Holds,
    held_pads: BTreeMap<Contact, (usize, Role)>,
    flash: [f64; PAD_COUNT],
    pub(super) note_repeat: bool,
    pub(super) division: Division,
    mute_mode: bool,
    pub(super) copy: Option<Copy>,
    meter: MeterHold,
    count_in_from: Option<u64>,
    dirty_since: Option<f64>,
    ui: screen::UiState,
    /// Commands waiting for room in the engine's queue.
    backlog: VecDeque<Command>,
    pub quit: bool,
    link: Option<crate::midi_link::MidiLink>,
    /// This computer's settings, kept apart from the project.
    machine: crate::machine::Machine,
    /// A tablet's file picker and share sheet; None on a computer.
    host: Option<Box<dyn crate::host::Host>>,
    /// When the machine settings were last compared with the model.
    machine_at: f64,
    #[cfg(test)]
    pub sent_fx: Vec<mpc_core::fx::FxCommand>,
}

impl EngineModel {
    pub fn new(session: Session, kit: Kit, audio: Audio, rate: u32) -> Self {
        let live = Live::new(&kit, &session.project);
        let mut m = Self {
            session,
            kit,
            audio,
            rate: rate.max(1),
            deck: Deck::default(),
            live,
            sampling: None,
            midi: Midi::Off(""),
            now: 0.0,
            screen: ScreenId::Sample,
            back: ScreenId::Sample,
            bank: 0,
            sel: 0,
            holds: Holds::default(),
            held_pads: BTreeMap::new(),
            flash: [f64::NEG_INFINITY; PAD_COUNT],
            note_repeat: false,
            division: Division::Q16,
            mute_mode: false,
            copy: None,
            meter: MeterHold::default(),
            count_in_from: None,
            dirty_since: None,
            ui: screen::UiState::default(),
            backlog: VecDeque::new(),
            quit: false,
            link: None,
            machine: Default::default(),
            host: None,
            machine_at: f64::NEG_INFINITY,
            #[cfg(test)]
            sent_fx: Vec::new(),
        };
        takeover::reset(&mut m);
        m.recover_takes();
        pad_fx::no_global_latch(&mut m);
        if m.controller().is_none() {
            m.say("no audio device: pads and the transport make no sound");
        }
        m
    }

    /// This computer's settings: the monitor and threshold come back, and changes are kept.
    pub fn with_machine(mut self, machine: crate::machine::Machine) -> Self {
        self.machine = machine;
        machine_sync::restore(&mut self);
        learn::restore(&mut self);
        self
    }

    /// The folder practice projects for lessons are made in.
    pub fn with_practice(mut self, root: std::path::PathBuf) -> Self {
        self.ui.learn.practice = Some(root);
        self
    }

    pub fn with_host(mut self, host: Box<dyn crate::host::Host>) -> Self {
        self.host = Some(host);
        self
    }

    pub fn with_sampling(mut self, sampling: Sampling) -> Self {
        self.sampling = Some(sampling);
        record::attach(&mut self);
        self
    }

    /// Takes a crash left half written in the project's `samples/`, kept as WAVs.
    fn recover_takes(&mut self) {
        let Some(dir) = self.session.writable_dir() else {
            return;
        };
        if let Some(last) = crate::capture::recover_takes(&dir.join("samples")).pop() {
            self.say(last);
        }
    }

    /// MIDI Config's rows at work, and what the panel takes from MIDI input.
    pub fn with_link(mut self, link: crate::midi_link::MidiLink) -> Self {
        self.ui.midi_in.map = link.map.clone();
        self.link = Some(link);
        self
    }

    pub fn with_midi(mut self, midi: Midi) -> Self {
        self.midi = midi;
        self
    }

    fn controller(&self) -> Option<&Controller> {
        self.audio.controller()
    }

    /// Transport as the engine last rendered it (stopped with no audio).
    fn t(&self) -> Transport {
        self.controller()
            .map(|c| c.status().transport())
            .unwrap_or_default()
    }

    fn rec_offset(&self) -> u32 {
        self.controller().map_or(0, |c| c.status().rec_offset())
    }

    fn say(&mut self, text: impl Into<String>) {
        self.session.message = text.into();
    }

    /// Sends commands to the audio thread; effect settings are kept for saving too.
    fn send(&mut self, cmds: impl IntoIterator<Item = Command>) {
        let mut dropped = false;
        let mut any = false;
        for c in cmds {
            any = true;
            if let Command::Fx(fx) = &c {
                #[cfg(test)]
                self.sent_fx.push(*fx);
                self.session.fx.apply(fx);
                if !matches!(
                    fx,
                    FxCommand::PadFxDown { .. }
                        | FxCommand::PadFxPressure { .. }
                        | FxCommand::PadFxUp { .. }
                        | FxCommand::PadFxLatchPad { .. }
                        | FxCommand::PadFxUnlatch { .. }
                ) {
                    self.session.dirty = true;
                }
            }
            match self.audio.controller_mut() {
                Some(ctl) => dropped |= !ctl.send(c),
                None => drop(c),
            }
        }
        if dropped {
            self.say("audio is busy: a control was dropped");
        } else if any && self.controller().is_none() && self.session.message.is_empty() {
            self.say("no audio device: nothing plays");
        }
    }

    /// Brings the engine in step with the project and kit after edits.
    fn flush(&mut self) {
        let changes = self.live.changes(&self.kit, &self.session.project);
        self.send(changes);
    }

    /// The pad's parameters, as the kit plays them.
    fn pad(&self, pad: usize) -> &PadParams {
        &self.kit.pads[pad.min(PAD_COUNT - 1)]
    }

    /// Edits a pad's parameters in the project and the kit (the kit keeps its sample index).
    fn edit_pad(&mut self, pad: usize, f: impl FnOnce(&mut PadParams)) {
        let pad = pad.min(PAD_COUNT - 1);
        let before = self.kit.pads[pad].clone();
        let mut p = before.clone();
        f(&mut p);
        p.sample = before.sample;
        if p == before {
            return;
        }
        let mut stored = p.clone();
        stored.sample = None;
        self.session.project.pads[pad].params = stored;
        self.kit.pads[pad] = p.clone();
        self.session.dirty = true;
        self.flush();
        let t = self.t();
        if t.recording {
            let autos = params::automation(&before, &p);
            self.send(autos.into_iter().map(|(param, value)| Command::Automate {
                pad: pad as u8,
                param,
                value,
            }));
        }
    }

    fn sample_name(&self, pad: usize) -> Option<&str> {
        self.kit.sample_name(pad)
    }

    fn pad_label(&self, pad: usize) -> String {
        crate::transport::pad_label(pad)
    }

    fn seq_index(&self) -> usize {
        self.t().sequence.min(SEQUENCE_COUNT - 1)
    }

    fn shift(&self) -> bool {
        self.holds.shift()
    }

    fn set_screen(&mut self, id: ScreenId) {
        if self.screen == id {
            return;
        }
        self.ui.big.hidden = false;
        screen::get(self.screen).leave(self);
        self.ui.erase_auto = None;
        self.ui.erase_events = None;
        if !id.is_menu() {
            self.back = id;
        } else if !self.screen.is_menu() {
            self.back = self.screen;
        }
        self.screen = id;
        screen::get(id).enter(self);
        self.say(screen::get(id).title(self));
    }

    /// Back where a menu was opened from.
    fn close_menu(&mut self) {
        let to = self.back;
        self.set_screen(to);
    }

    /// An undo step before an edit, named as the undo and redo notices say it.
    fn undo_point(&mut self, name: impl Into<String>) {
        self.ui.erased = None;
        self.ui.erased_seq = None;
        let p = self.session.project.clone();
        self.deck.push_undo(&p, name);
    }

    /// The engine's copy of a sequence after the app changed it.
    fn sequence_changed(&mut self, index: usize) {
        let cmd = self.deck.sequence_command(index, &self.session);
        self.session.dirty = true;
        self.send([cmd]);
    }

    fn sync_engine(&mut self) {
        if let Some(ctl) = self.audio.controller_mut() {
            let (deck, session) = (&mut self.deck, &mut self.session);
            ctl.drain(|r| deck.recorded(r, session));
        }
        let fresh = self.deck.refresh(&self.session, false);
        self.send(fresh);
        if let Some(sampling) = self.sampling.as_mut() {
            for note in sampling.collect(&mut self.session, &mut self.kit) {
                self.session.message = note;
            }
        }
        self.flush();
        if let Some(ctl) = self.audio.controller_mut() {
            ctl.collect_trash();
        }
        let n = self.backlog.len().min(BACKLOG_PER_TICK);
        let batch: Vec<Command> = self.backlog.drain(..n).collect();
        self.send(batch);
    }

    /// Puts another project in place of the open one: what changed is saved first, the
    /// transport stops and the engine is brought in step over the next ticks.
    fn replace_session(&mut self, session: Session, kit: Kit) {
        self.keep_all();
        self.install(session, kit, Deck::default());
    }

    /// Puts `session`, `kit` and `deck` in place of the open ones without saving anything,
    /// and hands the old ones back.
    fn install(&mut self, session: Session, kit: Kit, deck: Deck) -> (Session, Kit, Deck) {
        preview::stop(self);
        self.send([Command::Stop, Command::StopAll]);
        let mut session = session;
        session.read_only = self.session.read_only;
        self.machine.apply(&mut session.project);
        let old = std::mem::replace(&mut self.session, session);
        let old_kit = std::mem::replace(&mut self.kit, kit);
        let old_deck = std::mem::replace(&mut self.deck, deck);
        self.sel = 0;
        self.bank = 0;
        self.copy = None;
        rec_length::cancel(self);
        self.flush();
        takeover::reset(self);
        self.recover_takes();
        record::attach(self);
        let p = &self.session.project;
        let mut cmds = vec![
            Command::Select(0),
            Command::Configure(Box::new(mpc_core::seq::SeqConfig {
                rec_offset: self.rec_offset() as f64,
                ..mpc_core::seq::SeqConfig::of(p)
            })),
            Command::Song(p.song.clone()),
            Command::MainVolume(p.main_volume),
            Command::KitVolume(p.kit_volume_db),
        ];
        for i in 0..SEQUENCE_COUNT {
            let had = old
                .project
                .sequences
                .get(i)
                .is_some_and(|q| !mpc_core::song::is_empty_sequence(q));
            let has = !mpc_core::song::is_empty_sequence(&self.session.project.sequences[i]);
            if had
                || has
                || old.project.sequences.get(i).map(|q| q.bars)
                    != Some(self.session.project.sequences[i].bars)
            {
                cmds.push(self.deck.sequence_command(i, &self.session));
            }
        }
        self.backlog.extend(cmds);
        fx::sync_all(self);
        (old, old_kit, old_deck)
    }

    fn update_meters(&mut self) {
        let (l, r) = self
            .controller()
            .map_or((0.0, 0.0), |c| c.status().take_peaks());
        let m = &mut self.meter;
        let decay = 0.6f32;
        m.level = ((m.level.0 * decay).max(l), (m.level.1 * decay).max(r));
        if l >= m.hold.0 || r >= m.hold.1 || self.now - m.held_at > PEAK_HOLD {
            m.hold = (l.max(m.level.0), r.max(m.level.1));
            m.held_at = self.now;
        }
        if l >= 1.0 || r >= 1.0 {
            m.clip_at = self.now;
        }
    }

    fn update_count_in(&mut self) {
        let t = self.t();
        let frames = self.controller().map_or(0, |c| c.status().frames());
        if !t.count_in && t.recording && self.count_in_from.is_some() {
            self.say(format!("RECORDING SEQ {}", t.sequence + 1));
        }
        self.count_in_from = match (t.count_in, self.count_in_from) {
            (true, None) => Some(frames),
            (true, keep) => keep,
            (false, _) => None,
        };
    }

    /// Beat of the count-in, 1-based, and beats per bar.
    fn count_in_beat(&self) -> (u8, u8) {
        let of = self.session.project.time_sig[0].clamp(1, 32) as u8;
        let Some(from) = self.count_in_from else {
            return (1, of);
        };
        let frames = self.controller().map_or(0, |c| c.status().frames());
        let seconds = frames.saturating_sub(from) as f64 / self.rate as f64;
        let beat_len =
            60.0 / self.t().bpm.max(1.0) * 4.0 / self.session.project.time_sig[1].max(1) as f64;
        (((seconds / beat_len) as u8).saturating_add(1).min(of), of)
    }

    fn autosave(&mut self) {
        if !self.session.dirty {
            self.dirty_since = None;
            return;
        }
        let since = *self.dirty_since.get_or_insert(self.now);
        if self.now - since < AUTOSAVE_AFTER {
            return;
        }
        self.dirty_since = None;
        if self.session.dir.is_none() || self.session.read_only {
            return;
        }
        let keep = self.session.message.clone();
        match self.session.save() {
            Ok(()) => self.session.message = keep,
            Err(_) => {
                let why = self.session.message.clone();
                self.say(format!("auto-{why}"));
            }
        }
    }

    pub fn save_now(&mut self) {
        let _ = self.session.save();
    }

    /// The app is closing: save what changed into the project folder and the settings file.
    pub fn closing(&mut self) {
        learn::quit(self);
        self.keep_all();
    }

    /// The project saved when changed, and the settings file brought up to date.
    fn keep_all(&mut self) {
        if self.session.dirty && self.session.dir.is_some() && !self.session.read_only {
            let _ = self.session.save();
        }
        machine_sync::sync(self);
    }

    /// The app lost the screen and may be ended without another word: everything changed is
    /// written now, with the user's project behind a lesson, and the app carries on.
    pub(crate) fn hidden(&mut self) {
        learn::practice::save_waiting(self);
        self.keep_all();
    }

    /// One line on the sound output, for a log.
    pub(crate) fn sound_line(&self) -> String {
        match &self.audio {
            Audio::Running { output, .. } => {
                let i = &output.info;
                let buffer = i
                    .buffer_frames
                    .map_or("not reported".into(), |b| format!("{b} frames"));
                format!("{} at {} Hz, buffer {buffer}", i.device, i.sample_rate)
            }
            Audio::Failed(e) => format!("no sound output: {e}"),
            #[cfg(test)]
            Audio::Null { .. } => "no device (test)".into(),
        }
    }

    /// Opens the sound output again when the system took it away; None when it plays.
    pub(crate) fn recover_sound(&mut self) -> Option<Result<(), String>> {
        match &mut self.audio {
            Audio::Running { output, .. } if output.lost() => {
                Some(output.reopen().map_err(|e| e.to_string()))
            }
            _ => None,
        }
    }

    /// Stops or restarts the sound output, for an app nobody sees or hears.
    pub(crate) fn rest(&mut self, resting: bool) -> Result<(), String> {
        match &self.audio {
            Audio::Running { output, .. } if resting => output.pause(),
            Audio::Running { output, .. } => output.resume(),
            _ => Ok(()),
        }
    }

    /// The sequencer runs, or a take is armed or being recorded.
    pub(crate) fn running(&self) -> bool {
        self.t().playing || record::busy(self)
    }

    #[cfg(test)]
    fn backend(&mut self) -> Option<&mut mpc_audio::NullBackend> {
        match &mut self.audio {
            Audio::Null { backend, .. } => Some(backend),
            _ => None,
        }
    }
}

impl PanelModel for EngineModel {
    fn begin(&mut self, now: f64) {
        self.now = now;
    }

    fn view(&self) -> PanelView {
        view::build(self)
    }

    fn setting(&self, key: &str) -> Option<serde_json::Value> {
        self.session.project.app.as_ref()?.get(key).cloned()
    }

    fn set_setting(&mut self, key: &str, value: Option<serde_json::Value>) {
        let app = self
            .session
            .project
            .app
            .get_or_insert_with(Default::default);
        let changed = match value {
            Some(v) => app.insert(key.into(), v.clone()) != Some(v),
            None => app.remove(key).is_some(),
        };
        if changed && self.session.writable_dir().is_some() {
            self.session.dirty = true;
        }
    }

    fn act(&mut self, action: PanelAction) {
        if learn::before(self, &action) {
            return;
        }
        match &action {
            PanelAction::Set { control, .. } | PanelAction::Release { control, .. }
                if self.holds.drag_shift == Some(*control) => {}
            PanelAction::Pressure { .. } => {}
            _ => self.holds.drag_shift = None,
        }
        match action {
            PanelAction::PadDown {
                pad,
                velocity,
                contact,
                shift,
            } => self.pad_down(pad, velocity, contact, shift),
            PanelAction::PadUp { contact, .. } => self.pad_up(contact),
            PanelAction::Pressure { pad, pressure } => pad_fx::pressure(self, pad, pressure as f64),
            PanelAction::Press { control, shift, .. } => self.press(control, shift),
            PanelAction::Release { control, .. } => self.release(control),
            PanelAction::Turn {
                control,
                steps,
                shift,
            } => self.turn(control, steps, shift),
            PanelAction::Set { control, value } => self.set(control, value),
            PanelAction::Dead { control, shift } => self.dead(control, shift),
            PanelAction::Row(super::model::RowAction::Move(n)) if knob_pick::picking(self) => {
                knob_pick::step(self, n)
            }
            PanelAction::Row(a) => rows::act(self, a),
            PanelAction::Explain(_) => {}
        }
        self.flush();
        takeover::follow(self);
        record::follow_listening(self);
        preview::follow(self);
        learn::after(self);
    }

    fn touch_seen(&mut self) {
        self.ui.big.touch = true;
    }

    fn touch_velocity(&self) -> mpc_core::expression::TouchVelocity {
        self.ui.touch_velocity
    }

    fn touch_fell_back(&mut self, fell_back: bool) {
        settings::touch_fell_back(self, fell_back);
    }

    fn tick(&mut self, now: f64) -> bool {
        self.now = now;
        let exporting = song::poll(self);
        files_io::poll(self);
        record::tick(self);
        self.sync_engine();
        self.update_meters();
        silent::watch(self);
        self.update_count_in();
        if let Some(pad) = self.midi.new_hit() {
            self.flash[pad] = now;
        }
        self.autosave();
        if now - self.machine_at >= machine_sync::EVERY {
            self.machine_at = now;
            machine_sync::sync(self);
        }
        midi_in::tick(self);
        latch::tick(self);
        takeover::follow(self);
        preview::follow(self);
        learn::tick(self);
        let t = self.t();
        let flashing = self.flash.iter().any(|&f| now - f < FLASH);
        flashing
            || exporting
            || !self.backlog.is_empty()
            || t.playing
            || t.armed
            || self.meter.level.0 > 0.001
            || self.meter.level.1 > 0.001
            || self.sampling.is_some() && self.screen == ScreenId::Record
            || view::blinking(self)
            || self.screen == ScreenId::Seq
            || learn::busy(self)
    }
}
