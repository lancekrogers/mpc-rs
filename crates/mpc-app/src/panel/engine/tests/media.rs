//! Scripted sessions filmed off screen for the README. With `MPC_MEDIA_DIR=<dir>` each clip
//! writes `<dir>/<clip>/NNNN.png` and `<dir>/<clip>/audio.wav`: the mouse goes through the
//! panel as the window feeds it, and the sound is the engine's own output, pulled frame by
//! frame so picture and sound line up. Stills go to `<dir>/stills/`. Nothing opens a window
//! or an audio device.

use std::path::PathBuf;

use egui::{Event, Modifiers, PointerButton, Pos2, Rect, TouchDeviceId, TouchId, TouchPhase, vec2};

use super::{RATE, Rig};
use crate::panel::Panel;
use crate::panel::engine::EngineModel;
use crate::panel::layout::Layout;
use crate::panel::model::{PanelAction, PanelModel};
use crate::panel::render::Stage;

pub const FPS: f64 = 15.0;
const SIZE: [f32; 2] = [1280.0, 800.0];

pub fn root() -> Option<PathBuf> {
    std::env::var("MPC_MEDIA_DIR").ok().map(PathBuf::from)
}

pub struct Film {
    pub panel: Panel<EngineModel>,
    stage: Stage,
    fps: f64,
    /// Every touch, for an animator: `[t, finger, control, x, y, what]` as JSON rows.
    touches: Vec<String>,
    held: [Option<Pos2>; 2],
    layout: Layout,
    dir: PathBuf,
    stills: PathBuf,
    rolling: bool,
    n: usize,
    /// Seconds filmed since the clip began rolling.
    pub t: f64,
    audio: Vec<f32>,
    carry: f64,
    pointer: Option<Pos2>,
    pressed: bool,
    events: Vec<Event>,
    /// A sound at the fake input, fed a frame's worth at a time: (input, sound, fed so far).
    input: Option<(mpc_audio::fake::FakeControl, Vec<f32>, usize)>,
    /// How many channels that sound has.
    channels: usize,
}

/// A folder under the system's temp dir whose last part is a plain project name.
pub fn folder(clip: &str, name: &str) -> PathBuf {
    super::scratch(&format!("media-{clip}")).join(name)
}

impl Film {
    pub fn new(root: &std::path::Path, clip: &str, r: Rig) -> Film {
        Film::sized(root, clip, r, FPS, 1.0)
    }

    /// A film at `fps` frames a second, drawn at `ppp` pixels a point.
    pub fn sized(root: &std::path::Path, clip: &str, r: Rig, fps: f64, ppp: f32) -> Film {
        let dir = root.join(clip);
        let stills = root.join("stills");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::create_dir_all(&stills).unwrap();
        for e in std::fs::read_dir(&dir).unwrap().flatten() {
            if e.path().extension().is_some_and(|x| x == "png") {
                std::fs::remove_file(e.path()).unwrap();
            }
        }
        let mut m = r.m;
        m.act(PanelAction::Set {
            control: "mainvolume",
            value: 0.7,
        });
        Film {
            panel: Panel::new(m),
            stage: Stage::new(SIZE, ppp, r.now),
            fps,
            touches: Vec::new(),
            held: [None; 2],
            layout: Layout::new(Rect::from_min_size(Pos2::ZERO, vec2(SIZE[0], SIZE[1]))),
            dir,
            stills,
            rolling: false,
            n: 0,
            t: 0.0,
            audio: Vec::new(),
            carry: 0.0,
            pointer: None,
            pressed: false,
            events: Vec::new(),
            input: None,
            channels: 1,
        }
    }

    /// Plays `sound` (mono, 48 kHz) into the fake input in step with the frames.
    pub fn sing(&mut self, ctl: mpc_audio::fake::FakeControl, sound: Vec<f32>) -> &mut Self {
        self.input = Some((ctl, sound, 0));
        self
    }

    /// [`Film::sing`] with left and right by turns.
    pub fn sing_stereo(&mut self, ctl: mpc_audio::fake::FakeControl, sound: Vec<f32>) -> &mut Self {
        self.channels = 2;
        self.sing(ctl, sound)
    }

    pub fn m(&mut self) -> &mut EngineModel {
        &mut self.panel.model
    }

    /// From here on frames and sound are kept.
    pub fn roll(&mut self) {
        self.rolling = true;
        self.panel.model.session.message.clear();
    }

    fn frame(&mut self) {
        let want = RATE as f64 / self.fps + self.carry;
        let frames = want.floor();
        self.carry = want - frames;
        if let Some((ctl, sound, at)) = self.input.as_mut() {
            let end = (*at + (48_000.0 / self.fps) as usize * self.channels).min(sound.len());
            for chunk in sound[*at..end].chunks(480 * self.channels) {
                ctl.feed(chunk);
            }
            *at = end;
        }
        let block = self.m().backend().unwrap().pull(frames as usize);
        let events = std::mem::take(&mut self.events);
        let panel = &mut self.panel;
        self.stage.frame(events, 1.0 / self.fps, |ui| {
            panel.show(ui);
        });
        if !self.rolling {
            return;
        }
        let tmp = std::env::temp_dir();
        let msg = &self.panel.model.session.message;
        assert!(
            !msg.contains(tmp.to_string_lossy().trim_end_matches('/')),
            "a temp path on screen: {msg}"
        );
        self.audio.extend(block);
        self.t += 1.0 / self.fps;
        let png = self.dir.join(format!("{:04}.png", self.n));
        self.shot().write_png(&png);
        self.n += 1;
    }

    fn shot(&self) -> crate::panel::render::Canvas {
        let mut c = self.stage.canvas();
        if let Some(p) = self.pointer {
            let (r, a) = if self.pressed {
                (15.0, 0.55)
            } else {
                (19.0, 0.35)
            };
            c.ring(p, 0.0, r + 3.0, [0.0, 0.0, 0.0, 0.35]);
            c.ring(p, 0.0, r, [1.0, 1.0, 1.0, a]);
            c.ring(p, r - 2.5, r, [1.0, 1.0, 1.0, 0.95]);
        }
        c
    }

    /// Runs `seconds` of frames.
    pub fn run(&mut self, seconds: f64) -> &mut Self {
        let n = (seconds * self.fps).round().max(1.0) as usize;
        for _ in 0..n {
            self.frame();
        }
        self
    }

    /// Runs frames until `t` seconds into the clip.
    pub fn until(&mut self, t: f64) -> &mut Self {
        while self.t + 1e-9 < t {
            self.frame();
        }
        self
    }

    /// Runs frames until `done`, for at most `seconds`.
    pub fn wait(&mut self, seconds: f64, done: impl Fn(&EngineModel) -> bool) -> &mut Self {
        let mut left = (seconds * self.fps) as usize;
        while !done(&self.panel.model) && left > 0 {
            std::thread::sleep(std::time::Duration::from_millis(5));
            self.frame();
            left -= 1;
        }
        self
    }

    fn at(&self, id: &str) -> Pos2 {
        let l = self.panel.drawn_layout().unwrap_or(&self.layout);
        l.get(id).unwrap().rect.center()
    }

    fn button(&mut self, pressed: bool) {
        let pos = self.pointer.unwrap();
        self.pressed = pressed;
        self.events.push(Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        });
    }

    fn log(&mut self, finger: usize, id: &str, p: Pos2, what: &str) {
        let t = self.t;
        let (x, y) = (p.x / SIZE[0], p.y / SIZE[1]);
        self.touches.push(format!(
            "[{t:.4},{finger},\"{id}\",{x:.5},{y:.5},\"{what}\"]"
        ));
    }

    fn touch(&mut self, finger: usize, phase: TouchPhase, pos: Pos2) {
        self.events.push(Event::Touch {
            device_id: TouchDeviceId(1),
            id: TouchId(finger as u64),
            phase,
            pos,
            force: None,
        });
    }

    /// Finger 0 or 1 goes down on `id`; the frame is not run, so two can land together.
    pub fn press(&mut self, finger: usize, id: &str) -> &mut Self {
        let p = self.at(id);
        self.held[finger] = Some(p);
        self.touch(finger, TouchPhase::Start, p);
        self.log(finger, id, p, "down");
        self
    }

    pub fn lift(&mut self, finger: usize) -> &mut Self {
        if let Some(p) = self.held[finger].take() {
            self.touch(finger, TouchPhase::End, p);
            self.log(finger, "", p, "up");
        }
        self
    }

    /// Finger `finger` taps `id` for three frames.
    pub fn tap(&mut self, finger: usize, id: &str) -> &mut Self {
        self.press(finger, id).frames(3).lift(finger).frames(1)
    }

    pub fn frames(&mut self, n: usize) -> &mut Self {
        for _ in 0..n {
            self.frame();
        }
        self
    }

    /// Plays `hits` from `start`: (frame, finger, control), each held for `hold` frames.
    pub fn play(&mut self, start: usize, hold: usize, hits: &[(usize, usize, &str)]) -> &mut Self {
        let end = hits.iter().map(|h| h.0 + hold).max().unwrap_or(0);
        while self.n <= start + end {
            let now = self.n - start;
            for f in 0..2 {
                if hits.iter().any(|h| h.1 == f && h.0 + hold == now) {
                    self.lift(f);
                }
            }
            for h in hits.iter().filter(|h| h.0 == now) {
                self.press(h.1, h.2);
            }
            self.frame();
        }
        self
    }

    /// Plays `notes` from frame `start`: (frame, finger, control, frames held).
    pub fn score(&mut self, start: usize, notes: &[(usize, usize, &str, usize)]) -> &mut Self {
        let end = notes.iter().map(|n| n.0 + n.3).max().unwrap_or(0);
        for a in notes {
            let clash = notes
                .iter()
                .find(|b| b.1 == a.1 && b.0 > a.0 && b.0 < a.0 + a.3);
            assert!(clash.is_none(), "finger {} is busy: {a:?} {clash:?}", a.1);
        }
        let first = start + notes.iter().map(|n| n.0).min().unwrap_or(0);
        assert!(self.n <= first, "late: frame {} of {first}", self.n);
        while self.n < first {
            self.frame();
        }
        while self.n <= start + end {
            let now = self.n - start;
            for n in notes.iter().filter(|n| n.0 + n.3 == now) {
                self.lift(n.1);
            }
            for n in notes.iter().filter(|n| n.0 == now) {
                self.press(n.1, n.2);
            }
            self.frame();
        }
        self
    }

    /// Frames kept so far.
    pub fn count(&self) -> usize {
        self.n
    }

    /// Notes a moment for the animator.
    pub fn mark(&mut self, name: &str) -> &mut Self {
        self.log(9, name, Pos2::ZERO, "mark");
        self
    }

    /// Finger `finger` holds Pad FX pad `pad` (0-based) for `frames`, pressing by `by(0..1)`.
    pub fn squeeze(
        &mut self,
        finger: usize,
        pad: usize,
        frames: usize,
        by: impl Fn(f32) -> f32,
    ) -> &mut Self {
        for i in 0..frames {
            let pressure = by(i as f32 / frames as f32);
            self.panel
                .model
                .act(PanelAction::Pressure { pad, pressure });
            if i == 0 {
                self.press(finger, &format!("pad{}", pad + 1));
            }
            self.frame();
        }
        self.lift(finger).frames(1)
    }

    /// Notes a moment at frame `n`, for the animator.
    pub fn log_at(&mut self, name: &str, n: usize) -> &mut Self {
        let t = n as f64 / self.fps;
        self.touches
            .push(format!("[{t:.4},9,\"{name}\",0,0,\"mark\"]"));
        self
    }

    /// Finger `finger` on the knob `id` while it turns a step every `every` frames.
    pub fn twist(
        &mut self,
        finger: usize,
        id: &'static str,
        steps: i32,
        every: usize,
    ) -> &mut Self {
        self.twist_with(finger, id, steps, every, false)
    }

    /// [`Film::twist`] with SHIFT held or not.
    pub fn twist_with(
        &mut self,
        finger: usize,
        id: &'static str,
        steps: i32,
        every: usize,
        shift: bool,
    ) -> &mut Self {
        let p = self.at(id);
        self.log(finger, id, p, "down");
        for _ in 0..steps.abs() {
            self.panel.model.act(PanelAction::Turn {
                control: id,
                steps: steps.signum(),
                shift,
            });
            self.frames(every);
        }
        self.log(finger, id, p, "up");
        self
    }

    pub fn hover(&mut self, id: &str) -> &mut Self {
        let p = self.at(id);
        self.pointer = Some(p);
        self.events.push(Event::PointerMoved(p));
        self
    }

    /// The mouse goes down on `id` and stays down.
    pub fn down(&mut self, id: &str) -> &mut Self {
        self.hover(id);
        self.button(true);
        self.frame();
        self
    }

    /// The mouse moves by `by` points while held, over `frames` frames.
    pub fn drag(&mut self, by: egui::Vec2, frames: usize) -> &mut Self {
        let from = self.pointer.unwrap();
        for i in 1..=frames {
            let p = from + by * (i as f32 / frames as f32);
            self.pointer = Some(p);
            self.events.push(Event::PointerMoved(p));
            self.frame();
        }
        self
    }

    pub fn up(&mut self) -> &mut Self {
        self.button(false);
        self.frame();
        self
    }

    pub fn click(&mut self, id: &str) -> &mut Self {
        self.down(id).up()
    }

    /// Pad `i` (0-based) clicked.
    pub fn pad(&mut self, i: usize) -> &mut Self {
        self.click(&format!("pad{}", i + 1))
    }

    /// SHIFT clicked (it latches), then `id`.
    pub fn shift_click(&mut self, id: &str) -> &mut Self {
        self.click("shift").click(id)
    }

    /// `id` turned a step at a time, one per frame, the pointer over it.
    pub fn turn(&mut self, id: &'static str, steps: i32) -> &mut Self {
        self.hover(id);
        for _ in 0..steps.abs() {
            self.panel.model.act(PanelAction::Turn {
                control: id,
                steps: steps.signum(),
                shift: false,
            });
            self.frame();
        }
        self
    }

    /// Pads clicked at their times (seconds from now): `(at, pad)`.
    pub fn beat(&mut self, hits: &[(f64, usize)]) -> &mut Self {
        let start = self.t;
        for &(at, pad) in hits {
            self.until(start + at);
            self.pad(pad);
        }
        self
    }

    pub fn still(&mut self, name: &str) -> &mut Self {
        self.shot()
            .write_png(&self.stills.join(format!("{name}.png")));
        self
    }

    /// Copies a file the session wrote next to the clip.
    pub fn keep(&self, path: &std::path::Path, name: &str) {
        std::fs::copy(path, self.dir.join(name)).unwrap();
    }

    /// Writes the sound; the frames are already on disk.
    pub fn finish(&mut self) {
        let (l, r): (Vec<f32>, Vec<f32>) = self.audio.chunks(2).map(|f| (f[0], f[1])).unzip();
        let wav = mpc_core::sample_file::encode_wav24(RATE, &l, &r);
        std::fs::write(self.dir.join("audio.wav"), wav).unwrap();
        if !self.touches.is_empty() {
            let rows = format!("[\n{}\n]\n", self.touches.join(",\n"));
            std::fs::write(self.dir.join("touches.json"), rows).unwrap();
        }
        assert!(self.n > 0, "no frames");
    }
}
