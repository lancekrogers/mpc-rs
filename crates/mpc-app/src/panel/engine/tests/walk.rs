//! First-time workflows walked through the model step by step. Each step counts the presses
//! it took and must leave a named screen with a coach line. With `MPC_WORKFLOW_PNG_DIR=<dir>`
//! every step is also drawn on the real panel to `<dir>/<flow>/NN-<step>.png`, with a
//! `steps.tsv` of presses, screen, coach line and status.

use std::fmt::Write as _;
use std::path::PathBuf;

use super::record_ui::{fake, feed, wait};
use super::{Rig, scratch};
use crate::panel::engine::screen::{self, ScreenId};
use crate::panel::model::{PanelAction, PanelModel, PanelView, RowAction};

struct Frozen(PanelView);

impl PanelModel for Frozen {
    fn view(&self) -> PanelView {
        self.0.clone()
    }

    fn act(&mut self, _action: PanelAction) {}
}

pub struct Walk {
    pub r: Rig,
    flow: &'static str,
    dir: Option<PathBuf>,
    n: usize,
    presses: usize,
    pub total: usize,
    log: String,
}

impl Walk {
    pub fn new(flow: &'static str, r: Rig) -> Walk {
        let dir = std::env::var("MPC_WORKFLOW_PNG_DIR")
            .ok()
            .map(|d| PathBuf::from(d).join(flow));
        if let Some(d) = &dir {
            std::fs::create_dir_all(d).unwrap();
        }
        Walk {
            r,
            flow,
            dir,
            n: 0,
            presses: 0,
            total: 0,
            log: "step\tpresses\tscreen\tcoach\tstatus\n".into(),
        }
    }

    pub fn tap(&mut self, id: &'static str) -> &mut Self {
        self.presses += 1;
        self.r.tap(id);
        self
    }

    pub fn shift_tap(&mut self, id: &'static str) -> &mut Self {
        self.presses += 2;
        self.r.shift_tap(id);
        self
    }

    pub fn shift_pad(&mut self, pad: usize) -> &mut Self {
        self.presses += 2;
        self.r.shift_pad(pad);
        self
    }

    pub fn hit(&mut self, pad: usize) -> &mut Self {
        self.presses += 1;
        self.r.hit(pad, 110);
        self
    }

    pub fn presses_add(&mut self, n: usize) {
        self.presses += n;
    }

    pub fn hold(&mut self, id: &'static str, pads: &[usize]) -> &mut Self {
        self.presses += 1 + pads.len();
        self.r.press(id);
        for &p in pads {
            self.r.hit(p, 110);
        }
        self.r.release(id);
        self
    }

    pub fn turn(&mut self, id: &'static str, steps: i32) -> &mut Self {
        self.presses += 1;
        self.r.turn(id, steps);
        self
    }

    pub fn row(&mut self, i: usize) -> &mut Self {
        self.presses += 2;
        self.r.act(PanelAction::Row(RowAction::Tap(i)));
        self.r.act(PanelAction::Row(RowAction::Tap(i)));
        self
    }

    /// Opens MENU and goes to the entry whose name contains `name`.
    pub fn menu(&mut self, name: &str) -> &mut Self {
        let i = crate::panel::engine::menu::ENTRIES
            .iter()
            .position(|e| e.name.contains(name))
            .unwrap_or_else(|| panic!("no menu entry {name}"));
        self.tap("help");
        self.presses += 1;
        self.r.act(PanelAction::Row(RowAction::Go(i)));
        self
    }

    pub fn run(&mut self, seconds: f64) -> &mut Self {
        self.r.run(seconds);
        self
    }

    /// One step done: checked, logged and drawn.
    pub fn step(&mut self, slug: &str) -> &mut Self {
        self.n += 1;
        let m = &self.r.m;
        let title = screen::get(m.screen).title(m);
        let coach = super::super::coach::line(m).unwrap_or_default();
        assert!(!title.is_empty(), "{}/{slug}: unnamed screen", self.flow);
        assert!(!coach.is_empty(), "{}/{slug}: no coach line", self.flow);
        let _ = writeln!(
            self.log,
            "{:02}-{slug}\t{}\t{title}\t{coach}\t{}",
            self.n,
            self.presses,
            self.r.status()
        );
        self.total += self.presses;
        self.presses = 0;
        if let Some(d) = &self.dir {
            let mut v = self.r.view();
            v.blink = true;
            let sizes: &[([f32; 2], &str)] = if self.flow == "first-time" {
                &[([1280.0, 800.0], ""), ([480.0, 1000.0], "-portrait")]
            } else {
                &[([1280.0, 800.0], "")]
            };
            for (size, tag) in sizes {
                let mut panel = crate::panel::Panel::new(Frozen(v.clone()));
                let (canvas, _) = crate::panel::render::render(&mut panel, *size, 1.0, &[]);
                canvas.write_png(&d.join(format!("{:02}-{slug}{tag}.png", self.n)));
            }
        }
        self
    }

    pub fn at(&mut self, s: ScreenId) -> &mut Self {
        assert_eq!(self.r.m.screen, s, "{}: {}", self.flow, self.r.status());
        self
    }

    pub fn finish(&mut self) -> usize {
        let _ = writeln!(self.log, "total\t{}", self.total);
        if let Some(d) = &self.dir {
            std::fs::write(d.join("steps.tsv"), &self.log).unwrap();
        }
        self.total
    }
}

/// A rig on a scratch project folder with a fake input that has a sound waiting.
pub fn studio(name: &str) -> (Rig, mpc_audio::fake::FakeControl) {
    let (sampling, ctl) = fake(48_000, 1);
    let mut r = Rig::project(&scratch(name), true);
    r.m = r.m.with_sampling(sampling);
    (r, ctl)
}

/// Taps `pad` in Sample Record and feeds half a second of sound; returns what the pad held.
pub fn record_take(w: &mut Walk, ctl: &mpc_audio::fake::FakeControl, pad: usize) -> Option<usize> {
    let before = w.r.m.kit.pads[pad].sample;
    w.hit(pad).run(0.05);
    feed(ctl, 24_000, 0.5);
    wait(&mut w.r, |r| {
        r.m.sampling.as_ref().unwrap().status().recorded_frames >= 24_000
    });
    before
}

/// Waits until the take replaces `before` on `pad`.
pub fn wait_for_take(w: &mut Walk, pad: usize, before: Option<usize>) {
    wait(&mut w.r, |r| {
        r.m.kit.pads[pad].sample.is_some() && r.m.kit.pads[pad].sample != before
    });
    let now = w.r.m.kit.pads[pad].sample;
    assert!(now.is_some() && now != before, "{}", w.r.status());
}
