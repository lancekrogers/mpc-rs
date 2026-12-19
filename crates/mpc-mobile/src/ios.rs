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
    #[cfg(target_abi = "sim")]
    sheet: Option<String>,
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

#[cfg(target_abi = "sim")]
impl Shell {
    /// `--sheet import` or `--sheet <file in Documents>`: shows that sheet once the window is
    /// up, as a simulator takes no touches from a script.
    fn try_sheet(&mut self) {
        use mpc_app::host::Host;
        let Some(what) = self.sheet.take() else {
            return;
        };
        let Some(main) = MainThreadMarker::new() else {
            return;
        };
        let files = crate::files::Files::new(main);
        let home = std::path::PathBuf::from(std::env::var("HOME").unwrap_or_default());
        let shown = match what.as_str() {
            "import" => files.pick_audio(),
            file => files.share(&home.join("Documents").join(file)),
        };
        log::info!("sheet {what}: {shown:?}");
        std::mem::forget(files);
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
        #[cfg(target_abi = "sim")]
        self.try_sheet();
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
    let Some(main) = MainThreadMarker::new() else {
        log::error!("not started on the main thread");
        std::process::exit(1);
    };
    let (inputs, files) = (crate::inputs::IpadInputs, crate::files::Files::new(main));
    let app = match tablet::open(dirs.as_ref(), Box::new(inputs), Box::new(files)) {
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
        #[cfg(target_abi = "sim")]
        sheet: std::env::args().skip_while(|a| a != "--sheet").nth(1),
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
