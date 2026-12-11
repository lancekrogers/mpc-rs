mod app;
mod buttons;
mod input;
mod kit;
mod layout;
mod midi;
mod session;
mod touch;
mod transport;

use std::path::PathBuf;
use std::process::ExitCode;

use app::{Audio, PadApp};
use mpc_audio::{OutputOptions, start_output};
use session::Session;

const USAGE: &str =
    "usage: mpc-rs [--project <dir> | --kit <dir>] [--probe] [--buffer <frames>] [--fullscreen]
              [--touch window|direct|auto] [--touch-device <path>]

  --project <dir>    open a term-mpc project folder and save into it (created on first save)
  --kit <dir>        play a folder with a term-mpc project.json, or a folder of WAVs (not saved)
  --probe            show the touch probe readout
  --buffer <frames>  requested audio buffer (default 256; the device default if refused)
  --fullscreen       start fullscreen
  --touch <mode>     window: touches from the window only; direct: also read the touchscreen
                     itself (Linux, needs the input group); auto (default): direct when possible
  --touch-device <p> the touchscreen to read, e.g. /dev/input/event9 (default: found by itself)";

#[derive(Debug, PartialEq)]
struct Args {
    project: Option<PathBuf>,
    kit: Option<PathBuf>,
    probe: bool,
    buffer: Option<u32>,
    fullscreen: bool,
    touch: touch::Options,
}

fn parse_args(args: impl IntoIterator<Item = String>) -> Result<Args, String> {
    let mut out = Args {
        project: None,
        kit: None,
        probe: false,
        buffer: Some(256),
        fullscreen: false,
        touch: touch::Options::default(),
    };
    let mut it = args.into_iter();
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--kit" => out.kit = Some(it.next().ok_or("--kit needs a folder")?.into()),
            "--project" => out.project = Some(it.next().ok_or("--project needs a folder")?.into()),
            "--probe" => out.probe = true,
            "--fullscreen" => out.fullscreen = true,
            "--touch" => {
                out.touch.mode = touch::Mode::parse(&it.next().ok_or("--touch needs a mode")?)?
            }
            "--touch-device" => {
                out.touch.device = Some(it.next().ok_or("--touch-device needs a path")?.into())
            }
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
    let opened = match (&args.project, &args.kit) {
        (Some(dir), _) => Session::open(dir).map_err(|e| format!("project: {e}")),
        (None, Some(dir)) => Session::kit_folder(dir).map_err(|e| format!("kit: {e}")),
        (None, None) => Session::bundled().map_err(|e| format!("kit: {e}")),
    };
    let (session, kit) = match opened {
        Ok(x) => x,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::from(1);
        }
    };
    for (id, why) in &kit.missing {
        eprintln!("sample {id}: {why}");
    }
    let mut audio = match start_output(
        kit.clone(),
        &session.project,
        &OutputOptions {
            buffer_frames: args.buffer,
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
    let midi = midi::Midi::start(&midi_args, &mut audio);
    let mut app = PadApp::new(&kit, session, audio, args.probe).with_touch(args.touch);
    app.midi = midi;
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
                buffer: Some(128),
                fullscreen: true,
                touch: touch::Options::default(),
            }
        );
        assert_eq!(parse("").unwrap().buffer, Some(256));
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
        assert_eq!(parse("--help").unwrap_err(), "");
        assert!(
            parse("--touch sideways")
                .unwrap_err()
                .contains("window, direct or auto")
        );
        assert!(parse("--touch").is_err() && parse("--touch-device").is_err());
    }
}
