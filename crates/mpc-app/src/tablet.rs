//! The panel for a tablet's own shell (`mpc-mobile`): no command line, projects in the
//! folders given, and a save whenever the system takes the screen away.

use mpc_audio::InputHost;
use mpc_audio::midi::ANY;
use mpc_core::record::RecConfig;

use crate::dirs::Dirs;
use crate::host::Host;
use crate::panel::{EngineModel, Panel, PanelApp};
use crate::{capture, midi, startup, touch};

/// The audio buffer asked for, in frames; the system may give another.
const BUFFER: u32 = 256;

pub struct TabletApp(PanelApp<EngineModel>);

/// Opens the last project (or the first one) with sound and MIDI. `inputs` is where samples
/// are recorded from.
/// `host` picks and shares files.
pub fn open(
    dirs: Option<&Dirs>,
    inputs: Box<dyn InputHost>,
    host: Box<dyn Host>,
) -> Result<TabletApp, String> {
    let mut launch = startup::open(&startup::Open::Default, false, dirs)?;
    let mut sampling = capture::Sampling::new(inputs, RecConfig::default());
    if let Some(note) = startup::restore_input(&mut sampling, None, &launch) {
        launch.session.message = note;
    }
    let args = startup::midi_ports(
        midi::MidiArgs {
            port: midi::Port::Named(ANY.into()),
            ..Default::default()
        },
        false,
        false,
        &mut launch.machine,
    );
    let model = crate::open_engine(launch, sampling, &args, dirs, Some(BUFFER)).with_host(host);
    let options = touch::Options {
        mode: touch::Mode::Window,
        ..Default::default()
    };
    Ok(TabletApp(PanelApp::new(
        Panel::new(model).with_touch(options),
        EngineModel::closing,
    )))
}

impl TabletApp {
    /// One line on the sound output, for the log.
    pub fn sound(&self) -> String {
        self.0.model().sound_line()
    }

    /// The sequencer is running or a take is being recorded.
    pub fn busy(&self) -> bool {
        self.0.model().running()
    }

    /// The system is taking the screen away and may end the app without another word: held
    /// pads are let go, and the project and settings are written now.
    pub fn hide(&mut self) {
        self.0.let_go().hidden();
    }

    /// Opens the sound output again when the system took it away, as Android does when
    /// headphones come or go; None when it plays.
    pub fn recover_sound(&mut self) -> Option<Result<(), String>> {
        self.0.model_mut().recover_sound()
    }

    /// In the background: with nothing playing or recording the sound output stops, so the
    /// system can put the app to sleep.
    pub fn background(&mut self) -> Result<(), String> {
        self.hide();
        if self.busy() {
            return Ok(());
        }
        self.0.let_go().rest(true)
    }

    /// On the screen again: the sound output runs.
    pub fn foreground(&mut self) -> Result<(), String> {
        self.0.let_go().rest(false)
    }
}

impl eframe::App for TabletApp {
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        self.0.ui(ui, frame);
    }

    #[cfg(not(target_os = "ios"))]
    fn on_exit(&mut self, gl: Option<&eframe::glow::Context>) {
        self.0.on_exit(gl);
    }

    #[cfg(target_os = "ios")]
    fn on_exit(&mut self) {
        self.0.on_exit();
    }
}
