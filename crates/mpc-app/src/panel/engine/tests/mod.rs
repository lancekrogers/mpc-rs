//! The engine model driven by panel actions over the null audio backend.

mod chop;
mod chop_edit;
mod coach_lines;
mod copy_with;
mod expressive;
mod fx;
mod fx_ui;
mod knob_pick;
mod latch;
mod learner;
mod lessons;
mod media;
mod media_clips;
mod menus;
mod menus_ui;
mod midi;
mod mute_rec;
mod navigation;
mod pad_fx;
mod pad_params;
mod pads;
pub(super) mod persist;
mod preview;
mod project;
mod rec_length;
mod record;
mod record_ui;
mod resample_one;
mod resample_pads;
mod safety;
mod sample;
mod screens;
pub(super) mod seq;
mod seq_ui;
pub mod sheets;
mod silent;
mod song;
mod song_ui;
mod tablet;
mod term_mpc;
mod touch_hits;
mod transport;
mod undo_rec;
mod walk;
mod window;
mod workflows;

use crate::panel::gfx;
use std::path::PathBuf;

use mpc_audio::NullBackend;
use mpc_core::Player;

use super::EngineModel;
use crate::app::Audio;
use crate::panel::model::{Contact, PanelAction, PanelModel, PanelView};
use crate::session::Session;

pub const RATE: u32 = 44_100;

pub struct Rig {
    pub m: EngineModel,
    /// Seconds of audio pulled so far: the clock the model sees.
    pub now: f64,
    pub audio: Vec<f32>,
    next_touch: u64,
}

pub fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("mpc-rs-engine-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

impl Rig {
    pub fn with(session: Session, kit: mpc_core::Kit, fx: bool) -> Rig {
        let mut player = Player::new(kit.clone(), &session.project, RATE);
        if fx {
            player.install_fx(&session.project);
        }
        let (controller, backend) = NullBackend::new(player, 2);
        let audio = Audio::Null {
            controller,
            backend: Box::new(backend),
        };
        let mut m = EngineModel::new(session, kit, audio, RATE);
        m.begin(1.0);
        m.tick(1.0);
        Rig {
            m,
            now: 1.0,
            audio: Vec::new(),
            next_touch: 1,
        }
    }

    /// The bundled kit at 120 BPM with empty one-bar sequences.
    pub fn bundled() -> Rig {
        let (mut s, kit) = Session::bundled().unwrap();
        s.project.bpm = 120.0;
        for q in &mut s.project.sequences {
            q.bars = 1;
            q.events.clear();
        }
        Rig::with(s, kit, false)
    }

    /// A new project folder from the bundled kit.
    pub fn project(dir: &std::path::Path, fx: bool) -> Rig {
        let (mut s, kit) = Session::open(dir).unwrap();
        s.project.bpm = 120.0;
        for q in &mut s.project.sequences {
            q.bars = 1;
            q.events.clear();
        }
        Rig::with(s, kit, fx)
    }

    pub fn act(&mut self, a: PanelAction) {
        self.m.begin(self.now);
        self.m.act(a);
    }

    pub fn press(&mut self, control: &'static str) {
        self.act(PanelAction::Press {
            control,
            contact: Contact::Mouse,
            shift: false,
        });
    }

    pub fn release(&mut self, control: &'static str) {
        self.act(PanelAction::Release {
            control,
            contact: Contact::Mouse,
        });
    }

    pub fn tap(&mut self, control: &'static str) {
        self.press(control);
        self.release(control);
    }

    /// SHIFT held while `control` is tapped.
    pub fn shift_tap(&mut self, control: &'static str) {
        self.press("shift");
        self.tap(control);
        self.release("shift");
    }

    pub fn pad_down(&mut self, pad: usize, velocity: u8) -> Contact {
        let c = Contact::Touch(self.next_touch);
        self.next_touch += 1;
        self.act(PanelAction::PadDown {
            pad,
            velocity,
            contact: c,
            shift: false,
        });
        c
    }

    pub fn pad_up(&mut self, pad: usize, contact: Contact) {
        self.act(PanelAction::PadUp { pad, contact });
    }

    pub fn hit(&mut self, pad: usize, velocity: u8) {
        let c = self.pad_down(pad, velocity);
        self.pad_up(pad, c);
    }

    pub fn turn(&mut self, control: &'static str, steps: i32) {
        self.act(PanelAction::Turn {
            control,
            steps,
            shift: false,
        });
    }

    /// A knob or the fader dragged to an absolute position.
    pub fn set(&mut self, control: &'static str, value: f32) {
        self.act(PanelAction::Set { control, value });
    }

    /// K`k`'s parameter, 0..1, as the knob row shows it.
    pub fn knob(&self, k: usize) -> f32 {
        crate::panel::engine::screen::knob_for(&self.m, k, false)
            .expect("K edits something here")
            .meter
    }

    /// Renders `seconds` of audio in 512-frame callbacks, ticking the model after each.
    pub fn run(&mut self, seconds: f64) -> Vec<f32> {
        let frames = (seconds * RATE as f64).round() as usize;
        let mut out = Vec::with_capacity(frames * 2);
        let mut done = 0;
        while done < frames {
            let n = (frames - done).min(512);
            let block = self.m.backend().unwrap().pull(n);
            out.extend(block);
            done += n;
            self.now += n as f64 / RATE as f64;
            self.m.begin(self.now);
            self.m.tick(self.now);
        }
        self.audio.extend_from_slice(&out);
        out
    }

    /// SHIFT held while pad `pad` (0-based, bank A) is pressed: its printed function.
    pub fn shift_pad(&mut self, pad: usize) {
        self.press("shift");
        self.hit(pad, 100);
        self.release("shift");
    }

    /// Ticks until the background export is written.
    pub fn finish_export(&mut self) {
        for _ in 0..2000 {
            if self.m.ui.song.export.is_none() {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
            self.m.tick(self.now);
        }
        panic!("export did not finish");
    }

    pub fn view(&self) -> PanelView {
        self.m.view()
    }

    pub fn status(&self) -> String {
        self.m.session.message.clone()
    }

    /// The label of the B1-B3 tab `b` on the display.
    pub fn tab(&self, b: usize) -> String {
        fn of(s: &gfx::Screen, b: usize) -> String {
            match s {
                gfx::Screen::Sample(s) => s.tabs[b].label.clone(),
                gfx::Screen::List(s) => s.buttons[b]
                    .as_ref()
                    .map_or(String::new(), |x| x.label.clone()),
                gfx::Screen::Grid(s) => s.buttons[b]
                    .as_ref()
                    .map_or(String::new(), |x| x.label.clone()),
                gfx::Screen::NameEntry(s) => s.buttons[b]
                    .as_ref()
                    .map_or(String::new(), |x| x.label.clone()),
                gfx::Screen::Popup { under, .. } => of(under, b),
                _ => String::new(),
            }
        }
        of(&self.view().gfx.expect("every screen is drawn"), b)
    }

    /// Every word the graphical display is given.
    pub fn text(&self) -> String {
        format!("{:?}", self.view().gfx.expect("every screen is drawn"))
    }

    pub fn healthy(&self) {
        let s = self.m.controller().unwrap().status();
        assert_eq!(s.dropped_commands(), 0, "commands dropped");
        assert_eq!(s.leaked(), 0, "replaced data leaked");
    }
}

pub fn peak(x: &[f32]) -> f32 {
    x.iter().fold(0.0, |m, v| m.max(v.abs()))
}
