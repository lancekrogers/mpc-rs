//! The entry point: the app's activity (android/app) calls `android_main` on a thread of its
//! own, which runs the window and the panel.

mod activity;
mod inputs;
mod logcat;

use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use activity::Activity;
use eframe::{EframeWinitApplication, UserEvent};
use mpc_app::dirs::Dirs;
use mpc_app::tablet::{self, TabletApp};
use winit::application::ApplicationHandler;
use winit::event::{DeviceEvent, DeviceId, StartCause, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::platform::android::EventLoopBuilderExtAndroid;
use winit::platform::android::activity::AndroidApp;
use winit::window::WindowId;

/// Between two tries to open a sound output that went away.
const RETRY: Duration = Duration::from_secs(1);

struct Shell {
    app: Rc<RefCell<TabletApp>>,
    activity: Activity,
    busy: bool,
    tried: Option<Instant>,
    screen: Option<(egui::Rect, egui::Rect)>,
}

impl Shell {
    fn keep_sound(&mut self) {
        if self.tried.is_some_and(|t| t.elapsed() < RETRY) {
            return;
        }
        let mut app = self.app.borrow_mut();
        self.tried = match app.recover_sound() {
            None => None,
            Some(Ok(())) => {
                log::info!("sound output opened again: {}", app.sound());
                None
            }
            Some(Err(e)) => {
                log::warn!("sound output: {e}");
                Some(Instant::now())
            }
        };
    }
}

impl eframe::App for Shell {
    /// The camera cut-out and whatever bars the system shows are kept clear.
    fn raw_input_hook(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        let scale = ctx.pixels_per_point().max(0.1);
        let [left, top, right, bottom] = self.activity.insets().map(|px| px as f32 / scale);
        raw.safe_area_insets = Some(egui::SafeAreaInsets(egui::epaint::MarginF32 {
            left,
            right,
            top,
            bottom,
        }));
    }

    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let screen = (ui.ctx().viewport_rect(), ui.ctx().content_rect());
        if self.screen != Some(screen) {
            log::info!("screen {:?}, safe area {:?}", screen.0, screen.1);
            self.screen = Some(screen);
        }
        if ui.input(|i| i.key_pressed(egui::Key::BrowserBack)) {
            self.activity.leave();
        }
        self.keep_sound();
        let busy = {
            let mut app = self.app.borrow_mut();
            app.ui(ui, frame);
            app.busy()
        };
        if busy != self.busy {
            self.busy = busy;
            self.activity.busy(busy);
        }
    }

    fn on_exit(&mut self, gl: Option<&eframe::glow::Context>) {
        self.app.borrow_mut().on_exit(gl);
    }
}

/// eframe's event handler, with the app told when its window goes and comes back. Android
/// waits for `suspended` to return, and may end the app any time after it.
struct Life<'a> {
    window: EframeWinitApplication<'a>,
    app: Rc<RefCell<TabletApp>>,
    away: bool,
}

impl ApplicationHandler<UserEvent> for Life<'_> {
    fn suspended(&mut self, on: &ActiveEventLoop) {
        match self.app.borrow_mut().background() {
            Ok(()) => log::info!("in the background, saved"),
            Err(e) => log::warn!("in the background, saved: {e}"),
        }
        self.away = true;
        self.window.suspended(on);
    }

    fn resumed(&mut self, on: &ActiveEventLoop) {
        if std::mem::take(&mut self.away) {
            match self.app.borrow_mut().foreground() {
                Ok(()) => log::info!("on the screen again"),
                Err(e) => log::warn!("on the screen again: {e}"),
            }
        }
        self.window.resumed(on);
    }

    fn new_events(&mut self, on: &ActiveEventLoop, cause: StartCause) {
        self.window.new_events(on, cause);
    }

    fn user_event(&mut self, on: &ActiveEventLoop, event: UserEvent) {
        self.window.user_event(on, event);
    }

    fn window_event(&mut self, on: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        self.window.window_event(on, id, event);
    }

    fn device_event(&mut self, on: &ActiveEventLoop, id: DeviceId, event: DeviceEvent) {
        self.window.device_event(on, id, event);
    }

    fn about_to_wait(&mut self, on: &ActiveEventLoop) {
        self.window.about_to_wait(on);
    }

    fn exiting(&mut self, on: &ActiveEventLoop) {
        self.window.exiting(on);
    }

    fn memory_warning(&mut self, on: &ActiveEventLoop) {
        self.window.memory_warning(on);
    }
}

fn run(android: AndroidApp) -> Result<(), String> {
    let root = android
        .internal_data_path()
        .ok_or("no folder for the projects")?;
    let dirs = Dirs {
        config: root.join("config"),
        data: root.join("mpc-rs"),
    };
    let activity = Activity::new(&android);
    let app = tablet::open(
        Some(&dirs),
        Box::new(inputs::TabletInputs(activity.clone())),
        Box::new(activity.clone()),
    )?;
    log::info!("sound output: {}", app.sound());
    let app = Rc::new(RefCell::new(app));
    let shell = Shell {
        app: app.clone(),
        activity,
        busy: false,
        tried: None,
        screen: None,
    };
    let events = EventLoop::<UserEvent>::with_user_event()
        .with_android_app(android.clone())
        .build()
        .map_err(|e| e.to_string())?;
    events.set_control_flow(ControlFlow::Wait);
    let options = eframe::NativeOptions {
        android_app: Some(android),
        ..Default::default()
    };
    let window = eframe::create_native(
        "mpc-rs",
        options,
        Box::new(|_| Ok(Box::new(shell))),
        &events,
    );
    let mut life = Life {
        window,
        app,
        away: false,
    };
    events.run_app(&mut life).map_err(|e| e.to_string())
}

#[unsafe(no_mangle)]
fn android_main(android: AndroidApp) {
    logcat::install();
    if let Err(e) = run(android) {
        log::error!("not opened: {e}");
        std::process::exit(1);
    }
}
