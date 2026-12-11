use super::{Callback, PortSource};

const CLIENT: &str = "mpc-rs";

/// Input ports through midir (CoreMIDI, ALSA sequencer, WinMM).
pub struct MidirSource {
    lister: midir::MidiInput,
}

impl MidirSource {
    pub fn new() -> Result<Self, String> {
        Ok(Self { lister: client()? })
    }
}

fn client() -> Result<midir::MidiInput, String> {
    let mut input = midir::MidiInput::new(CLIENT).map_err(|e| e.to_string())?;
    input.ignore(midir::Ignore::Sysex | midir::Ignore::ActiveSense);
    Ok(input)
}

fn names(input: &midir::MidiInput) -> Vec<String> {
    input
        .ports()
        .iter()
        .filter_map(|p| input.port_name(p).ok())
        .collect()
}

impl PortSource for MidirSource {
    type Connection = midir::MidiInputConnection<()>;

    fn ports(&mut self) -> Result<Vec<String>, String> {
        Ok(names(&self.lister))
    }

    fn connect(&mut self, port: &str, mut callback: Callback) -> Result<Self::Connection, String> {
        let input = client()?;
        let found = input
            .ports()
            .into_iter()
            .find(|p| input.port_name(p).is_ok_and(|n| n == port))
            .ok_or_else(|| "port not found".to_string())?;
        input
            .connect(
                &found,
                "mpc-rs-in",
                move |t, bytes, _| callback(t, bytes),
                (),
            )
            .map_err(|e| e.kind().to_string())
    }
}

/// The input port names, in system order. Lists only; opens nothing.
pub fn list_ports() -> Result<Vec<String>, String> {
    Ok(names(&client()?))
}
