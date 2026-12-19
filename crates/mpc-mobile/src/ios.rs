//! The entry point, called from the app's `main` (ios/main.m).

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use eframe::egui_wgpu::{WgpuConfiguration, WgpuSetup, WgpuSetupCreateNew};
use mpc_app::tablet::{self, TabletApp};
use objc2::MainThreadMarker;
use objc2_ui_kit::UIApplication;

/// Asks the GPU for the limits it has. egui's default asks for WebGPU's full set, which the
/// simulator falls short of, and then no window is made.
fn wgpu_options() -> WgpuConfiguration {
    let mut setup = WgpuSetupCreateNew::without_display_handle();
    setup.device_descriptor = Arc::new(|adapter| eframe::wgpu::DeviceDescriptor {
        label: Some("mpc-rs"),
        required_limits: adapter.limits(),
        ..Default::default()
    });
    WgpuConfiguration {
        wgpu_setup: WgpuSetup::CreateNew(setup),
        ..Default::default()
    }
}

struct Shell {
    app: Rc<RefCell<TabletApp>>,
    screen: Option<(egui::Rect, egui::Rect)>,
    awake: bool,
}

impl Shell {
    /// The screen stays on while something plays or records.
    fn keep_awake(&mut self, on: bool) {
        if self.awake != on
            && let Some(main) = MainThreadMarker::new()
        {
            UIApplication::sharedApplication(main).setIdleTimerDisabled(on);
            self.awake = on;
        }
    }
}

impl eframe::App for Shell {
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let screen = (ui.ctx().viewport_rect(), ui.ctx().content_rect());
        if self.screen != Some(screen) {
            log::info!("screen {:?}, safe area {:?}", screen.0, screen.1);
            self.screen = Some(screen);
        }
        let busy = {
            let mut app = self.app.borrow_mut();
            app.ui(ui, frame);
            app.busy()
        };
        self.keep_awake(busy);
    }

    fn on_exit(&mut self) {
        self.app.borrow_mut().on_exit();
    }
}

/// Opens the sampler full screen; never returns.
#[unsafe(no_mangle)]
pub extern "C" fn mpc_start() {
    crate::log_ios::install();
    crate::sound::start();
    let dirs = mpc_app::dirs::from_env();
    if let Some(d) = &dirs {
        log::info!("projects in {}", d.projects().display());
    }
    let app = match tablet::open(dirs.as_ref(), Box::new(crate::inputs::IpadInputs)) {
        Ok(app) => Rc::new(RefCell::new(app)),
        Err(e) => {
            log::error!("not opened: {e}");
            std::process::exit(1);
        }
    };
    log::info!("sound output: {}", app.borrow().sound());
    crate::life::watch(&app);
    let shell = Shell {
        app,
        screen: None,
        awake: false,
    };
    let options = eframe::NativeOptions {
        wgpu_options: wgpu_options(),
        ..Default::default()
    };
    if let Err(e) = eframe::run_native("mpc-rs", options, Box::new(|_| Ok(Box::new(shell)))) {
        log::error!("window: {e:?}");
        std::process::exit(1);
    }
}
