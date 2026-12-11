use std::process::ExitCode;

use mpc_audio::midi::{MidiInput, MidiSnapshot, list_ports};
use mpc_core::PADS;
use mpc_core::midi::{Channel, MidiMap, NoteMap, VelocityCurve};

use crate::app::Audio;

pub const USAGE: &str =
    "  --midi <port>      play pads from a MIDI input: a port name (or part of one) or index;
                     `list` prints the ports, `off` (the default) opens none
  --midi-channel <n> 1-16, or `all` (default)
  --midi-note <n>    note of pad 1, pads 2-16 follow (default 36)
  --midi-velocity <curve>  linear (default), soft, hard, or full (every hit at 127)
  --midi-out <port>  send pad notes, Thru and clock to a MIDI output (MIDI Config sets
                     what is sent; MIDI Port USB uses the app's own ports instead)";

const PORT_CHARS: usize = 28;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Port {
    #[default]
    Off,
    List,
    Named(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MidiArgs {
    pub port: Port,
    pub map: MidiMap,
    pub out: Option<String>,
}

fn value(it: &mut impl Iterator<Item = String>, flag: &str, what: &str) -> Result<String, String> {
    it.next().ok_or_else(|| format!("{flag} needs {what}"))
}

/// Takes the MIDI flags out of the command line and leaves the rest in order.
pub fn split_args(
    args: impl IntoIterator<Item = String>,
) -> Result<(MidiArgs, Vec<String>), String> {
    let mut out = MidiArgs::default();
    let mut rest = Vec::new();
    let mut it = args.into_iter();
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--midi" => {
                let v = value(&mut it, "--midi", "a port name, `list` or `off`")?;
                out.port = match v.as_str() {
                    "off" => Port::Off,
                    "list" => Port::List,
                    "" => return Err("--midi needs a port name".into()),
                    _ => Port::Named(v),
                };
            }
            "--midi-channel" => {
                let v = value(&mut it, "--midi-channel", "1-16 or `all`")?;
                out.map.channel = match v.as_str() {
                    "all" | "omni" => Channel::Omni,
                    n => match n.parse::<u8>() {
                        Ok(c @ 1..=16) => Channel::Only(c - 1),
                        _ => return Err(format!("--midi-channel: not 1-16 or all: {v}")),
                    },
                };
            }
            "--midi-note" => {
                let v = value(&mut it, "--midi-note", "a note number")?;
                match v.parse::<u8>() {
                    Ok(n) if n <= 127 - (PADS as u8 - 1) => out.map.notes = NoteMap::from_base(n),
                    _ => return Err(format!("--midi-note: not a note from 0 to 112: {v}")),
                }
            }
            "--midi-out" => out.out = Some(value(&mut it, "--midi-out", "a port name")?),
            "--midi-velocity" => {
                let v = value(&mut it, "--midi-velocity", "a curve")?;
                out.map.full_level = v == "full";
                if !out.map.full_level {
                    out.map.curve = VelocityCurve::from_name(&v).ok_or_else(|| {
                        format!("--midi-velocity: not linear, soft, hard or full: {v}")
                    })?;
                }
            }
            _ => rest.push(arg),
        }
    }
    Ok((out, rest))
}

/// `--midi list`: names only, nothing is opened.
pub fn print_ports() -> ExitCode {
    match list_ports() {
        Ok(ports) if ports.is_empty() => {
            println!("no MIDI input ports");
            ExitCode::SUCCESS
        }
        Ok(ports) => {
            for (i, p) in ports.iter().enumerate() {
                println!("{i}: {p}");
            }
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("midi: {e}");
            ExitCode::from(1)
        }
    }
}

impl Midi {
    /// The panel's MIDI: the input through MIDI Config's rows, the output and the clock.
    pub fn start_linked(
        args: &MidiArgs,
        audio: &mut Audio,
        settings: mpc_core::midi_sync::MidiSettings,
        clock: Option<mpc_audio::ClockFeed>,
    ) -> (Midi, crate::midi_link::MidiLink) {
        let spec = match &args.port {
            Port::Named(spec) => Some(spec.as_str()),
            _ => None,
        };
        let sender = match audio {
            Audio::Running { controller, .. } => controller.take_sender(),
            _ => None,
        };
        let (link, input) = crate::midi_link::MidiLink::start(
            settings,
            spec,
            args.out.as_deref(),
            args.map.clone(),
            sender,
            clock,
        );
        let midi = match input {
            Some(input) => Midi::On { input, seen: 0 },
            None if spec.is_some() => Midi::Off("no audio"),
            None => Midi::Off(""),
        };
        (midi, link)
    }
}

/// The MIDI side as the app sees it.
pub enum Midi {
    Off(&'static str),
    On {
        input: MidiInput,
        /// Hits already flashed on the grid.
        seen: u64,
    },
}

impl Midi {
    /// Opens the configured port, sending hits straight to the audio thread.
    pub fn start(args: &MidiArgs, audio: &mut Audio) -> Midi {
        let Port::Named(spec) = &args.port else {
            return Midi::Off("");
        };
        let Audio::Running { controller, .. } = audio else {
            return Midi::Off("no audio");
        };
        match controller.take_sender() {
            Some(sender) => Midi::On {
                input: MidiInput::open(spec, args.map.clone(), sender),
                seen: 0,
            },
            None => Midi::Off("no command queue"),
        }
    }

    /// The bank A pad of a MIDI hit since the last call, to flash on the grid.
    pub fn new_hit(&mut self) -> Option<usize> {
        let Midi::On { input, seen } = self else {
            return None;
        };
        let s = input.status().snapshot();
        if s.hits == *seen {
            return None;
        }
        *seen = s.hits;
        let pad = s.last?.pad? as usize;
        (pad < PADS).then_some(pad)
    }

    pub fn probe_line(&self) -> String {
        match self {
            Midi::Off("") => "MIDI    off (--midi <port>)".into(),
            Midi::Off(why) => format!("MIDI    off: {why}"),
            Midi::On { input, .. } => describe(&input.status().snapshot()),
        }
    }
}

fn pad_label(pad: u8) -> String {
    format!(
        "{}{}",
        (b'A' + pad / PADS as u8) as char,
        pad as usize % PADS + 1
    )
}

pub fn describe(s: &MidiSnapshot) -> String {
    let mut port: String = s.port.chars().take(PORT_CHARS).collect();
    if s.port.chars().count() > PORT_CHARS {
        port.push_str("...");
    }
    let state = if s.connected { "open" } else { "waiting" };
    let last = s.last.as_ref().map_or("-".into(), |l| {
        let pad = l.pad.map_or("none".into(), pad_label);
        format!("n{} v{} pad {pad}", l.note, l.velocity)
    });
    let mut line = format!(
        "MIDI    {port} {state}  last {last}  hits {} off {} other {} cc {} clk {} drop {}",
        s.hits, s.releases, s.unmapped, s.cc, s.clock, s.dropped
    );
    if !s.note.is_empty() && !s.connected {
        line.push_str("  ");
        line.extend(s.note.chars().take(40));
    }
    line
}

#[cfg(test)]
mod tests {
    use super::*;
    use mpc_audio::midi::LastNote;

    fn split(s: &str) -> Result<(MidiArgs, Vec<String>), String> {
        split_args(s.split_whitespace().map(str::to_string))
    }

    #[test]
    fn midi_flags_come_out_and_the_rest_stays_in_order() {
        let (m, rest) = split("--probe --midi Pads --kit /k --midi-channel 10").unwrap();
        assert_eq!(m.port, Port::Named("Pads".into()));
        assert_eq!(m.map.channel, Channel::Only(9));
        assert_eq!(rest, vec!["--probe", "--kit", "/k"]);
        let (m, rest) = split("").unwrap();
        assert_eq!(m, MidiArgs::default());
        assert_eq!(m.port, Port::Off);
        assert!(rest.is_empty());
        assert_eq!(split("--midi list").unwrap().0.port, Port::List);
        assert_eq!(split("--midi Pads --midi off").unwrap().0.port, Port::Off);
        let (m, _) = split("--midi 0 --midi-note 48 --midi-velocity soft").unwrap();
        assert_eq!(m.map.pad_for(0, 48), Some(0));
        assert_eq!(m.map.pad_for(0, 36), None);
        assert_eq!(m.map.curve, VelocityCurve::Soft);
        assert!(!m.map.full_level);
        let (m, _) = split("--midi-velocity full --midi-channel all").unwrap();
        assert!(m.map.full_level);
        assert_eq!(m.map.channel, Channel::Omni);
    }

    #[test]
    fn bad_midi_flags_are_refused() {
        assert!(split("--midi").unwrap_err().contains("--midi needs"));
        assert!(split("--midi-channel 0").is_err());
        assert!(split("--midi-channel 17").is_err());
        assert!(split("--midi-channel x").is_err());
        assert!(split("--midi-note 113").is_err());
        assert!(split("--midi-note 112").is_ok());
        assert!(split("--midi-velocity loud").unwrap_err().contains("loud"));
    }

    #[test]
    fn off_unless_a_port_is_given() {
        let mut audio = Audio::Failed("x".into());
        let mut m = Midi::start(&MidiArgs::default(), &mut audio);
        assert_eq!(m.probe_line(), "MIDI    off (--midi <port>)");
        assert_eq!(m.new_hit(), None);
        let args = split("--midi Pads").unwrap().0;
        let m = Midi::start(&args, &mut audio);
        assert_eq!(m.probe_line(), "MIDI    off: no audio");
    }

    #[test]
    fn the_probe_line_names_the_port_note_and_pad() {
        let mut s = MidiSnapshot {
            connected: true,
            port: "Pad Controller MIDI 1 with a very long name".into(),
            last: Some(LastNote {
                note: 37,
                velocity: 99,
                pad: Some(17),
            }),
            hits: 4,
            releases: 3,
            ..MidiSnapshot::default()
        };
        let line = describe(&s);
        assert!(
            line.starts_with("MIDI    Pad Controller MIDI 1 with a... open"),
            "{line}"
        );
        assert!(line.contains("last n37 v99 pad B2  hits 4 off 3"), "{line}");
        s.connected = false;
        s.note = "port gone, waiting for it to return".into();
        s.last = Some(LastNote {
            note: 20,
            velocity: 5,
            pad: None,
        });
        let line = describe(&s);
        assert!(
            line.contains("waiting") && line.contains("pad none"),
            "{line}"
        );
        assert!(
            line.ends_with("port gone, waiting for it to return"),
            "{line}"
        );
        assert_eq!(pad_label(0), "A1");
        assert_eq!(pad_label(127), "H16");
    }
}
