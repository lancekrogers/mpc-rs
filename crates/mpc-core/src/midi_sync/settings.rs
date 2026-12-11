//! The guide's MIDI Configuration rows (without the CV rows, which need a DC-coupled
//! output), as a value the app keeps in its own settings. term-mpc has no keys for them.

use serde_json::{Map, Value, json};

use crate::midi::Channel;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MidiPort {
    /// The rear jacks; on a computer, the OS port the user chose.
    #[default]
    External,
    /// The device as a USB MIDI device; on a computer, the app's own virtual port.
    Usb,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PadMidiOut {
    #[default]
    Never,
    Always,
    /// Only pads with no sample send notes.
    Empty,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SyncMode {
    #[default]
    Off,
    MidiClock,
    /// MIDI Time Code, 30 fps non-drop.
    Mtc,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ProgramChange {
    #[default]
    Off,
    /// Program n selects sequence n + 1.
    Sequence,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MidiSettings {
    pub port: MidiPort,
    pub in_channel: Channel,
    /// 0-15 (channel 1-16).
    pub out_channel: u8,
    pub pad_in: bool,
    pub pad_out: PadMidiOut,
    pub sync_in: SyncMode,
    pub sync_out: SyncMode,
    pub thru: bool,
    pub program_change: ProgramChange,
}

impl Default for MidiSettings {
    fn default() -> Self {
        Self {
            port: MidiPort::External,
            in_channel: Channel::Omni,
            out_channel: 0,
            pad_in: true,
            pad_out: PadMidiOut::Never,
            sync_in: SyncMode::Off,
            sync_out: SyncMode::Off,
            thru: false,
            program_change: ProgramChange::Off,
        }
    }
}

fn on_off(v: bool) -> &'static str {
    if v { "On" } else { "Off" }
}

impl SyncMode {
    pub fn name(self) -> &'static str {
        match self {
            SyncMode::Off => "Off",
            SyncMode::MidiClock => "Midi Clock",
            SyncMode::Mtc => "MTC",
        }
    }

    fn from_name(s: &str) -> Option<SyncMode> {
        [SyncMode::Off, SyncMode::MidiClock, SyncMode::Mtc]
            .into_iter()
            .find(|m| m.name() == s)
    }

    pub fn clock(self) -> bool {
        self == SyncMode::MidiClock
    }

    pub fn mtc(self) -> bool {
        self == SyncMode::Mtc
    }
}

impl MidiSettings {
    /// Rows with the guide's names and values, e.g. `"MIDI Sync In": "Midi Clock"`.
    pub fn to_json(&self) -> Value {
        json!({
            "MIDI Port": match self.port { MidiPort::External => "External", MidiPort::Usb => "USB" },
            "MIDI In Channel": match self.in_channel {
                Channel::Omni => "All".to_string(),
                Channel::Only(c) => (c + 1).to_string(),
            },
            "MIDI Out Channel": (self.out_channel + 1).to_string(),
            "Pad MIDI In": on_off(self.pad_in),
            "Pad MIDI Out": match self.pad_out {
                PadMidiOut::Never => "Never",
                PadMidiOut::Always => "Always",
                PadMidiOut::Empty => "Empty",
            },
            "MIDI Sync In": self.sync_in.name(),
            "MIDI Sync Out": self.sync_out.name(),
            "MIDI Thru": on_off(self.thru),
            "Receive Program Change": match self.program_change {
                ProgramChange::Off => "Off",
                ProgramChange::Sequence => "Sequence",
            },
        })
    }

    /// Reads what `to_json` wrote; a missing or unknown value keeps its default.
    pub fn from_json(v: &Value) -> MidiSettings {
        let mut s = MidiSettings::default();
        let Some(m) = v.as_object() else {
            return s;
        };
        let get = |k: &str| m.get(k).and_then(Value::as_str);
        let channel = |t: &str| {
            t.parse::<u8>()
                .ok()
                .filter(|c| (1..=16).contains(c))
                .map(|c| c - 1)
        };
        let switch = |t: &str| match t {
            "On" => Some(true),
            "Off" => Some(false),
            _ => None,
        };
        if let Some(p) = get("MIDI Port") {
            s.port = match p {
                "USB" => MidiPort::Usb,
                "External" => MidiPort::External,
                _ => s.port,
            };
        }
        if let Some(c) = get("MIDI In Channel") {
            s.in_channel = if c == "All" {
                Channel::Omni
            } else {
                channel(c).map_or(s.in_channel, Channel::Only)
            };
        }
        if let Some(c) = get("MIDI Out Channel").and_then(channel) {
            s.out_channel = c;
        }
        if let Some(v) = get("Pad MIDI In").and_then(switch) {
            s.pad_in = v;
        }
        s.pad_out = match get("Pad MIDI Out") {
            Some("Always") => PadMidiOut::Always,
            Some("Empty") => PadMidiOut::Empty,
            Some("Never") => PadMidiOut::Never,
            _ => s.pad_out,
        };
        if let Some(m) = get("MIDI Sync In").and_then(SyncMode::from_name) {
            s.sync_in = m;
        }
        if let Some(m) = get("MIDI Sync Out").and_then(SyncMode::from_name) {
            s.sync_out = m;
        }
        if let Some(v) = get("MIDI Thru").and_then(switch) {
            s.thru = v;
        }
        s.program_change = match get("Receive Program Change") {
            Some("Sequence") => ProgramChange::Sequence,
            Some("Off") => ProgramChange::Off,
            _ => s.program_change,
        };
        s
    }

    /// Settings under `key` in an object (the app's settings file), or the defaults.
    pub fn from_settings(settings: &Map<String, Value>, key: &str) -> MidiSettings {
        settings
            .get(key)
            .map_or_else(MidiSettings::default, MidiSettings::from_json)
    }
}
