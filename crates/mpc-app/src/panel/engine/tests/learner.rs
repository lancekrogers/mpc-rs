//! A newcomer at the window: real pointer, touch and key events, one per frame, through
//! `eframe::App::ui`, the engine's sound pulled frame by frame. Each lesson step is checked as
//! it shows (its controls outlined in the drawn pixels) and as it finishes; with
//! `MPC_LEARN_SHOTS=<dir>` every step is written as a PNG.

use std::path::PathBuf;

use egui::{Event, Key, Modifiers, MouseWheelUnit, PointerButton, Pos2, TouchDeviceId};
use egui::{TouchId, TouchPhase, vec2};

use super::{RATE, Rig, peak};
use crate::panel::engine::EngineModel;
use crate::panel::engine::learn::{self, LESSONS, Phase};
use crate::panel::layout::Layout;
use crate::panel::model::PanelModel;
use crate::panel::render::Stage;
use crate::panel::{Panel, PanelApp, palette as pal};

pub const FPS: f64 = 30.0;

pub struct Learner {
    app: PanelApp<EngineModel>,
    frame: eframe::Frame,
    stage: Stage,
    pub size: [f32; 2],
    pub touch: bool,
    shots: Option<PathBuf>,
    /// Loudest sample pulled since the step began.
    pub heard: f32,
    pointer: Pos2,
    shot_no: usize,
    pub steps_seen: usize,
    pub wrong_notes: Vec<String>,
    /// A fake input and how loud the sound at it is now.
    pub input: Option<(mpc_audio::fake::FakeControl, f32)>,
    sung: usize,
    /// Every coach and status line seen at a step's start and end.
    pub lines: std::collections::BTreeSet<String>,
}

impl Learner {
    pub fn new(r: Rig, size: [f32; 2], practice: PathBuf) -> Learner {
        let m = r.m.with_practice(practice);
        let shots = std::env::var("MPC_LEARN_SHOTS")
            .ok()
            .map(|d| PathBuf::from(d).join(format!("{}x{}", size[0], size[1])));
        if let Some(d) = &shots {
            std::fs::create_dir_all(d).unwrap();
        }
        let mut l = Learner {
            app: PanelApp {
                panel: Panel::new(m),
                on_quit: |_| {},
            },
            frame: eframe::Frame::_new_kittest(),
            stage: Stage::new(size, 1.0, r.now),
            size,
            touch: false,
            shots,
            heard: 0.0,
            pointer: Pos2::ZERO,
            shot_no: 0,
            steps_seen: 0,
            wrong_notes: Vec::new(),
            input: None,
            sung: 0,
            lines: Default::default(),
        };
        l.idle(2);
        l
    }

    pub fn m(&self) -> &EngineModel {
        &self.app.panel.model
    }

    pub fn m_mut(&mut self) -> &mut EngineModel {
        &mut self.app.panel.model
    }

    pub fn layout(&self) -> Layout {
        self.app.panel.drawn_layout().unwrap().clone()
    }

    pub fn send(&mut self, events: Vec<Event>) {
        if let Some((ctl, level)) = &self.input {
            let n = (48_000.0 / FPS) as usize;
            let at = self.sung;
            let data: Vec<f32> = (at..at + n)
                .map(|i| level * (i as f32 * 0.05).sin())
                .collect();
            for block in data.chunks(480) {
                ctl.feed(block);
            }
            self.sung += n;
            std::thread::sleep(std::time::Duration::from_millis(4));
        }
        let frames = (RATE as f64 / FPS).round() as usize;
        let block = self.app.panel.model.backend().unwrap().pull(frames);
        self.heard = self.heard.max(peak(&block));
        let (app, frame) = (&mut self.app, &mut self.frame);
        self.stage
            .frame(events, 1.0 / FPS, |ui| eframe::App::ui(app, ui, frame));
    }

    /// The sound at the fake input gets this loud.
    pub fn sing(&mut self, level: f32) {
        if let Some((_, l)) = self.input.as_mut() {
            *l = level;
        }
    }

    pub fn idle(&mut self, frames: usize) {
        for _ in 0..frames {
            self.send(Vec::new());
        }
    }

    pub fn wait(&mut self, seconds: f64) {
        self.idle((seconds * FPS).round() as usize);
    }

    fn at(&self, id: &str) -> Pos2 {
        let l = self.layout();
        match id {
            "display" => l.display.center(),
            _ => l
                .get(id)
                .unwrap_or_else(|| panic!("{id} is not on the panel"))
                .rect
                .center(),
        }
    }

    fn down_at(&mut self, p: Pos2) {
        self.pointer = p;
        if self.touch {
            self.send(vec![touch(TouchPhase::Start, p)]);
        } else {
            self.send(vec![Event::PointerMoved(p)]);
            self.send(vec![Event::PointerButton {
                pos: p,
                button: PointerButton::Primary,
                pressed: true,
                modifiers: Modifiers::NONE,
            }]);
        }
    }

    fn up(&mut self) {
        let p = self.pointer;
        if self.touch {
            self.send(vec![touch(TouchPhase::End, p)]);
        } else {
            self.send(vec![Event::PointerButton {
                pos: p,
                button: PointerButton::Primary,
                pressed: false,
                modifiers: Modifiers::NONE,
            }]);
        }
        self.idle(1);
    }

    pub fn tap_at(&mut self, p: Pos2) {
        self.down_at(p);
        self.up();
    }

    pub fn tap(&mut self, id: &str) {
        let p = self.at(id);
        self.tap_at(p);
    }

    /// SHIFT tapped (it latches for the next control), then `id`.
    pub fn shift_tap(&mut self, id: &str) {
        self.tap("shift");
        self.tap(id);
    }

    pub fn hold(&mut self, id: &str, seconds: f64) {
        let p = self.at(id);
        self.down_at(p);
        self.wait(seconds);
        self.up();
    }

    /// Pads tapped at even times over `seconds`.
    pub fn play(&mut self, pads: &[&str], seconds: f64) {
        let gap = seconds / pads.len() as f64;
        for id in pads {
            self.tap(id);
            self.wait((gap - 3.0 / FPS).max(0.0));
        }
    }

    /// The mouse wheel over a knob or the encoder, a step per notch (+ turns right); by
    /// touch, a drag up or down instead.
    pub fn wheel(&mut self, id: &str, steps: i32) {
        if self.touch {
            self.drag(id, -18.0 * steps as f32);
            return;
        }
        let p = self.at(id);
        self.send(vec![Event::PointerMoved(p)]);
        for _ in 0..steps.abs() {
            self.send(vec![Event::MouseWheel {
                unit: MouseWheelUnit::Line,
                delta: vec2(0.0, steps.signum() as f32),
                modifiers: Modifiers::NONE,
                phase: TouchPhase::Move,
                source: egui::MouseWheelSource::Unknown,
            }]);
        }
        self.idle(1);
    }

    /// A finger (or the mouse) drags a knob up (`dy` < 0 turns it right).
    pub fn drag(&mut self, id: &str, dy: f32) {
        let p = self.at(id);
        self.down_at(p);
        for i in 1..=6 {
            let q = p + vec2(0.0, dy * i as f32 / 6.0);
            self.pointer = q;
            if self.touch {
                self.send(vec![touch(TouchPhase::Move, q)]);
            } else {
                self.send(vec![Event::PointerMoved(q)]);
            }
        }
        self.up();
    }

    pub fn key(&mut self, key: Key, modifiers: Modifiers) {
        for pressed in [true, false] {
            self.send(vec![Event::Key {
                key,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers,
            }]);
        }
        self.idle(1);
    }

    /// Row `i` of the list showing: on the big list if one is up, else on the display.
    pub fn row(&mut self, i: usize) {
        let l = self.layout();
        let view = self.app.panel.model.view();
        let r = if let Some(s) = &view.sheet {
            let off = self.app.panel.input.sheet_offset();
            crate::panel::sheet::place(&l, s, off).row(i)
        } else {
            let g = view.gfx.as_ref().unwrap();
            crate::panel::gfx::list_rows(l.display, l.unit, 1.0, g)
                .and_then(|rows| rows.shown.into_iter().find(|(j, _)| *j == i))
                .map(|(_, r)| r)
        };
        let r = r.unwrap_or_else(|| panic!("row {i} is not drawn"));
        self.tap_at(r.center());
    }

    pub fn run(&self) -> Option<(usize, usize, Phase)> {
        let r = self.m().ui.learn.run.as_ref()?;
        Some((r.lesson, r.at, r.phase))
    }

    pub fn band(&self) -> crate::panel::model::Band {
        self.m().view().learn.band.expect("the lesson band shows")
    }

    pub fn shot(&mut self, name: &str) {
        let Some(dir) = self.shots.clone() else {
            return;
        };
        let lesson = self.run().map_or(99, |r| r.0 + 1);
        let c = self.stage.canvas();
        c.write_png(&dir.join(format!("{lesson:02}-{:03}-{name}.png", self.shot_no)));
        self.shot_no += 1;
    }

    /// The lesson's outline is drawn round `id`: enough of the ring is the lesson colour.
    fn outlined(&self, id: &str) -> bool {
        let l = self.layout();
        let view = self.m().view();
        let Some(r) = crate::panel::learn_draw::target_in(&l, &view, id) else {
            return false;
        };
        let ring = crate::panel::learn_draw::ring(&l, r).expand(8.0);
        let c = self.stage.canvas_in(ring);
        let inner = crate::panel::learn_draw::ring(&l, r).shrink(1.0);
        let want = pal::LEARN;
        let close = |p: [u8; 3]| {
            let d = |a: u8, b: u8| (a as i32 - b as i32).abs();
            d(p[0], want.r()) + d(p[1], want.g()) + d(p[2], want.b()) < 90
        };
        let x0 = ring.left().max(0.0) as usize;
        let y0 = ring.top().max(0.0) as usize;
        let x1 = (ring.right() as usize).min(c.width);
        let y1 = (ring.bottom() as usize).min(c.height);
        let mut on = 0;
        let mut edge = 0;
        for y in y0..y1 {
            for x in x0..x1 {
                if inner.contains(Pos2::new(x as f32 + 0.5, y as f32 + 0.5)) {
                    continue;
                }
                edge += 1;
                if close(c.rgb(x, y)) {
                    on += 1;
                }
            }
        }
        edge > 0 && on * 5 >= edge
    }

    /// The step showing now: its words are in the band and its controls outlined.
    fn check_showing(&mut self) -> (usize, usize) {
        let (lesson, at, phase) = self.run().expect("a lesson runs");
        assert_eq!(
            phase,
            Phase::Doing,
            "lesson {} step {} is waiting",
            lesson + 1,
            at + 1
        );
        let run = self.m().ui.learn.run.as_ref().unwrap();
        let step = run.step();
        let band = self.band();
        assert_eq!(band.text, step.say);
        let l = self.layout();
        let view = self.m().view();
        let covered = view
            .sheet
            .as_ref()
            .map(|s| crate::panel::sheet::place(&l, s, self.app.panel.input.sheet_offset()).area);
        let shown: Vec<_> = step
            .controls
            .iter()
            .filter(|id| {
                let r = crate::panel::learn_draw::target(&l, id).unwrap();
                **id == "display" || !covered.is_some_and(|c| c.intersects(r))
            })
            .collect();
        assert!(
            !shown.is_empty(),
            "lesson {} step {}: every control is covered",
            lesson + 1,
            at + 1
        );
        for id in shown {
            assert!(
                self.outlined(id),
                "lesson {} step {}: {id} is not outlined at {:?}",
                lesson + 1,
                at + 1,
                self.size
            );
        }
        self.steps_seen += 1;
        (lesson, at)
    }

    /// One step: its controls outlined, `does` done, and the step finished with its
    /// "what just happened" shown; then on to the next.
    pub fn step(&mut self, does: impl FnOnce(&mut Learner)) {
        self.idle(1);
        let (lesson, at) = self.check_showing();
        self.shot(&format!("step{:02}", at + 1));
        self.heard = 0.0;
        self.note_lines();
        does(self);
        self.note_lines();
        let mut left = (5.0 * FPS) as usize;
        while matches!(self.run(), Some((l, a, Phase::Doing)) if l == lesson && a == at) {
            assert!(
                left > 0,
                "lesson {} step {} ({}) did not finish: {:?} on {:?}, said {:?}",
                lesson + 1,
                at + 1,
                self.band().text,
                self.band().note,
                self.m().screen,
                self.m().session.message
            );
            left -= 1;
            std::thread::sleep(std::time::Duration::from_millis(2));
            self.idle(1);
        }
        if let Some((_, _, Phase::Done(_))) = self.run() {
            let band = self.band();
            assert!(band.done && band.text.starts_with("Done."), "{band:?}");
            self.wait(0.3);
            self.shot(&format!("step{:02}-done", at + 1));
            let mut left = ((learn::CONFIRM + 1.0) * FPS) as usize;
            while matches!(self.run(), Some((_, _, Phase::Done(_)))) {
                assert!(left > 0, "the step did not move on");
                left -= 1;
                self.idle(1);
            }
        }
    }

    fn note_lines(&mut self) {
        let v = self.m().view();
        self.lines.extend(v.coach.map(|c| format!("coach  {c}")));
        self.lines.insert(format!("status {}", v.status));
    }

    /// The lines seen, one per line, next to the shots.
    pub fn write_lines(&self) {
        if let Some(d) = &self.shots {
            let text: Vec<&str> = self.lines.iter().map(String::as_str).collect();
            std::fs::write(d.join("lines.txt"), text.join("\n")).unwrap();
        }
    }

    /// As `step`, and the step was heard.
    pub fn step_heard(&mut self, does: impl FnOnce(&mut Learner)) {
        let mut heard = 0.0;
        self.step(|l| {
            does(l);
            l.wait(0.2);
            heard = l.heard;
        });
        assert!(heard > 0.01, "nothing was heard: {heard}");
    }

    /// A press the step did not ask for: the band says what it did and how to get back.
    pub fn wrong(&mut self, does: impl FnOnce(&mut Learner), says: &str) {
        let before = self.run().unwrap();
        does(self);
        self.idle(2);
        let band = self.band();
        assert!(
            band.note.starts_with("That was") && band.note.contains(says),
            "after a wrong press the band says {:?}",
            band.note
        );
        assert_eq!(
            self.run().unwrap().1,
            before.1,
            "a wrong press did not skip the step"
        );
        self.shot("wrong");
        self.wrong_notes.push(band.note);
    }

    /// The lesson's end card: then DONE, back to the user's project.
    pub fn finish(&mut self, lesson: usize) {
        let (l, _, phase) = self.run().expect("the lesson still shows");
        assert_eq!((l, phase), (lesson, Phase::Finished));
        let band = self.band();
        assert_eq!(band.text, LESSONS[lesson].end);
        self.shot("end");
        self.tap("learn3");
        assert!(self.run().is_none());
        assert!(!learn::active(self.m()));
        assert!(self.m().ui.learn.done.contains(LESSONS[lesson].id));
    }

    /// Opens LEARN from MENU and starts lesson `i` by tapping its row.
    pub fn open(&mut self, i: usize) {
        self.tap("help");
        assert_eq!(
            self.m().screen,
            crate::panel::engine::screen::ScreenId::Menu
        );
        self.row(0);
        assert_eq!(
            self.m().screen,
            crate::panel::engine::screen::ScreenId::Lessons
        );
        self.shot("lessons");
        self.row(i);
        assert_eq!(self.run().map(|r| r.0), Some(i));
        assert!(learn::active(self.m()));
    }
}

fn touch(phase: TouchPhase, pos: Pos2) -> Event {
    Event::Touch {
        device_id: TouchDeviceId(1),
        id: TouchId(1),
        phase,
        pos,
        force: None,
    }
}
