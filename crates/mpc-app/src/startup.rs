//! What a launch opens: the project (the one given, the last one open, or a first project
//! made from the bundled kit), the machine settings, and the input to sample from.

use std::path::{Path, PathBuf};

use mpc_audio::InputSpec;
use mpc_core::Kit;
use mpc_core::project::PROJECT_FILE;
use serde_json::Value;

use crate::capture::{Sampling, chosen_input};
use crate::dirs::Dirs;
use crate::machine::{self, Machine};
use crate::midi::{MidiArgs, Port};
use crate::session::Session;

/// The first project's folder name.
pub const FIRST_PROJECT: &str = "Basic Kit";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Open {
    /// `--project DIR`.
    Dir(PathBuf),
    /// `--kit DIR`: played, never saved.
    Kit(PathBuf),
    /// No flag: the last project open, or a first one in the data folder.
    Default,
    /// `--no-project`: the bundled kit, and nothing is written anywhere.
    Nothing,
}

pub struct Launch {
    pub session: Session,
    pub kit: Kit,
    pub machine: Machine,
}

/// Opens what `open` asks for. `dirs` None (no home folder) falls back to writing nothing.
pub fn open(open: &Open, read_only: bool, dirs: Option<&Dirs>) -> Result<Launch, String> {
    let writes = !read_only && *open != Open::Nothing;
    let mut machine = match dirs {
        Some(d) => Machine::load(&d.settings_file(), writes),
        None => Machine::default(),
    };
    let (mut session, kit) = match open {
        Open::Dir(dir) => Session::open(dir).map_err(|e| format!("project: {e}"))?,
        Open::Kit(dir) => Session::kit_folder(dir).map_err(|e| format!("kit: {e}"))?,
        Open::Nothing => {
            let (mut s, k) = Session::bundled().map_err(|e| format!("kit: {e}"))?;
            s.message = "--no-project: nothing is saved".into();
            (s, k)
        }
        Open::Default => match dirs {
            Some(d) => default_project(d, &machine, read_only)?,
            None => {
                let (mut s, k) = Session::bundled().map_err(|e| format!("kit: {e}"))?;
                s.message = "no home folder: nothing is saved".into();
                (s, k)
            }
        },
    };
    if read_only {
        session.read_only = true;
        session.message = "read-only: nothing is saved or written".into();
    }
    machine.tracks_project = writes && matches!(open, Open::Dir(_) | Open::Default);
    machine.apply(&mut session.project);
    machine.adopt(&session.project);
    if machine.tracks_project
        && let Some(dir) = &session.dir
    {
        machine.set(machine::LAST_PROJECT, Some(path_value(dir)));
    }
    if let Some(note) = machine.note.take() {
        session.message = note;
    }
    if let Err(e) = machine.sync() {
        session.message = format!("settings not saved: {e}");
    }
    Ok(Launch {
        session,
        kit,
        machine,
    })
}

fn path_value(p: &Path) -> Value {
    Value::String(p.to_string_lossy().into_owned())
}

/// The last project open, if its folder still holds one; else the first project, made from
/// the bundled kit and saved at once so a relaunch reopens it.
fn default_project(
    dirs: &Dirs,
    machine: &Machine,
    read_only: bool,
) -> Result<(Session, Kit), String> {
    if let Some(last) = machine.str(machine::LAST_PROJECT).map(PathBuf::from)
        && last.join(PROJECT_FILE).is_file()
    {
        return Session::open(&last).map_err(|e| format!("project {}: {e}", last.display()));
    }
    let root = dirs.projects();
    let dir = root.join(FIRST_PROJECT);
    let dir = if dir.exists() && !dir.join(PROJECT_FILE).is_file() {
        (2..)
            .map(|n| root.join(format!("{FIRST_PROJECT} {n}")))
            .find(|p| !p.exists() || p.join(PROJECT_FILE).is_file())
            .unwrap_or(dir)
    } else {
        dir
    };
    let fresh = !dir.join(PROJECT_FILE).is_file();
    let (mut session, kit) = Session::open(&dir).map_err(|e| format!("project: {e}"))?;
    if fresh && !read_only {
        session.project.name = FIRST_PROJECT.into();
        session.save().map_err(|e| format!("first project: {e}"))?;
        session.message = format!("first launch: project {FIRST_PROJECT} - press PLAY");
    }
    Ok((session, kit))
}

/// Puts the input to sample from on `sampling`: `--input`, else the saved one. A saved input
/// that is not listed now falls back to the system default for this run and stays saved;
/// with none saved, the system default is used, as the device starts on its own input.
/// Nothing is opened. Returns what to show on the status line.
pub fn restore_input(
    sampling: &mut Sampling,
    flag: Option<&str>,
    launch: &Launch,
) -> Option<String> {
    let (spec, source) = chosen_input(flag, &launch.session.project);
    let _ = sampling.set_source(source);
    let Some(spec) = spec else {
        let _ = sampling.select(&InputSpec::Default);
        return None;
    };
    match sampling.select(&spec) {
        Ok(_) => None,
        Err(e) => {
            let saved = match &spec {
                InputSpec::Id { label: Some(l), .. } => l.clone(),
                InputSpec::Id { id, .. } => id.clone(),
                InputSpec::Name(n) => n.clone(),
                InputSpec::Index(i) => format!("input {i}"),
                InputSpec::Default => "the default input".into(),
            };
            Some(match sampling.select(&InputSpec::Default) {
                Ok(name) => format!("input {saved} not found ({e}); using the default, {name}"),
                Err(_) => format!("input {saved} not found ({e}); no input to sample from"),
            })
        }
    }
}

/// MIDI ports: a `--midi` or `--midi-out` given is used and kept; without one, the port kept
/// from an earlier launch is used. `--midi off` forgets the kept input.
pub fn midi_ports(
    mut args: MidiArgs,
    in_given: bool,
    out_given: bool,
    machine: &mut Machine,
) -> MidiArgs {
    if in_given {
        let kept = match &args.port {
            Port::Named(p) => Some(Value::String(p.clone())),
            _ => None,
        };
        machine.set(machine::MIDI_IN, kept);
    } else if let Some(p) = machine.str(machine::MIDI_IN) {
        args.port = Port::Named(p.to_string());
    }
    if out_given {
        machine.set(machine::MIDI_OUT, args.out.clone().map(Value::String));
    } else if let Some(p) = machine.str(machine::MIDI_OUT) {
        args.out = Some(p.to_string());
    }
    let _ = machine.sync();
    args
}
