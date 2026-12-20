//! Buttons, knobs, the encoder, -/+, the fader and MAIN VOLUME: SHIFT and the held buttons
//! are resolved here, then the transport, the mode buttons or the current screen act.

use mpc_audio::Command;
use mpc_core::levels::{self, SixteenLevels};
use mpc_core::project::Metronome;
use mpc_core::timing::Division;
use mpc_core::{BANKS, PAD_COUNT};
use serde_json::json;

use super::holds::Holds;
use super::screen::{self, Button, ScreenId};
use super::{Copy, EngineModel};
use crate::panel::model::{ControlId, RowAction};
use crate::panel::table::by_id;
use crate::transport::Control;

const STRAIGHT: [Division; 4] = [Division::Q4, Division::Q8, Division::Q16, Division::Q32];

fn triplet(d: Division) -> Division {
    match d {
        Division::Q4 => Division::Q4T,
        Division::Q8 => Division::Q8T,
        Division::Q16 => Division::Q16T,
        Division::Q32 => Division::Q32T,
        t => t,
    }
}

fn straight(d: Division) -> Division {
    match d {
        Division::Q4T => Division::Q4,
        Division::Q8T => Division::Q8,
        Division::Q16T => Division::Q16,
        Division::Q32T => Division::Q32,
        s => s,
    }
}

/// B1-B3 while NOTE REPEAT is engaged: three divisions, triplets with SHIFT.
pub fn repeat_button(m: &EngineModel, b: usize, shift: bool) -> Button {
    let d = STRAIGHT[(m.ui.menus.repeat_window + b).min(3)];
    let d = if shift { triplet(d) } else { d };
    Button::new(d.name(), m.division == d)
}

impl EngineModel {
    pub(super) fn note_repeat_engaged(&self) -> bool {
        self.note_repeat
    }

    pub(super) fn set_note_repeat(&mut self, on: bool) {
        self.note_repeat = on;
        let division = self.division;
        self.send([Command::NoteRepeat { on, division }]);
        self.say(if on {
            format!(
                "NOTE REPEAT {} — hold a pad; B1-B3 pick the division",
                division.name()
            )
        } else {
            "note repeat off".into()
        });
    }

    fn set_division(&mut self, d: Division) {
        self.division = d;
        if self.note_repeat {
            self.send([Command::NoteRepeat {
                on: true,
                division: d,
            }]);
        }
        self.say(format!("note repeat {}", d.name()));
    }

    pub(super) fn transport(&mut self, c: Control) {
        let t = self.t();
        let (now, off) = (self.now, self.rec_offset());
        let cmds = self
            .deck
            .control(c, true, now, &t, &mut self.session, &self.kit, off);
        if matches!(c, Control::Undo | Control::Redo) {
            self.ui.erased = None;
            self.ui.erased_seq = None;
            self.kit_from_project();
            let song = self.session.project.song.clone();
            self.send([Command::Song(song)]);
        }
        self.send(cmds);
        self.transport_note(c, &t);
    }

    /// The transport's message, said in the panel's words.
    fn transport_note(&mut self, c: Control, t: &mpc_audio::Transport) {
        if self.controller().is_none()
            && matches!(
                c,
                Control::Play | Control::PlayStop | Control::Continue | Control::Record
            )
        {
            self.say("no audio device: nothing can play or record");
            return;
        }
        match c {
            Control::Record if !t.recording && !t.armed && !t.count_in && !t.playing => {
                self.say("SEQ REC armed — not recording yet; PLAY starts the take")
            }
            Control::Play | Control::PlayStop if t.armed && !t.playing => {
                if self.session.project.count_in {
                    self.say("COUNT-IN — recording starts after one bar")
                } else {
                    self.say(format!("RECORDING SEQ {}", t.sequence + 1))
                }
            }
            Control::Record if t.playing && !t.recording && !t.count_in => self.say(format!(
                "RECORDING SEQ {} over what plays (overdub)",
                t.sequence + 1
            )),
            Control::Undo | Control::Redo => super::undo::nothing_note(self, c == Control::Undo),
            Control::Stop if t.recording || t.count_in => {
                let n = self.deck.take_notes;
                self.say(format!(
                    "stopped · {n} notes kept · SEQ REC arms the next take"
                ))
            }
            _ => {}
        }
    }

    /// The kit's pads follow the project's after undo, redo, copy or a load.
    pub(super) fn kit_from_project(&mut self) {
        for (i, pad) in self.session.project.pads.iter().enumerate().take(PAD_COUNT) {
            let mut params = pad.params.clone();
            params.sample = pad
                .sample
                .as_ref()
                .and_then(|id| self.kit.sample_names.iter().position(|n| n == id));
            self.kit.pads[i] = params;
        }
        let p = &self.session.project;
        let (main, kitv) = (p.main_volume, p.kit_volume_db);
        if (self.kit.volume_db - kitv).abs() > 0.0 {
            self.kit.volume_db = kitv;
        }
        self.send([Command::MainVolume(main), Command::KitVolume(kitv)]);
    }

    fn set_levels(&mut self, full: Option<bool>, six: Option<SixteenLevels>) {
        let rest = &mut self.session.project.rest;
        if let Some(f) = full {
            rest.insert("fullLevel".into(), json!(f));
        }
        if let Some(s) = six {
            rest.insert(
                "sixteenLevels".into(),
                json!({ "on": s.on, "type": s.kind.name(), "pad": s.pad }),
            );
        }
        self.session.dirty = true;
    }

    fn toggle_sixteen(&mut self) {
        let (_, mut six) = levels::from_project(&self.session.project);
        if six.on {
            six.on = false;
            self.say("16 LEVELS off — back to the kit");
        } else {
            six.on = true;
            six.pad = self.sel;
            let name = self.sample_name(self.sel).unwrap_or("nothing").to_string();
            self.say(format!(
                "16 LEVELS {}: {name} across the pads",
                six.kind.name()
            ));
        }
        self.set_levels(None, Some(six));
    }

    fn switch_bank(&mut self, bank: usize) {
        self.bank = bank % BANKS;
        self.say(format!("pad bank {}", (b'A' + self.bank as u8) as char));
    }

    fn start_copy(&mut self) {
        let seq = self.screen == ScreenId::Seq;
        let from = if seq { self.seq_index() } else { self.sel };
        self.ui.copy_events = false;
        self.copy = Some(Copy {
            seq,
            from,
            to: Vec::new(),
        });
        self.say(if seq {
            format!(
                "COPY SEQ {}: tap the target pads, then let go of SHIFT and ERASE",
                from + 1
            )
        } else {
            format!(
                "COPY pad {}: tap the target pads, then let go of SHIFT and ERASE; B2 copies its events too",
                self.pad_label(from)
            )
        });
    }

    pub(super) fn finish_copy(&mut self) {
        let Some(c) = self.copy.take() else { return };
        if c.to.is_empty() {
            self.say("copy cancelled: no pads were picked");
            return;
        }
        self.undo_point(if c.seq {
            format!("copy SEQ {}", c.from + 1)
        } else if self.ui.copy_events {
            format!("copy pad {} with events", self.pad_label(c.from))
        } else {
            format!("copy pad {}", self.pad_label(c.from))
        });
        let n = if c.seq {
            let n = mpc_core::seqtools::copy_sequence(&mut self.session.project, c.from, &c.to);
            for &t in &c.to {
                self.sequence_changed(t);
            }
            n
        } else {
            let n = mpc_core::seqtools::copy_pad(&mut self.session.project, c.from, &c.to);
            self.kit_from_project();
            n
        };
        let events = if c.seq {
            None
        } else {
            super::copy_with::copy_events(self, c.from, &c.to)
        };
        self.session.dirty = true;
        self.say(format!(
            "copied {} to {n} {}{} (SHIFT + - undoes)",
            if c.seq {
                format!("SEQ {}", c.from + 1)
            } else {
                format!("pad {}", self.pad_label(c.from))
            },
            if c.seq { "sequences" } else { "pads" },
            events.map_or(String::new(), |e| format!(
                " with its {e} events in SEQ {}",
                self.seq_index() + 1
            ))
        ));
    }

    fn copy_release(&mut self) {
        if self.copy.is_some() && !self.holds.is_down("shift") && !self.holds.is_down("erase") {
            self.finish_copy();
        }
    }

    pub(super) fn press(&mut self, id: ControlId, shift: bool) {
        if super::learn::press(self, id) {
            return;
        }
        if id == "shift" {
            self.holds.press(id, self.now);
            return;
        }
        if !matches!(id, "b1" | "b2" | "b3") {
            self.ui.erase_auto = None;
        }
        let shifted = shift || self.shift();
        super::knob_pick::other(self, id, shifted);
        self.holds.press(id, self.now);
        let erase_armed = super::latch::armed(self) == Some(super::latch::Armed::Erase);
        if id == "mute" && (self.holds.is_down("erase") || erase_armed) {
            self.ui.latch.armed = None;
            self.holds.mark_done("mute");
            super::erase_auto::ask_mutes(self);
            return;
        }
        if super::latch::control(self, id, shifted) {
            return;
        }
        let has_shift = by_id(id).and_then(|b| b.shift_action).is_some();
        if shifted && (has_shift || matches!(id, "b1" | "b2" | "b3" | "encoder")) {
            self.holds.spend_shift();
            self.press_shifted(id);
        } else {
            self.press_plain(id);
        }
    }

    fn press_plain(&mut self, id: ControlId) {
        match id {
            "sample" | "seq"
                if self
                    .holds
                    .is_down(if id == "seq" { "sample" } else { "seq" }) =>
            {
                self.set_screen(ScreenId::Seq);
                self.ui.seq.sample_seq = true;
                self.say("SAMPLE/SEQ: pads play samples under the Sequence display");
            }
            "sample" => {
                if self.screen != ScreenId::Sample {
                    self.set_screen(ScreenId::Sample);
                }
                self.say("SAMPLE: hold it and press a pad to select without playing");
            }
            "seq" => {
                self.ui.seq.sample_seq = false;
                self.set_screen(ScreenId::Seq);
            }
            "padfx" => self.set_screen(ScreenId::PadFx),
            "knobfx" => {
                super::fx::knob_fx_button(self);
                super::knob_pick::pressed(self);
            }
            "chop" => {
                let to = if self.screen == ScreenId::Chop {
                    ScreenId::Sample
                } else {
                    ScreenId::Chop
                };
                self.set_screen(to);
            }
            "loop" => {
                let sel = self.sel;
                self.edit_pad(sel, |p| p.looping = !p.looping);
                let on = self.pad(sel).looping;
                self.say(format!(
                    "pad {} loop {}",
                    self.pad_label(sel),
                    if on { "on" } else { "off" }
                ));
            }
            "mute" => {
                if self.mute_mode {
                    self.mute_mode = false;
                    self.holds.mark_done("mute");
                    self.say("mute mode off");
                } else {
                    self.mute_mode = true;
                    self.say("MUTE: pads mute and unmute (tap MUTE to latch, hold for a moment)");
                }
            }
            "16levels" => self.toggle_sixteen(),
            "samplerecord" => super::record::sample_record_button(self),
            "seqrecord" => self.transport(Control::Record),
            "play" if self.screen == ScreenId::Song && !self.t().playing => {
                super::song::play(self, false)
            }
            "play" => self.transport(Control::Play),
            "playstop" => self.transport(Control::PlayStop),
            "stop" => {
                super::record::stop_take(self);
                self.transport(Control::Stop);
            }
            "erase" => {
                let t = self.t();
                let (now, off) = (self.now, self.rec_offset());
                let cmds = self.deck.control(
                    Control::Erase,
                    true,
                    now,
                    &t,
                    &mut self.session,
                    &self.kit,
                    off,
                );
                self.send(cmds);
                self.say(match self.screen {
                    ScreenId::Seq => "ERASE: press a pad to erase that sequence",
                    ScreenId::Chop => "ERASE: press a pad to remove its slice",
                    ScreenId::StepEdit => "ERASE: press a pad to erase its events",
                    _ if t.playing => {
                        "ERASE: hold a pad to erase its events as the playhead passes"
                    }
                    _ if t.armed => "ERASE: press a pad to erase its events",
                    _ => "ERASE: press a pad to erase its sample",
                });
            }
            "noterepeat" => {
                if self.note_repeat {
                    self.holds.mark_done("noterepeat");
                    self.set_note_repeat(false);
                } else {
                    self.set_note_repeat(true);
                }
            }
            "padbank" => {}
            "sampleselect" => self.set_screen(ScreenId::Browser),
            "taptempo" => self.transport(Control::TapTempo),
            "minus" | "plus" => self.minus_plus(if id == "plus" { 1 } else { -1 }),
            "b1" | "b2" | "b3" => self.press_b(usize::from(id.as_bytes()[1] - b'1'), false),
            "encoder" => {
                if !screen::get(self.screen).push(self, false) {
                    self.say(format!("the encoder push does nothing on {}", self.title()));
                }
            }
            "quit" if crate::host::DESKTOP => {
                self.closing();
                self.quit = true;
            }
            "save" => self.save_now(),
            "back" => self.go_back(),
            "inputpick" => self.set_screen(ScreenId::Settings),
            "help" => super::menu::toggle(self),
            "coach" => super::coach::tap(self),
            other => {
                let label = by_id(other).map_or(other, |b| b.label);
                self.say(format!("{label} is not in this app"));
            }
        }
    }

    fn press_shifted(&mut self, id: ControlId) {
        match id {
            "sample" => self.set_screen(ScreenId::InputConfig),
            "seq" => self.set_screen(ScreenId::StepEdit),
            "padfx" => self.set_screen(ScreenId::FlexBeat),
            "knobfx" => self.set_screen(ScreenId::FxSelect),
            "chop" => {
                let sel = self.sel;
                self.edit_pad(sel, |p| p.note_on = !p.note_on);
                let on = self.pad(sel).note_on;
                self.say(format!(
                    "pad {} {}",
                    self.pad_label(sel),
                    if on {
                        "NOTE ON — it plays while held"
                    } else {
                        "one shot"
                    }
                ));
            }
            "loop" => {
                let sel = self.sel;
                self.edit_pad(sel, |p| p.reverse = !p.reverse);
                let on = self.pad(sel).reverse;
                self.say(format!(
                    "pad {} reverse {}",
                    self.pad_label(sel),
                    if on { "on" } else { "off" }
                ));
            }
            "mute" => {
                for i in 0..PAD_COUNT {
                    self.edit_pad(i, |p| p.mute = false);
                }
                self.say("all pads unmuted");
            }
            "16levels" => {
                let (_, mut six) = levels::from_project(&self.session.project);
                six.kind = six.kind.cycle(1);
                self.set_levels(None, Some(six));
                self.say(format!("16 LEVELS type: {}", six.kind.name()));
            }
            "samplerecord" => super::record::recall(self),
            "seqrecord" => self.transport(Control::Recall),
            "play" if self.screen == ScreenId::Song && !self.t().playing => {
                super::song::play(self, true)
            }
            "play" => self.transport(Control::Continue),
            "erase" => self.start_copy(),
            "noterepeat" => {
                let d = if self.division.triplet() {
                    straight(self.division)
                } else {
                    triplet(self.division)
                };
                self.set_division(d);
            }
            "padbank" => {
                self.holds.mark_done("padbank");
                self.switch_bank(self.bank + BANKS - 1);
            }
            "sampleselect" => super::sample::save_sample(self),
            "taptempo" => {
                self.transport(Control::Metronome);
                let m = self.session.project.metronome;
                self.say(format!(
                    "metronome {}",
                    match m {
                        Metronome::Off => "off",
                        Metronome::On => "on",
                        Metronome::Record => "record only",
                    }
                ));
            }
            "minus" => self.transport(Control::Undo),
            "plus" => self.transport(Control::Redo),
            "b1" | "b2" | "b3" => self.press_b(usize::from(id.as_bytes()[1] - b'1'), true),
            "encoder" => {
                if !screen::get(self.screen).push(self, true) {
                    self.say(format!(
                        "SHIFT+the encoder push does nothing on {}",
                        self.title()
                    ));
                }
            }
            other => self.press_plain(other),
        }
    }

    fn press_b(&mut self, b: usize, shift: bool) {
        if self.note_repeat {
            let d = repeat_button(self, b, shift);
            if let Some(d) = Division::from_name(&d.label) {
                self.set_division(d);
            }
            return;
        }
        if super::erase_auto::press(self, b) || super::copy_with::press(self, b) {
            return;
        }
        if screen::get(self.screen).button(self, b, shift).is_some() {
            screen::get(self.screen).press(self, b, shift);
        } else {
            self.say(format!(
                "{}B{} does nothing on {}",
                if shift { "SHIFT+" } else { "" },
                b + 1,
                self.title()
            ));
        }
    }

    fn minus_plus(&mut self, dir: i32) {
        if self.note_repeat {
            let w = (self.ui.menus.repeat_window as i32 + dir).clamp(0, 1) as usize;
            self.ui.menus.repeat_window = w;
            let names: Vec<&str> = (0..3).map(|i| STRAIGHT[w + i].name()).collect();
            self.say(format!("B1-B3: {}", names.join(" ")));
            return;
        }
        if screen::get(self.screen).minus_plus(self, dir) {
            return;
        }
        let k = self.ui.menus.knob_sel;
        if !screen::turn_knob(self, k, dir, false) {
            self.say(format!("-/+ do nothing on {}", self.title()));
        }
    }

    fn go_back(&mut self) {
        if self.copy.take().is_some() {
            self.say("copy cancelled");
        } else if self.screen.is_menu() {
            self.close_menu();
        } else if self.screen != ScreenId::Sample {
            self.set_screen(ScreenId::Sample);
        }
    }

    pub(super) fn title(&self) -> String {
        screen::get(self.screen).title(self)
    }

    pub(super) fn release(&mut self, id: ControlId) {
        if self.holds.drag_shift == Some(id) {
            self.holds.drag_shift = None;
        }
        let Some(h) = self.holds.release(id) else {
            return;
        };
        let held = Holds::was_hold(&h, self.now);
        match id {
            "shift" => {
                if !h.used && !held {
                    self.holds.shift_latch = !self.holds.shift_latch;
                    self.say(if self.holds.shift_latch {
                        "SHIFT latched: the next control runs its SHIFT function"
                    } else {
                        "shift off"
                    });
                }
                self.copy_release();
            }
            "mute" if !h.done && held => {
                self.mute_mode = false;
                self.say("mute mode off");
            }
            "noterepeat" if !h.done && held && self.note_repeat => self.set_note_repeat(false),
            "padbank" if !h.used && !h.done => self.switch_bank(self.bank + 1),
            "knobfx" => super::knob_pick::released(self),
            "erase" => {
                let t = self.t();
                let (now, off) = (self.now, self.rec_offset());
                let cmds = self.deck.control(
                    Control::Erase,
                    false,
                    now,
                    &t,
                    &mut self.session,
                    &self.kit,
                    off,
                );
                self.send(cmds);
                let tap = !h.used && !h.done && !held;
                match &self.copy {
                    Some(c) if tap && c.to.is_empty() => {
                        self.copy = None;
                        super::latch::arm_copy(self);
                    }
                    None if tap => super::latch::arm_erase(self),
                    _ => self.copy_release(),
                }
            }
            "b1" | "b2" | "b3" => {
                let b = usize::from(id.as_bytes()[1] - b'1');
                screen::get(self.screen).release(self, b);
            }
            _ => {}
        }
    }

    pub(super) fn turn(&mut self, id: ControlId, steps: i32, shift: bool) {
        let shifted = shift || self.shift();
        if self.holds.shift_latch {
            self.holds.spend_shift();
        }
        self.holds.use_all();
        if super::knob_pick::takes(self, id) {
            let dir = if id == "encoder" { steps } else { -steps };
            super::knob_pick::step(self, dir);
            return;
        }
        match id {
            "k1" | "k2" | "k3" => {
                let k = usize::from(id.as_bytes()[1] - b'1');
                if self.holds.is_down("erase") {
                    super::erase_auto::ask(self, k, shifted);
                    return;
                }
                self.ui.menus.knob_sel = k;
                let said = self.session.message.clone();
                if !screen::turn_knob(self, k, steps.signum(), shifted) {
                    self.say(format!("K{} does nothing on {}", k + 1, self.title()));
                    return;
                }
                for _ in 1..steps.unsigned_abs() {
                    screen::turn_knob(self, k, steps.signum(), shifted);
                }
                if self.session.message == said
                    && let Some(knob) = screen::knob_for(self, k, shifted)
                {
                    self.say(format!("{} {}", knob.label, knob.display));
                }
            }
            "encoder" => {
                if self.holds.is_down("taptempo") {
                    self.nudge_bpm(steps, shifted);
                    return;
                }
                if screen::get(self.screen).encoder(self).is_some() {
                    screen::get(self.screen).turn_encoder(self, steps, shifted);
                } else {
                    self.say(format!("the encoder does nothing on {}", self.title()));
                }
            }
            "mainvolume" => {
                let v = (self.session.project.main_volume + steps as f64 * 0.01).clamp(0.0, 1.0);
                self.session.project.main_volume = v;
                self.session.dirty = true;
                self.send([Command::MainVolume(v)]);
                self.say(format!("MAIN VOLUME {:.0}%", v * 100.0));
            }
            "fader" if self.holds.is_down("erase") => super::erase_auto::ask_fader(self),
            "fader" if !screen::get(self.screen).fader(self, steps) => {
                super::menus::fader_step(self, steps);
            }
            "arrows" if screen::get(self.screen).rows(self).is_some() => {
                super::rows::act(self, RowAction::Move(-steps));
            }
            "arrows" if !screen::get(self.screen).minus_plus(self, steps) => {
                self.minus_plus(steps);
            }
            _ => {}
        }
    }

    /// TAP TEMPO held + the encoder: the tempo, 1 BPM a detent (0.1 with SHIFT).
    pub(super) fn nudge_bpm(&mut self, steps: i32, fine: bool) {
        let seq = self.seq_index();
        let now = self.session.project.sequence_bpm(seq);
        let step = if fine { 0.1 } else { 1.0 };
        self.set_bpm(now + steps as f64 * step);
    }

    pub(super) fn set_bpm(&mut self, bpm: f64) {
        let seq = self.seq_index();
        let v = ((bpm * 10.0).round() / 10.0).clamp(30.0, 300.0);
        let p = &mut self.session.project;
        if p.bpm_mode == mpc_core::project::BpmMode::Seq {
            p.sequences[seq].bpm = v;
        } else {
            p.bpm = v;
        }
        self.session.dirty = true;
        let warps = Command::Warps(Box::new(mpc_core::WarpSet::build(
            &self.kit,
            &crate::transport::tempos(&self.session.project),
        )));
        let tempo = if self.session.project.bpm_mode == mpc_core::project::BpmMode::Seq {
            self.deck.sequence_command(seq, &self.session)
        } else {
            Command::Bpm(v)
        };
        self.send([warps, tempo]);
        self.say(format!("{v:.1} BPM"));
    }

    /// Step Edit nudges the event with the fader: each 1/32 of travel is one step.
    pub(super) fn fader_steps(&mut self, to: f64) {
        let from = *self.ui.step.fader.get_or_insert(to);
        let steps = ((to - from) * 32.0).trunc() as i32;
        if steps != 0 {
            self.ui.step.fader = Some(from + f64::from(steps) / 32.0);
            screen::get(ScreenId::StepEdit).fader(self, steps.signum() * steps.abs().min(8));
        }
    }

    pub(super) fn set(&mut self, id: ControlId, value: f32) {
        self.holds.use_all();
        if self.holds.shift_latch {
            self.holds.spend_shift();
            self.holds.drag_shift = Some(id);
        }
        let erase = self.holds.is_down("erase");
        match id {
            "fader" if erase => super::erase_auto::ask_fader(self),
            k @ ("k1" | "k2" | "k3") if erase => {
                let shift = self.shift();
                super::erase_auto::ask(self, usize::from(k.as_bytes()[1] - b'1'), shift);
            }
            "fader" if self.screen == ScreenId::StepEdit => self.fader_steps(value as f64),
            "fader" => {
                super::takeover::move_fader(self, super::takeover::From::Panel, value as f64)
            }
            "mainvolume" => {
                let v = value.clamp(0.0, 1.0) as f64;
                self.session.project.main_volume = v;
                self.session.dirty = true;
                self.send([Command::MainVolume(v)]);
            }
            k @ ("k1" | "k2" | "k3") => {
                let i = usize::from(k.as_bytes()[1] - b'1');
                let from = super::takeover::From::Panel;
                if !super::takeover::move_knob(self, from, i, value as f64) {
                    self.say(format!("K{} does nothing on {}", i + 1, self.title()));
                }
            }
            _ => {}
        }
    }

    pub(super) fn dead(&mut self, id: ControlId, shift: bool) {
        let label = by_id(id).map_or(id, |b| b.label);
        let shifted = shift || self.shift();
        let why = match (id, self.screen) {
            ("chop" | "loop" | "16levels", _) => "only in Sample Mode".to_string(),
            _ => format!("on {}", self.title()),
        };
        self.say(format!(
            "{}{label} does nothing {why}",
            if shifted { "SHIFT+" } else { "" }
        ));
    }
}
