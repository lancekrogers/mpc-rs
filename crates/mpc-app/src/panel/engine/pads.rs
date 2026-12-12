//! Pads: SHIFT runs the printed function; COPY, ERASE, PAD BANK, SAMPLE and MUTE take the
//! press next; then the screen; else the pad plays. Each release undoes what its press did.

use mpc_audio::Command;
use mpc_core::PADS;
use mpc_core::sample_edit::erase_sample;
use mpc_core::seqtools::{double_seq, double_speed, erase_sequence, half_seq, half_speed};

use super::EngineModel;
use super::screen::{self, PadUse, ScreenId};
use crate::input::PadAction;
use crate::panel::model::Contact;
use crate::panel::table::pad_binding;
use crate::transport::Control;

/// What a held pad does when it is let go.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    /// Release the voice (Note On, held notes, Note Repeat).
    Play,
    /// Hand the release to the screen it was pressed on.
    Screen(ScreenId),
    Nothing,
}

impl EngineModel {
    pub(super) fn pad_down(&mut self, local: usize, velocity: u8, contact: Contact, shift: bool) {
        let local = local.min(PADS - 1);
        let abs = self.bank * PADS + local;
        let shifted = shift || self.shift();
        self.holds.use_all();
        let role = if shifted && self.copy.is_none() {
            self.holds.spend_shift();
            self.pad_function(local);
            Role::Nothing
        } else {
            self.pad_press(local, abs, velocity)
        };
        if let Some((old, old_role)) = self.held_pads.insert(contact, (abs, role)) {
            self.let_go(old, old_role);
        }
    }

    pub(super) fn pad_up(&mut self, contact: Contact) {
        if let Some((pad, role)) = self.held_pads.remove(&contact) {
            self.let_go(pad, role);
        }
    }

    fn let_go(&mut self, pad: usize, role: Role) {
        match role {
            Role::Play => {
                let t = self.t();
                let cmds = self
                    .deck
                    .pad(PadAction::Release { pad }, &t, &mut self.session);
                self.send(cmds);
                let has = self.sample_name(pad).is_some();
                self.pad_out(pad, None, has);
            }
            Role::Screen(id) => screen::get(id).pad_up(self, pad),
            Role::Nothing => {}
        }
    }

    fn pad_press(&mut self, local: usize, abs: usize, velocity: u8) -> Role {
        if let Some(role) = super::latch::pad(self, local, abs, velocity) {
            return role;
        }
        if let Some(copy) = self.copy.as_mut() {
            match copy.to.iter().position(|&t| t == abs) {
                Some(i) => {
                    copy.to.remove(i);
                }
                None => copy.to.push(abs),
            }
            let n = copy.to.len();
            self.say(format!(
                "COPY to {n} {}: let go of SHIFT and ERASE to copy",
                if n == 1 { "target" } else { "targets" }
            ));
            return Role::Nothing;
        }
        if self.holds.is_down("erase") {
            return self.erase_pad(local, abs, velocity);
        }
        if self.holds.is_down("padbank") && local < 8 {
            self.holds.mark_done("padbank");
            self.bank = local;
            self.say(format!("pad bank {}", (b'A' + local as u8) as char));
            return Role::Nothing;
        }
        if self.holds.is_down("sample") {
            self.sel = abs;
            let name = self.sample_name(abs).unwrap_or("empty").to_string();
            self.say(format!("pad {} selected · {name}", self.pad_label(abs)));
            return Role::Nothing;
        }
        let samples = matches!(self.screen, ScreenId::Sample | ScreenId::Chop)
            || self.screen == ScreenId::Seq && super::seq::pads_play(self);
        if self.mute_mode && samples {
            let shown =
                self.kit.pads[abs].mute || self.controller().is_some_and(|c| c.status().muted(abs));
            if shown != self.kit.pads[abs].mute {
                self.kit.pads[abs].mute = shown;
                self.flush();
            }
            self.edit_pad(abs, |p| p.mute = !shown);
            let muted = self.pad(abs).mute;
            let t = self.t();
            self.say(format!(
                "pad {} {}{}",
                self.pad_label(abs),
                if muted { "muted" } else { "unmuted" },
                if t.recording {
                    format!(
                        " - recorded into SEQ {} (ERASE + MUTE erases)",
                        t.sequence + 1
                    )
                } else {
                    String::new()
                }
            ));
            return Role::Nothing;
        }
        let s = screen::get(self.screen);
        match s.pad(self, local, velocity) {
            PadUse::Used => Role::Nothing,
            PadUse::Held => Role::Screen(self.screen),
            PadUse::Play => self.play(abs, velocity),
        }
    }

    /// A live hit of `pad`, as the transport bar's pads play.
    /// Pad MIDI Out: the pad's note on the MIDI Out Channel, when the setting lets it send.
    fn pad_out(&self, pad: usize, velocity: Option<u8>, has_sample: bool) {
        let Some(link) = &self.link else {
            return;
        };
        let Some(note) = link.map.notes.notes_for(pad as u8).next() else {
            return;
        };
        match velocity {
            Some(v) => link.pad_hit(note, v, has_sample),
            None => link.pad_release(note, has_sample),
        }
    }

    pub(super) fn play(&mut self, pad: usize, velocity: u8) -> Role {
        let t = self.t();
        if matches!(self.screen, ScreenId::Sample | ScreenId::Chop) {
            self.sel = pad;
        }
        let six = mpc_core::levels::from_project(&self.session.project).1;
        let source = if six.on { six.pad } else { pad };
        let cmds = self
            .deck
            .pad(PadAction::Hit { pad, velocity }, &t, &mut self.session);
        self.send(cmds);
        self.flash[pad] = self.now;
        let name = self.sample_name(source).map(str::to_string);
        self.pad_out(pad, Some(velocity), name.is_some());
        let label = self.pad_label(pad);
        if super::silent::report(self, source, &label) {
        } else if t.count_in {
            let (beat, of) = self.count_in_beat();
            self.say(format!(
                "count-in {beat}/{of}: this hit is not recorded; recording starts on the bar"
            ));
        } else if t.armed && !t.playing {
            self.say("SEQ REC is armed but not playing: PLAY starts the take");
        } else if t.recording {
            self.say(format!("RECORDING SEQ {} · pad {label}", t.sequence + 1));
        } else {
            self.say(format!(
                "pad {label} · {} · vel {velocity}",
                name.unwrap_or_default()
            ));
        }
        Role::Play
    }

    pub(super) fn erase_pad(&mut self, local: usize, abs: usize, velocity: u8) -> Role {
        let t = self.t();
        match self.screen {
            ScreenId::Chop => {
                super::chop::remove_slice(self, local);
                return Role::Nothing;
            }
            ScreenId::StepEdit => {
                super::stepedit::erase_pad_events(self, abs);
                return Role::Nothing;
            }
            ScreenId::Seq if !t.recording && !t.armed && !t.count_in => {
                let index = abs;
                self.undo_point(format!("erase SEQ {}", index + 1));
                let seq = erase_sequence(&self.session.project.sequences[index]);
                self.session.project.sequences[index] = seq;
                self.sequence_changed(index);
                self.ui.erased_seq = Some(index);
                self.say(format!("SEQ {} erased (SHIFT + - undoes)", index + 1));
                return Role::Nothing;
            }
            _ => {}
        }
        if t.armed && !t.playing {
            super::erase_auto::ask_events(self, abs);
            return Role::Nothing;
        }
        if t.playing {
            let _ = velocity;
            if !t.recording {
                let label = self.pad_label(abs);
                self.undo_point(format!(
                    "erase pad {label} events in SEQ {}",
                    t.sequence + 1
                ));
            }
            let cmds = self.deck.erase_hit(abs, &t, &mut self.session);
            self.send(cmds);
            return Role::Play;
        }
        if self.kit.pads[abs].sample.is_none() {
            self.say(format!("pad {} is already empty", self.pad_label(abs)));
            return Role::Nothing;
        }
        let label = self.pad_label(abs);
        self.undo_point(format!("erase pad {label}"));
        erase_sample(&mut self.session.project, abs);
        self.kit.pads[abs].sample = None;
        self.session.dirty = true;
        self.ui.erased = Some(abs);
        self.say(format!(
            "pad {} sample erased (SHIFT + - undoes)",
            self.pad_label(abs)
        ));
        Role::Nothing
    }

    /// SHIFT + pad: the function printed under it.
    fn pad_function(&mut self, local: usize) {
        let name = pad_binding(local).shift_label.unwrap_or("");
        match local {
            0 => {
                let (full, _) = mpc_core::levels::from_project(&self.session.project);
                self.session
                    .project
                    .rest
                    .insert("fullLevel".into(), serde_json::json!(!full));
                self.session.dirty = true;
                self.say(format!(
                    "FULL LEVEL {}",
                    if full {
                        "off"
                    } else {
                        "on — every hit at full velocity"
                    }
                ));
            }
            1 | 2 | 5 | 6 => self.transform_sequence(local),
            3 => {
                let t = self.t();
                let (now, off) = (self.now, self.rec_offset());
                let cmds = self.deck.control(
                    Control::CountIn,
                    true,
                    now,
                    &t,
                    &mut self.session,
                    &self.kit,
                    off,
                );
                self.send(cmds);
            }
            4 => self.set_screen(ScreenId::Compressor),
            7 => self.set_screen(ScreenId::MidiConfig),
            8 => self.set_screen(ScreenId::Fader),
            9 => {
                let p = &mut self.session.project;
                p.rec_quantize = !p.rec_quantize;
                let (on, q) = (p.rec_quantize, p.q);
                self.session.dirty = true;
                self.configure();
                self.say(format!(
                    "REC QUANTIZE {}",
                    if on {
                        format!("on ({})", q.name())
                    } else {
                        "off".into()
                    }
                ));
            }
            10 => self.set_screen(ScreenId::Resample),
            11 => self.set_screen(ScreenId::Song),
            12 => super::sample::trim(self),
            13 => self.set_screen(ScreenId::TimeCorrect),
            14 => {
                let sel = self.sel;
                self.edit_pad(sel, |p| {
                    p.warp_mode = match p.warp_mode {
                        mpc_core::WarpMode::Stretch => mpc_core::WarpMode::Pitch,
                        mpc_core::WarpMode::Pitch => mpc_core::WarpMode::Stretch,
                    }
                });
                let mode = self.pad(sel).warp_mode;
                self.say(format!(
                    "WARP mode {} on pad {}",
                    if mode == mpc_core::WarpMode::Pitch {
                        "Pitch"
                    } else {
                        "Time Stretch"
                    },
                    self.pad_label(sel)
                ));
            }
            15 => self.set_screen(ScreenId::Project),
            _ => self.say(name.to_string()),
        }
    }

    /// The sequencer settings changed in the project: the engine gets them.
    pub(super) fn configure(&mut self) {
        let cfg = mpc_core::seq::SeqConfig {
            rec_offset: self.rec_offset() as f64,
            ..mpc_core::seq::SeqConfig::of(&self.session.project)
        };
        self.send([Command::Configure(Box::new(cfg))]);
    }

    fn transform_sequence(&mut self, local: usize) {
        let i = self.seq_index();
        let sig = self.session.project.time_sig;
        let seq = &self.session.project.sequences[i];
        let (name, next) = match local {
            1 => ("HALF SEQ", half_seq(seq, sig)),
            2 => ("DOUBLE SEQ", double_seq(seq, sig)),
            5 => ("HALF SPEED", half_speed(seq, sig)),
            _ => ("DOUBLE SPEED", double_speed(seq)),
        };
        let Some(next) = next else {
            self.say(format!("{name}: SEQ {} can't change", i + 1));
            return;
        };
        self.undo_point(format!("{} SEQ {}", name.to_lowercase(), i + 1));
        let bars = next.bars;
        self.session.project.sequences[i] = next;
        self.sequence_changed(i);
        self.say(format!(
            "{name}: SEQ {} is {bars} bar{}",
            i + 1,
            if bars == 1 { "" } else { "s" }
        ));
    }
}
