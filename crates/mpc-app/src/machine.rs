//! Settings that belong to this computer, not to a project: the input, its channels and
//! REC GAIN, monitoring, the threshold, touch calibrations, takeover modes, MIDI ports and
//! MIDI Config, the coach line, big lists, sample preview, touch velocity and the last project
//! open. Kept in one JSON file in the
//! user's config folder, written atomically.
//!
//! The ones term-mpc also reads from a project are written into the project too, so a
//! project carries them elsewhere. On open the file wins over the project for every key it
//! holds; a key it does not hold yet is taken from the project.

use std::path::{Path, PathBuf};

use mpc_core::project::{Project, write_atomic};
use serde_json::{Map, Value};

pub const MONITOR: &str = "monitor";
pub const THRESHOLD: &str = "thresholdDb";
pub const MIDI_IN: &str = "midiIn";
pub const MIDI_OUT: &str = "midiOut";
pub const LAST_PROJECT: &str = "lastProject";
pub const COACH: &str = "coach";
/// Unset follows the screen (on with touch).
pub const BIG_LISTS: &str = "bigLists";
pub const PREVIEW: &str = "samplePreview";
pub const TOUCH_VELOCITY: &str = "touchVelocity";

/// Where a key that is also kept in a project lives there.
#[derive(Clone, Copy)]
enum Place {
    /// `app.<key>`.
    App(&'static str),
    /// `<object>.<key>` at the top level, beside term-mpc's own keys.
    Rest(&'static str, Option<&'static str>),
}

const IN_PROJECT: [(&str, Place); 7] = [
    ("inputId", Place::App(crate::capture::INPUT_ID_KEY)),
    ("inputLabel", Place::Rest("record", Some("source"))),
    ("inputChannels", Place::Rest("record", Some("channels"))),
    ("recGainDb", Place::App(crate::capture::REC_GAIN_KEY)),
    ("touch", Place::App(crate::touch::saved::KEY)),
    ("takeover", Place::Rest("takeover", None)),
    ("midi", Place::App(crate::midi_link::SETTINGS_KEY)),
];

fn get(p: &Project, place: Place) -> Option<Value> {
    match place {
        Place::App(k) => p.app.as_ref()?.get(k).cloned(),
        Place::Rest(o, None) => p.rest.get(o).cloned(),
        Place::Rest(o, Some(k)) => p.rest.get(o)?.get(k).cloned(),
    }
}

fn put(p: &mut Project, place: Place, v: Value) {
    match place {
        Place::App(k) => {
            p.app
                .get_or_insert_with(Default::default)
                .insert(k.into(), v);
        }
        Place::Rest(o, None) => {
            p.rest.insert(o.into(), v);
        }
        Place::Rest(o, Some(k)) => {
            let obj = p.rest.entry(o).or_insert_with(|| Value::Object(Map::new()));
            if !obj.is_object() {
                *obj = Value::Object(Map::new());
            }
            if let Some(m) = obj.as_object_mut() {
                m.insert(k.into(), v);
            }
        }
    }
}

#[derive(Debug, Default)]
pub struct Machine {
    /// The settings file; None writes nothing.
    file: Option<PathBuf>,
    values: Map<String, Value>,
    /// What the file holds now.
    written: Map<String, Value>,
    /// The open project is the one a plain launch reopens.
    pub tracks_project: bool,
    /// A problem reading or writing the file, for the status line.
    pub note: Option<String>,
}

impl Machine {
    /// Reads `file` (missing is empty). `writable` false never writes it.
    pub fn load(file: &Path, writable: bool) -> Machine {
        let mut m = Machine {
            file: writable.then(|| file.to_path_buf()),
            ..Machine::default()
        };
        match std::fs::read(file) {
            Ok(bytes) => match serde_json::from_slice::<Value>(&bytes) {
                Ok(Value::Object(o)) => {
                    m.values = o.clone();
                    m.written = o;
                }
                _ => {
                    m.note = Some(format!(
                        "settings file unreadable, starting from defaults: {}",
                        file.display()
                    ));
                    if writable {
                        let _ = std::fs::rename(file, file.with_extension("json.bad"));
                    }
                }
            },
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => {
                m.note = Some(format!("settings not read: {e}"));
                m.file = None;
            }
        }
        m
    }

    pub fn get(&self, key: &str) -> Option<&Value> {
        self.values.get(key)
    }

    pub fn set(&mut self, key: &str, value: Option<Value>) {
        match value {
            Some(v) => {
                self.values.insert(key.into(), v);
            }
            None => {
                self.values.remove(key);
            }
        }
    }

    pub fn str(&self, key: &str) -> Option<&str> {
        self.get(key).and_then(Value::as_str)
    }

    /// The machine's values into `p`, over what the project had.
    pub fn apply(&self, p: &mut Project) {
        for (key, place) in IN_PROJECT {
            if let Some(v) = self.values.get(key) {
                put(p, place, v.clone());
            }
        }
    }

    /// The project's copies of the machine's keys, as they are now, into the machine.
    pub fn adopt(&mut self, p: &Project) {
        for (key, place) in IN_PROJECT {
            self.set(key, get(p, place));
        }
    }

    /// Will write when something changed.
    pub fn writes(&self) -> bool {
        self.file.is_some()
    }

    /// Writes the file if a value changed since it was last written.
    pub fn sync(&mut self) -> Result<(), String> {
        let Some(file) = &self.file else {
            return Ok(());
        };
        if self.values == self.written {
            return Ok(());
        }
        let text = serde_json::to_string_pretty(&Value::Object(self.values.clone()))
            .map_err(|e| e.to_string())?;
        write_atomic(file, format!("{text}\n").as_bytes()).map_err(|e| e.to_string())?;
        self.written = self.values.clone();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn scratch(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("mpc-rs-machine-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn the_file_wins_and_fills_from_the_project_where_it_has_nothing() {
        let dir = scratch("wins");
        let file = dir.join("settings.json");
        let mut m = Machine::load(&file, true);
        m.set("inputId", Some(json!("usb:2")));
        m.sync().unwrap();
        let mut p = Project::new("x");
        p.app = Some(Map::from_iter([
            ("inputId".to_string(), json!("hw:0")),
            ("recGainDb".to_string(), json!(3.0)),
        ]));
        let mut again = Machine::load(&file, true);
        again.apply(&mut p);
        again.adopt(&p);
        assert_eq!(p.app.as_ref().unwrap()["inputId"], "usb:2");
        assert_eq!(again.get("recGainDb"), Some(&json!(3.0)));
        again.sync().unwrap();
        let on_disk: Value = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
        assert_eq!(on_disk["inputId"], "usb:2");
        assert_eq!(on_disk["recGainDb"], 3.0);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_read_only_machine_writes_nothing_and_a_bad_file_is_set_aside() {
        let dir = scratch("ro");
        let file = dir.join("settings.json");
        let mut m = Machine::load(&file, false);
        m.set(MONITOR, Some(json!("on")));
        m.sync().unwrap();
        assert!(!dir.exists());
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(&file, "{oops").unwrap();
        let bad = Machine::load(&file, true);
        assert!(bad.note.as_deref().unwrap().contains("unreadable"));
        assert!(dir.join("settings.json.bad").is_file());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
