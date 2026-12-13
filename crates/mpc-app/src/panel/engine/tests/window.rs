//! The mouse through the same glue the window runs: `eframe::App::ui` on the panel app inside
//! `Context::run_ui`, a pointer event per frame as a window delivers them, judged by the
//! drawn pixels, the project and the audio.

use egui::{Event, Modifiers, PointerButton, Pos2, Rect, pos2, vec2};

use super::{Rig, peak};
use crate::panel::engine::EngineModel;
use crate::panel::layout::Layout;
use crate::panel::model::PanelModel;
use crate::panel::render::{Canvas, Stage};
use crate::panel::{Panel, PanelApp};
use crate::session::Session;

const SIZE: [f32; 2] = [1280.0, 800.0];
const FRAME: f64 = 0.02;

struct Window {
    app: PanelApp<EngineModel>,
    frame: eframe::Frame,
    stage: Stage,
    layout: Layout,
}

impl Window {
    fn new(r: Rig, ppp: f32) -> Window {
        let touch = crate::touch::Options {
            mode: crate::touch::Mode::Window,
            ..Default::default()
        };
        let mut w = Window {
            app: PanelApp {
                panel: Panel::new(r.m).with_touch(touch),
                on_quit: |_| {},
            },
            frame: eframe::Frame::_new_kittest(),
            stage: Stage::new(SIZE, ppp, 1.0),
            layout: Layout::new(Rect::from_min_size(Pos2::ZERO, vec2(SIZE[0], SIZE[1]))),
        };
        w.idle(2);
        w
    }

    fn m(&mut self) -> &mut EngineModel {
        &mut self.app.panel.model
    }

    fn send(&mut self, events: Vec<Event>) {
        let (app, frame) = (&mut self.app, &mut self.frame);
        self.stage
            .frame(events, FRAME, |ui| eframe::App::ui(app, ui, frame));
    }

    fn idle(&mut self, frames: usize) {
        for _ in 0..frames {
            self.send(Vec::new());
        }
    }

    fn rect(&self, id: &str) -> Rect {
        self.layout.get(id).unwrap().rect
    }

    fn button(pos: Pos2, pressed: bool) -> Event {
        Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        }
    }

    /// Moves there, presses, drags by `by` in four moves, lets go.
    fn drag(&mut self, from: Pos2, by: egui::Vec2) {
        self.send(vec![Event::PointerMoved(from)]);
        self.send(vec![Self::button(from, true)]);
        for i in 1..=4 {
            self.send(vec![Event::PointerMoved(from + by * (i as f32 / 4.0))]);
        }
        self.send(vec![Self::button(from + by, false)]);
        self.idle(1);
    }

    fn click(&mut self, id: &str) {
        let at = self.rect(id).center();
        self.drag(at, vec2(0.0, 0.0));
    }

    /// The control's pixels as drawn.
    fn shot(&self, id: &str) -> Vec<[u8; 3]> {
        let c: Canvas = self.stage.canvas();
        let ppp = c.width as f32 / SIZE[0];
        let r = self.rect(id);
        let (x0, y0) = ((r.left() * ppp) as usize, (r.top() * ppp) as usize);
        let (x1, y1) = ((r.right() * ppp) as usize, (r.bottom() * ppp) as usize);
        (y0..y1.min(c.height))
            .flat_map(|y| (x0..x1.min(c.width)).map(move |x| (x, y)))
            .map(|(x, y)| c.rgb(x, y))
            .collect()
    }

    fn pad_shot(&self, pad: usize) -> Vec<[u8; 3]> {
        self.shot(&format!("pad{}", pad + 1))
    }

    /// Audio as the device would have pulled it meanwhile.
    fn pull(&mut self, frames: usize) -> Vec<f32> {
        self.m().backend().unwrap().pull(frames)
    }

    /// A pad hit, after the output caught up with what came before, and what it sounded like.
    fn hit_peak(&mut self) -> f32 {
        self.pull(8192);
        let at = self.rect("pad1").center();
        self.send(vec![Event::PointerMoved(at)]);
        self.send(vec![Self::button(at, true)]);
        self.send(vec![Self::button(at, false)]);
        let out = self.pull(8192);
        self.idle(1);
        peak(&out)
    }
}

fn changed(a: &[[u8; 3]], b: &[[u8; 3]]) -> usize {
    a.iter().zip(b).filter(|(x, y)| x != y).count()
}

#[test]
fn the_mouse_on_main_volume_turns_the_output_down_and_redraws_the_knob() {
    for ppp in [1.0, 2.0] {
        let mut w = Window::new(Rig::bundled(), ppp);
        let loud = w.hit_peak();
        assert!(loud > 0.01, "{loud}");
        let before = w.shot("mainvolume");
        let was = w.m().session.project.main_volume;
        let at = w.rect("mainvolume").center();
        w.drag(at, vec2(0.0, 120.0));
        let now = w.m().session.project.main_volume;
        assert!(now < was - 0.3, "MAIN VOLUME {was} -> {now} at ppp {ppp}");
        assert!(
            changed(&before, &w.shot("mainvolume")) > 20,
            "the knob redraws"
        );
        let quiet = w.hit_peak();
        assert!(quiet < loud * 0.8, "{loud} -> {quiet}");
        let at = w.rect("mainvolume").center();
        w.drag(at, vec2(0.0, -40.0));
        let up = w.m().session.project.main_volume;
        assert!(
            up > now,
            "a drag up turns it back up from where it is: {now} -> {up}"
        );
    }
}

#[test]
fn shift_then_k2_on_mix_sets_kit_volume_by_mouse_and_the_shift_is_spent() {
    for ppp in [1.0, 2.0] {
        let mut w = Window::new(Rig::bundled(), ppp);
        w.click("pad1");
        w.click("b1");
        let loud = w.hit_peak();
        w.click("shift");
        assert_eq!(w.m().view().dials["k2"].label, "KIT VOL");
        let before = w.shot("k2");
        let at = w.rect("k2").center();
        w.send(vec![Event::PointerMoved(at)]);
        w.send(vec![Window::button(at, true)]);
        w.send(vec![Event::PointerMoved(at + vec2(0.0, 40.0))]);
        assert_eq!(w.m().view().dials["k2"].label, "KIT VOL", "while dragged");
        w.send(vec![Event::PointerMoved(at + vec2(0.0, 80.0))]);
        w.send(vec![Window::button(at + vec2(0.0, 80.0), false)]);
        w.idle(1);
        let db = w.m().session.project.kit_volume_db;
        assert!(db < -3.0, "KIT VOL {db} dB at ppp {ppp}");
        assert!(changed(&before, &w.shot("k2")) > 20, "K2 redraws");
        assert!(!w.m().holds.shift(), "the drag spent the latched SHIFT");
        let quiet = w.hit_peak();
        assert!(
            quiet > 0.01 && quiet < loud * 0.8,
            "the next click plays the pad, quieter: {loud} -> {quiet}"
        );
    }
}

#[test]
fn a_click_on_the_fader_moves_its_target_and_its_drawn_cap() {
    for ppp in [1.0, 2.0] {
        let mut w = Window::new(Rig::bundled(), ppp);
        w.click("pad1");
        let vol = |w: &mut Window| w.m().pad(0).volume_db;
        let was = vol(&mut w);
        let before = w.shot("fader");
        let f = w.rect("fader");
        let top = pos2(f.center().x, f.top() + f.height() * 0.1);
        w.drag(top, vec2(0.0, 0.0));
        let low = pos2(f.center().x, f.top() + f.height() * 0.9);
        w.drag(low, vec2(0.0, 0.0));
        let now = vol(&mut w);
        assert!(
            (now - was).abs() > 0.1,
            "pad 1 volume {was} -> {now} at ppp {ppp}: {}",
            w.m().session.message
        );
        assert!(changed(&before, &w.shot("fader")) > 20, "the fader redraws");
    }
}

#[test]
fn one_click_far_from_the_fader_cap_moves_it_either_way() {
    for at in [0.1, 0.9, 0.5] {
        let mut w = Window::new(Rig::bundled(), 1.0);
        w.click("pad1");
        let was = w.m().pad(0).volume_db;
        let before = w.shot("fader");
        let f = w.rect("fader");
        w.drag(
            pos2(f.center().x, f.bottom() - f.height() * at),
            vec2(0.0, 0.0),
        );
        let now = w.m().pad(0).volume_db;
        assert!(
            (now - was).abs() > 0.1,
            "a click at {at}: {was} -> {now}: {}",
            w.m().session.message
        );
        assert!(changed(&before, &w.shot("fader")) > 20, "redrawn at {at}");
    }
}

#[test]
fn pad_fx_latch_by_mouse_turns_the_pad_green_and_keeps_the_effect() {
    let (mut s, kit) = Session::bundled().unwrap();
    s.project.bpm = 120.0;
    let mut w = Window::new(Rig::with(s, kit, true), 1.0);
    w.click("padfx");
    w.click("play");
    w.idle(5);
    let before = w.pad_shot(2);
    w.click("pad3");
    w.click("b1");
    let fx = w.m().ui.fx.latched.contains_key(&2);
    assert!(fx, "{}", w.m().session.message);
    w.pull(1024);
    let b = w.m().backend().unwrap();
    let state = b.engine().player().mixer().fx().unwrap().pad_fx().state();
    assert_eq!(state.latched, vec![2], "the engine keeps it on");
    w.idle(2);
    assert!(
        changed(&before, &w.pad_shot(2)) > 50,
        "the pad redraws latched"
    );
    w.click("b1");
    assert!(w.m().ui.fx.latched.is_empty(), "{}", w.m().session.message);
}
