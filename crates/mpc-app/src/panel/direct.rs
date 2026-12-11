//! The touchscreen read directly, feeding the panel: every control, not only the pads. Keeps
//! each good calibration in the app settings and starts from it in the same geometry.

use std::time::Instant;

use egui::Event;

use super::input::PanelInput;
use super::layout::Layout;
use super::model::{PanelModel, PanelView};
use crate::touch::saved::{self, Geometry};
use crate::touch::{Options, Touch, View};

#[derive(Debug)]
pub struct DirectTouch {
    pub touch: Touch,
    /// The geometry a saved calibration was last looked up for.
    looked: Option<Geometry>,
    /// The geometry whose current fit is already in the settings.
    kept: Option<Geometry>,
}

impl DirectTouch {
    pub fn new(options: Options) -> Self {
        Self::with(Touch::new(options))
    }

    pub fn with(touch: Touch) -> Self {
        Self {
            touch,
            looked: None,
            kept: None,
        }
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
        let hands = self
            .touch
            .poll(ctx, view, now, events, input.window_touches());
        input.set_direct_owns(self.touch.owns());
        input.direct(&hands, layout, panel);
        self.keep(view, fullscreen, model);
    }

    fn keep<M: PanelModel>(&mut self, view: View, fullscreen: bool, model: &mut M) {
        let Some(info) = self.touch.device() else {
            return;
        };
        let g = Geometry::new(&info.name, view.size, view.ppp, fullscreen);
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
