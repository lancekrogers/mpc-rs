//! The touchscreen read directly, feeding the panel: every control, not only the pads. Keeps
//! each good calibration in the app settings and starts from it in the same geometry, and
//! drops it when the device's touches keep missing every control while the window's own
//! touches land on pads.

use std::time::{Duration, Instant};

use egui::{Event, TouchPhase};

use super::input::PanelInput;
use super::layout::{Layout, Target};
use super::model::{PanelModel, PanelView};
use crate::touch::log::TouchLog;
use crate::touch::saved::{self, Geometry};
use crate::touch::{Options, Touch, View};

#[derive(Debug)]
pub struct DirectTouch {
    pub touch: Touch,
    /// The geometry a saved calibration was last looked up for.
    looked: Option<Geometry>,
    /// The geometry whose current fit is already in the settings.
    kept: Option<Geometry>,
    misses: Misses,
    log: Option<TouchLog>,
}

/// Consecutive device touches that landed on nothing while a window touch landed on a pad.
pub const MISSES: usize = 3;
/// How far apart a device miss and a window touch on a pad may be to be the same finger.
const TWIN: Duration = Duration::from_millis(500);

#[derive(Debug, Default)]
struct Misses {
    device: Vec<Instant>,
    window: Vec<Instant>,
    confirmed: usize,
}

impl Misses {
    fn hit(&mut self) {
        self.device.clear();
        self.confirmed = 0;
    }

    /// Pairs misses with window touches on pads; true when enough in a row say the fit is off.
    fn settle(&mut self, now: Instant) -> bool {
        let near = |a: Instant, b: Instant| a.max(b) - a.min(b) <= TWIN;
        let mut i = 0;
        while i < self.device.len() {
            let d = self.device[i];
            if let Some(w) = self.window.iter().position(|&w| near(w, d)) {
                self.window.remove(w);
                self.device.remove(i);
                self.confirmed += 1;
            } else {
                i += 1;
            }
        }
        self.device.retain(|&d| now.duration_since(d) <= TWIN);
        self.window.retain(|&w| now.duration_since(w) <= TWIN);
        self.confirmed >= MISSES
    }
}

impl DirectTouch {
    pub fn new(options: Options) -> Self {
        let log = options.log.clone();
        let direct = Self::with(Touch::new(options));
        match log {
            Some(path) => direct.logging(&path),
            None => direct,
        }
    }

    pub fn with(touch: Touch) -> Self {
        Self {
            touch,
            looked: None,
            kept: None,
            misses: Misses::default(),
            log: None,
        }
    }

    pub fn logging(mut self, path: &std::path::Path) -> Self {
        self.log = Some(TouchLog::open(path));
        self
    }

    /// Once a frame, before `PanelInput::handle` with the same events.
    #[allow(clippy::too_many_arguments)]
    pub fn frame<M: PanelModel>(
        &mut self,
        ctx: &egui::Context,
        (view, fullscreen): (View, bool),
        now: Instant,
        events: &[Event],
        input: &mut PanelInput,
        layout: &Layout,
        panel: &PanelView,
        model: &mut M,
    ) {
        let outside = self.touch.outside_ignored;
        let hands = self
            .touch
            .poll(ctx, view, now, events, input.window_touches());
        input.set_direct_owns(self.touch.owns());
        input.direct(&hands, layout, panel);
        self.guard(now, outside, events, input, layout);
        self.write_log(now, input);
        self.keep(view, fullscreen, model);
    }

    fn write_log(&mut self, now: Instant, input: &PanelInput) {
        let Some(log) = self.log.as_mut() else {
            return;
        };
        let t = log.seconds(now);
        for s in &self.touch.seen {
            let landed = input
                .direct_downs
                .iter()
                .find(|(id, _)| *id == s.id)
                .map(|(_, l)| l);
            log.write(&crate::touch::log::line(t, s, landed));
        }
    }

    fn guard(
        &mut self,
        now: Instant,
        outside: u64,
        events: &[Event],
        input: &PanelInput,
        layout: &Layout,
    ) {
        if !self.touch.owns() || self.touch.calib.fitted().is_none() {
            self.misses = Misses::default();
            return;
        }
        let m = &mut self.misses;
        for _ in outside..self.touch.outside_ignored {
            m.device.push(now);
        }
        for (_, landed) in &input.direct_downs {
            if !landed.hit.is_empty() {
                m.hit();
            } else {
                m.device.push(now);
            }
        }
        for e in events {
            if let Event::Touch {
                phase: TouchPhase::Start,
                pos,
                ..
            } = e
                && matches!(layout.target(*pos), Some((Target::Pad(_), _)))
            {
                m.window.push(now);
            }
        }
        if m.settle(now) {
            self.misses = Misses::default();
            self.touch.calib.drop_fit("touches missed the pads");
        }
    }

    fn keep<M: PanelModel>(&mut self, view: View, fullscreen: bool, model: &mut M) {
        let Some(info) = self.touch.device() else {
            return;
        };
        let g = Geometry::new(&info.name, view.size, view.ppp, fullscreen).at(view.origin);
        let calib = &mut self.touch.calib;
        if self.looked.as_ref() != Some(&g) {
            self.looked = Some(g.clone());
            self.kept = None;
            calib.rejected = false;
            if calib.fitted().is_none()
                && let Some((map, rms)) = saved::find(model.setting(saved::KEY).as_ref(), &g)
            {
                calib.restore(map, rms);
            }
            return;
        }
        if std::mem::take(&mut calib.rejected) {
            let left = saved::forget(model.setting(saved::KEY), &g);
            if left.is_some() {
                model.set_setting(saved::KEY, left);
            }
        }
        match calib.fitted() {
            None => self.kept = None,
            Some(f) if !calib.restored() && self.kept.as_ref() != Some(&g) => {
                let value = saved::put(model.setting(saved::KEY), &g, &f.map, f.rms);
                model.set_setting(saved::KEY, Some(value));
                self.kept = Some(g);
            }
            Some(_) => {}
        }
    }

    pub fn badge(&self) -> Option<String> {
        self.touch.badge()
    }
}
