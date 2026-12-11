mod app;
mod input;
mod kit;
mod layout;

use std::path::PathBuf;
use std::process::ExitCode;

use app::{Audio, PadApp};
use mpc_audio::{OutputOptions, start_output};

const USAGE: &str = "usage: mpc-rs [--kit <dir>] [--probe] [--buffer <frames>] [--fullscreen]

  --kit <dir>        a folder with a term-mpc project.json and its WAVs, or a folder of WAVs
  --probe            show the touch probe readout
  --buffer <frames>  requested audio buffer (default 256; the device default if refused)
  --fullscreen       start fullscreen";

#[derive(Debug, PartialEq)]
struct Args {
    kit: Option<PathBuf>,
    probe: bool,
    buffer: Option<u32>,
    fullscreen: bool,
}

fn parse_args(args: impl IntoIterator<Item = String>) -> Result<Args, String> {
    let mut out = Args {
        kit: None,
        probe: false,
        buffer: Some(256),
        fullscreen: false,
    };
    let mut it = args.into_iter();
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--kit" => out.kit = Some(it.next().ok_or("--kit needs a folder")?.into()),
            "--probe" => out.probe = true,
            "--fullscreen" => out.fullscreen = true,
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
    Ok(out)
}

fn main() -> ExitCode {
    let args = match parse_args(std::env::args().skip(1)) {
        Ok(a) => a,
        Err(e) => {
            if !e.is_empty() {
                eprintln!("{e}");
            }
            eprintln!("{USAGE}");
            return if e.is_empty() {
                ExitCode::SUCCESS
            } else {
                ExitCode::from(2)
            };
        }
    };
    let kit = match &args.kit {
        Some(dir) => mpc_core::Kit::load_dir(dir),
        None => kit::bundled(),
    };
    let kit = match kit {
        Ok(k) => k,
        Err(e) => {
            eprintln!("kit: {e}");
            return ExitCode::from(1);
        }
    };
    let audio = match start_output(
        kit.clone(),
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
    let app = PadApp::new(&kit, audio, args.probe);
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
                kit: Some("/k".into()),
                probe: true,
                buffer: Some(128),
                fullscreen: true
            }
        );
        assert_eq!(parse("").unwrap().buffer, Some(256));
        assert_eq!(parse("--buffer 0").unwrap().buffer, None);
    }

    #[test]
    fn rejects_bad_flags() {
        assert!(parse("--kit").is_err());
        assert!(parse("--buffer x").unwrap_err().contains("not a number"));
        assert!(parse("--nope").unwrap_err().contains("unknown"));
        assert_eq!(parse("--help").unwrap_err(), "");
    }
}
