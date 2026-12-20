//! The full hardware-style panel: display, pads, buttons, knobs, encoder, fader and meters.
//! It talks to the engine only through [`PanelModel`]: [`EngineModel`] plays the real engine,
//! `--panel-demo` shows a demo model.

mod controls;
mod demo;
mod direct;
mod display;
mod draw;
mod engine;
pub mod gfx;
mod input;
mod keys;
mod layout;
mod learn_draw;
pub mod model;
mod palette;
mod sheet;
mod strip;
pub mod table;

#[cfg(test)]
mod direct_tests;
#[cfg(test)]
mod input_tests;
#[cfg(test)]
pub(crate) mod render;

use std::process::ExitCode;

use egui::{Ui, ViewportCommand};

pub use demo::DemoModel;
pub use direct::DirectTouch;
pub use engine::EngineModel;
pub use engine::learn::practice::FOLDER as PRACTICE_FOLDER;
pub use input::PanelInput;
pub use layout::Layout;
pub use model::{PanelAction, PanelModel};

/// The panel over any model.
pub struct Panel<M: PanelModel> {
    pub model: M,
    pub input: PanelInput,
    layout: Option<Layout>,
    /// The touchscreen read directly; None reads touches from the window only.
    pub direct: Option<DirectTouch>,
    list_top: gfx::ListTop,
}

impl<M: PanelModel> Panel<M> {
    pub fn new(model: M) -> Self {
        Self {
            model,
            input: PanelInput::default(),
            layout: None,
            direct: None,
            list_top: gfx::ListTop::default(),
        }
    }

    pub fn with_touch(mut self, options: crate::touch::Options) -> Self {
        self.direct = Some(DirectTouch::new(options));
        self
    }

    /// The arrangement last drawn.
    #[cfg(test)]
    pub fn drawn_layout(&self) -> Option<&Layout> {
        self.layout.as_ref()
    }

    /// The view input is read against: the model's, its list as last drawn.
    fn input_view(&self) -> model::PanelView {
        let mut v = self.model.view();
        if let Some(s) = v.gfx.as_mut() {
            self.list_top.apply(s);
        }
        v
    }

    /// The view's list moved only as far as keeps the highlight shown.
    fn keep_list(&mut self, layout: &Layout, ppp: f32, v: &mut model::PanelView) {
        if let Some(s) = v.gfx.as_mut() {
            self.list_top.keep(layout.display, layout.unit, ppp, s);
        }
    }

    #[cfg(test)]
    fn drawn_view(&mut self, layout: &Layout, ppp: f32) -> model::PanelView {
        let mut v = self.model.view();
        self.keep_list(layout, ppp, &mut v);
        v
    }

    /// Reads this frame's input, passes the actions on, and paints. Returns the actions.
    pub fn show(&mut self, ui: &mut Ui) -> Vec<PanelAction> {
        let screen = ui.ctx().content_rect();
        let whole = ui.ctx().viewport_rect();
        if whole != screen {
            ui.painter().rect_filled(whole, 0.0, palette::BACKGROUND);
        }
        let (events, now) = ui.input(|i| (i.events.clone(), i.time));
        self.model.begin(now);
        let before = self.input_view();
        let band = before.learn.band.is_some();
        let layout = match self.layout.take() {
            Some(l) if l.screen == screen && l.band.is_some() == band => l,
            _ if band => Layout::with_band(screen),
            _ => Layout::new(screen),
        };
        let ppp = ui.ctx().pixels_per_point();
        self.input.set_ppp(ppp);
        self.input.tick(now);
        self.input.expr.set_touch(self.model.touch_velocity());
        if let Some(direct) = self.direct.as_mut() {
            let geometry = ui.input(|i| {
                (
                    crate::touch::View::read(i),
                    i.viewport().fullscreen.unwrap_or(false),
                )
            });
            direct.frame(
                ui.ctx(),
                geometry,
                std::time::Instant::now(),
                &events,
                &mut self.input,
                &layout,
                &before,
                &mut self.model,
            );
        }
        let touched = self
            .direct
            .as_ref()
            .is_some_and(|d| d.touch.device().is_some())
            || events
                .iter()
                .any(|e| matches!(e, egui::Event::Touch { .. }));
        if touched {
            self.model.touch_seen();
        }
        let actions = self.input.handle(&events, &layout, &before);
        for a in &actions {
            self.model.act(a.clone());
        }
        self.model.touch_fell_back(self.input.expr.fell_back());
        let busy = self.model.tick(now);
        let mut view = self.model.view();
        let layout = match view.learn.band.is_some() {
            b if b == band => layout,
            true => Layout::with_band(screen),
            false => Layout::new(screen),
        };
        self.keep_list(&layout, ppp, &mut view);
        self.input.follow_sheet(&layout, &view);
        if let Some(badge) = self.direct.as_ref().and_then(DirectTouch::badge) {
            view.badges.push(badge);
        }
        draw::draw(ui.painter(), &layout, &view, &self.input);
        self.layout = Some(layout);
        let wait = if busy { 16 } else { 250 };
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(wait));
        actions
    }
}

pub(crate) struct PanelApp<M: PanelModel> {
    panel: Panel<M>,
    on_quit: fn(&mut M),
}

impl<M: PanelModel> PanelApp<M> {
    pub(crate) fn new(panel: Panel<M>, on_quit: fn(&mut M)) -> Self {
        PanelApp { panel, on_quit }
    }

    pub(crate) fn model(&self) -> &M {
        &self.panel.model
    }

    pub(crate) fn model_mut(&mut self) -> &mut M {
        &mut self.panel.model
    }

    /// Lets go of everything held, as when the window loses the focus, without waiting for
    /// another frame.
    pub(crate) fn let_go(&mut self) -> &mut M {
        if let Some(layout) = self.panel.layout.take() {
            let view = self.panel.input_view();
            let lost = [egui::Event::WindowFocused(false)];
            for a in self.panel.input.handle(&lost, &layout, &view) {
                self.panel.model.act(a);
            }
            self.panel.layout = Some(layout);
        }
        &mut self.panel.model
    }
}

impl<M: PanelModel> eframe::App for PanelApp<M> {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let actions = self.panel.show(ui);
        if !crate::host::DESKTOP {
            return;
        }
        if actions.iter().any(|a| {
            matches!(
                a,
                PanelAction::Press {
                    control: "quit",
                    ..
                }
            )
        }) {
            self.panel.input.release_all();
            ui.ctx().send_viewport_cmd(ViewportCommand::Close);
        }
    }

    #[cfg(not(target_os = "ios"))]
    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        (self.on_quit)(&mut self.panel.model);
    }

    #[cfg(target_os = "ios")]
    fn on_exit(&mut self) {
        (self.on_quit)(&mut self.panel.model);
    }
}

const USAGE: &str = "usage: mpc-rs --panel-demo [--fullscreen]

  --panel-demo   the panel over a demo model (no engine, no sound)
  --fullscreen   start fullscreen";

/// Runs the demo panel when `--panel-demo` is among the arguments; None otherwise.
pub fn run_from_args(args: impl IntoIterator<Item = String>) -> Option<ExitCode> {
    let args: Vec<String> = args.into_iter().collect();
    if !args.iter().any(|a| a == "--panel-demo") {
        return None;
    }
    let mut fullscreen = false;
    for a in args.iter().filter(|a| *a != "--panel-demo") {
        match a.as_str() {
            "--fullscreen" => fullscreen = true,
            "-h" | "--help" => {
                eprintln!("{USAGE}");
                return Some(ExitCode::SUCCESS);
            }
            other => {
                eprintln!("--panel-demo: unsupported argument: {other}\n{USAGE}");
                return Some(ExitCode::from(2));
            }
        }
    }
    Some(run(
        DemoModel::with_drum_names(),
        fullscreen,
        crate::touch::Options::default(),
        |_| {},
    ))
}

/// Opens the panel window over `model` until it is closed.
pub fn run<M: PanelModel + 'static>(
    model: M,
    fullscreen: bool,
    touch: crate::touch::Options,
    on_quit: fn(&mut M),
) -> ExitCode {
    let app = PanelApp::new(Panel::new(model).with_touch(touch), on_quit);
    let options = eframe::NativeOptions {
        viewport: crate::icon::viewport("mpc-rs")
            .with_inner_size([1280.0, 800.0])
            .with_fullscreen(fullscreen),
        ..Default::default()
    };
    match eframe::run_native("mpc-rs", options, Box::new(|_cc| Ok(Box::new(app)))) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("window: {e}");
            ExitCode::from(1)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_panel_flag_opts_in_and_bad_arguments_are_refused() {
        let args = |s: &str| s.split_whitespace().map(str::to_string).collect::<Vec<_>>();
        assert!(run_from_args(args("--kit /k --probe")).is_none());
        assert!(run_from_args(args("--panel")).is_none());
        assert_eq!(
            run_from_args(args("--panel-demo --nope")),
            Some(ExitCode::from(2))
        );
        assert_eq!(
            run_from_args(args("--panel-demo --help")),
            Some(ExitCode::SUCCESS)
        );
    }
}
