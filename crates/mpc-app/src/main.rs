mod app;
mod buttons;
mod capture;
mod expressive;
mod input;
mod kit;
mod layout;
mod live;
mod midi;
mod midi_link;
mod panel;
mod session;
mod touch;
mod transport;

use std::path::PathBuf;
use std::process::ExitCode;

use app::{Audio, PadApp};
use mpc_audio::{CpalInputs, OutputOptions, clock_pair, start_output_prepared};
use mpc_core::record::RecConfig;
use session::Session;

const USAGE: &str =
    "usage: mpc-rs [--project <dir> [--read-only] | --kit <dir>] [--simple | --probe] [--buffer <frames>]
              [--fullscreen] [--touch window|direct|auto] [--touch-device <path>]
              [--input <name|default|index> | --input list]
       mpc-rs --panel-demo [--fullscreen]

  --project <dir>    open a term-mpc project folder and save into it (created on first save);
                     changes are saved by themselves, without asking
  --read-only        write nothing: no saves, takes, exports or imports
  --kit <dir>        play a folder with a term-mpc project.json, or a folder of WAVs (not saved)
  --panel            the full panel (the default)
  --simple           the simple pad grid with a transport bar instead of the panel
  --probe            the simple pad grid with the touch probe readout
  --panel-demo       the panel over a demo model: no engine, no sound
  --buffer <frames>  requested audio buffer (default 256; the device default if refused)
  --fullscreen       start fullscreen
  --touch <mode>     window: touches from the window only; direct: also read the touchscreen
                     itself (Linux, needs the input group); auto (default): direct when possible.
                     Applies to the panel and the grid
  --touch-device <p> the touchscreen to read, e.g. /dev/input/event9 (default: found by itself)
  --input <device>   input to sample from: a name from --input list, default, or an index;
                     it is opened only when sampling starts, and a missing one is never replaced
  --input list       list the input devices and exit";

#[derive(Debug, PartialEq)]
struct Args {
    project: Option<PathBuf>,
    kit: Option<PathBuf>,
    probe: bool,
    read_only: bool,
    /// The simple pad grid instead of the panel.
    grid: bool,
    buffer: Option<u32>,
    fullscreen: bool,
    touch: touch::Options,
    input: Option<String>,
}

fn parse_args(args: impl IntoIterator<Item = String>) -> Result<Args, String> {
    let mut out = Args {
        project: None,
        kit: None,
        probe: false,
        read_only: false,
        grid: false,
        buffer: Some(256),
        fullscreen: false,
        touch: touch::Options::default(),
        input: None,
    };
    let mut it = args.into_iter();
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--kit" => out.kit = Some(it.next().ok_or("--kit needs a folder")?.into()),
            "--project" => out.project = Some(it.next().ok_or("--project needs a folder")?.into()),
            "--probe" => {
                out.probe = true;
                out.grid = true;
            }
            "--simple" => out.grid = true,
            "--read-only" => out.read_only = true,
            "--panel" => out.grid = false,
            "--fullscreen" => out.fullscreen = true,
            "--touch" => {
                out.touch.mode = touch::Mode::parse(&it.next().ok_or("--touch needs a mode")?)?
            }
            "--touch-device" => {
                out.touch.device = Some(it.next().ok_or("--touch-device needs a path")?.into())
            }
            "--input" => out.input = Some(it.next().ok_or("--input needs a device or list")?),
            "--buffer" => {
                let v = it.next().ok_or("--buffer needs a frame count")?;
                let n: u32 = v
                    .parse()
                    .map_err(|_| format!("--buffer: not a number: {v}"))?;
                out.buffer = if n == 0 { None } else { Some(n) };
            }
            "-h" | "--help" => return Err(String::new()),
            other => return Err(format!("unknown argument: {other}")),
        }
    }
    if out.project.is_some() && out.kit.is_some() {
        return Err("--project and --kit cannot be used together".into());
    }
    Ok(out)
}

fn main() -> ExitCode {
    if let Some(code) = panel::run_from_args(std::env::args().skip(1)) {
        return code;
    }
    let (midi_args, argv) = match midi::split_args(std::env::args().skip(1)) {
        Ok(x) => x,
        Err(e) => {
            eprintln!("{e}\n{USAGE}\n{}", midi::USAGE);
            return ExitCode::from(2);
        }
    };
    if midi_args.port == midi::Port::List {
        return midi::print_ports();
    }
    let args = match parse_args(argv) {
        Ok(a) => a,
        Err(e) => {
            if !e.is_empty() {
                eprintln!("{e}");
            }
            eprintln!("{USAGE}\n{}", midi::USAGE);
            return if e.is_empty() {
                ExitCode::SUCCESS
            } else {
                ExitCode::from(2)
            };
        }
    };
    if args.input.as_deref() == Some("list") {
        return match capture::list_inputs(&CpalInputs) {
            Ok(text) => {
                print!("{text}");
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("{e}");
                ExitCode::from(1)
            }
        };
    }
    let opened = match (&args.project, &args.kit) {
        (Some(dir), _) => Session::open(dir).map_err(|e| format!("project: {e}")),
        (None, Some(dir)) => Session::kit_folder(dir).map_err(|e| format!("kit: {e}")),
        (None, None) => Session::bundled().map_err(|e| format!("kit: {e}")),
    };
    let (mut session, kit) = match opened {
        Ok(x) => x,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::from(1);
        }
    };
    if args.read_only {
        session.read_only = true;
        session.message = "read-only: nothing is saved or written".into();
    }
    for (id, why) in &kit.missing {
        eprintln!("sample {id}: {why}");
    }
    let mut sampling = capture::Sampling::new(Box::new(CpalInputs), RecConfig::default());
    let (spec, source) = capture::chosen_input(args.input.as_deref(), &session.project);
    let _ = sampling.set_source(source);
    if let Some(spec) = spec {
        match sampling.select(&spec) {
            Ok(name) => eprintln!("input: {name} (opened when sampling starts)"),
            Err(e) => match sampling.select(&mpc_audio::InputSpec::Default) {
                Ok(name) => eprintln!("input: {e}; using the default, {name}"),
                Err(_) => eprintln!("input: {e}; nothing opened"),
            },
        }
    }
    let midi_settings = mpc_core::midi_sync::MidiSettings::from_settings(
        &session.project.app.clone().unwrap_or_default(),
        midi_link::SETTINGS_KEY,
    );
    let mut tap = sampling.tap_maker();
    let mut clock = None;
    let panel = !args.grid;
    let mut audio = match start_output_prepared(
        kit.clone(),
        &session.project,
        &OutputOptions {
            buffer_frames: args.buffer,
        },
        &mut |rate, engine| {
            if let Some(t) = tap(rate) {
                engine.set_tap(t);
            }
            if panel {
                let (out, feed) = clock_pair(rate);
                engine.set_clock_out(out);
                clock = Some(feed);
            }
        },
    ) {
        Ok((controller, output)) => Audio::Running {
            controller,
            output: Box::new(output),
        },
        Err(e) => {
            eprintln!("audio: {e}");
            Audio::Failed(e.to_string())
        }
    };
    if panel {
        let (midi, link) =
            midi::Midi::start_linked(&midi_args, &mut audio, midi_settings, clock.take());
        let rate = match &audio {
            Audio::Running { output, .. } => output.info.sample_rate,
            _ => 44_100,
        };
        let model = panel::EngineModel::new(session, kit, audio, rate)
            .with_sampling(sampling)
            .with_midi(midi)
            .with_link(link);
        return panel::run(
            model,
            args.fullscreen,
            args.touch,
            panel::EngineModel::closing,
        );
    }
    let midi = midi::Midi::start(&midi_args, &mut audio);
    let mut app = PadApp::new(&kit, session, audio, args.probe).with_touch(args.touch);
    app.midi = midi;
    app.sampling = Some(sampling);
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("mpc-rs")
            .with_inner_size([900.0, 700.0])
            .with_fullscreen(args.fullscreen),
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

    fn parse(s: &str) -> Result<Args, String> {
        parse_args(s.split_whitespace().map(str::to_string))
    }

    #[test]
    fn parses_flags() {
        let a = parse("--kit /k --probe --buffer 128 --fullscreen").unwrap();
        assert_eq!(
            a,
            Args {
                project: None,
                kit: Some("/k".into()),
                probe: true,
                read_only: false,
                grid: true,
                buffer: Some(128),
                fullscreen: true,
                touch: touch::Options::default(),
                input: None,
            }
        );
        assert_eq!(parse("").unwrap().buffer, Some(256));
        assert!(!parse("").unwrap().grid, "the panel is the default");
        assert!(!parse("--panel").unwrap().grid);
        let simple = parse("--simple").unwrap();
        assert!(simple.grid && !simple.probe);
        assert_eq!(parse("--buffer 0").unwrap().buffer, None);
        let t = parse("--touch direct --touch-device /dev/input/event3")
            .unwrap()
            .touch;
        assert_eq!(t.mode, touch::Mode::Direct);
        assert_eq!(t.device, Some("/dev/input/event3".into()));
        assert_eq!(
            parse("--touch window").unwrap().touch.mode,
            touch::Mode::Window
        );
    }

    #[test]
    fn rejects_bad_flags() {
        assert!(parse("--kit").is_err());
        assert!(parse("--buffer x").unwrap_err().contains("not a number"));
        assert!(parse("--nope").unwrap_err().contains("unknown"));
        assert!(parse("--project").is_err());
        assert!(parse("--project /a --kit /b").is_err());
        assert_eq!(parse("--project /a").unwrap().project, Some("/a".into()));
        assert!(parse("--project /a --read-only").unwrap().read_only);
        assert!(!parse("--project /a").unwrap().read_only);
        assert_eq!(parse("--help").unwrap_err(), "");
        assert!(
            parse("--touch sideways")
                .unwrap_err()
                .contains("window, direct or auto")
        );
        assert!(parse("--touch").is_err() && parse("--touch-device").is_err());
        assert!(parse("--input").is_err());
        assert_eq!(
            parse("--input list").unwrap().input.as_deref(),
            Some("list")
        );
        assert_eq!(parse("--input :2").unwrap().input.as_deref(), Some(":2"));
    }
}
