use std::fmt;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde_json::Value;

use crate::wav::{Sample, WavError, read_wav};

pub const PADS: usize = 16;

#[derive(Debug, Clone, PartialEq)]
pub struct PadParams {
    pub sample: Option<usize>,
    pub start: f32,
    pub end: f32,
    pub reverse: bool,
    pub volume_db: f32,
    /// -50 (left) to 50 (right).
    pub pan: f32,
    pub semi: f32,
    /// Cents.
    pub fine: f32,
}

impl Default for PadParams {
    fn default() -> Self {
        Self {
            sample: None,
            start: 0.0,
            end: 1.0,
            reverse: false,
            volume_db: 0.0,
            pan: 0.0,
            semi: 0.0,
            fine: 0.0,
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct Kit {
    pub name: String,
    pub samples: Vec<Arc<Sample>>,
    pub sample_names: Vec<String>,
    pub pads: [PadParams; PADS],
}

#[derive(Debug)]
pub enum KitError {
    Io(PathBuf, std::io::Error),
    Json(serde_json::Error),
    Wav(String, WavError),
    Empty(PathBuf),
}

impl fmt::Display for KitError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            KitError::Io(p, e) => write!(f, "{}: {e}", p.display()),
            KitError::Json(e) => write!(f, "project.json: {e}"),
            KitError::Wav(name, e) => write!(f, "{name}: {e}"),
            KitError::Empty(p) => write!(f, "{}: no project.json and no .wav files", p.display()),
        }
    }
}

impl std::error::Error for KitError {}

impl Kit {
    pub fn sample_name(&self, pad: usize) -> Option<&str> {
        let idx = self.pads.get(pad)?.sample?;
        self.sample_names.get(idx).map(String::as_str)
    }

    /// Reads bank A of a term-mpc project. `load` receives each library path as written in the file.
    pub fn from_project_json(
        json: &str,
        mut load: impl FnMut(&str) -> std::io::Result<Vec<u8>>,
    ) -> Result<Kit, KitError> {
        let doc: Value = serde_json::from_str(json).map_err(KitError::Json)?;
        let mut kit = Kit {
            name: doc["name"].as_str().unwrap_or("").to_string(),
            ..Kit::default()
        };
        let library = doc["library"].as_array().cloned().unwrap_or_default();
        let mut ids: Vec<String> = Vec::new();
        let empty = Vec::new();
        let pads = doc["pads"].as_array().unwrap_or(&empty);
        for (i, pad) in pads.iter().take(PADS).enumerate() {
            let mut p = pad_params(pad);
            if let Some(id) = pad["sample"].as_str() {
                let idx = match ids.iter().position(|x| x == id) {
                    Some(idx) => idx,
                    None => {
                        let path = library
                            .iter()
                            .find(|e| e["id"].as_str() == Some(id))
                            .and_then(|e| e["path"].as_str())
                            .map(str::to_string)
                            .unwrap_or_else(|| format!("{id}.wav"));
                        let bytes =
                            load(&path).map_err(|e| KitError::Io(PathBuf::from(&path), e))?;
                        let sample = read_wav(Cursor::new(bytes))
                            .map_err(|e| KitError::Wav(path.clone(), e))?;
                        kit.samples.push(Arc::new(sample));
                        kit.sample_names.push(id.to_string());
                        ids.push(id.to_string());
                        ids.len() - 1
                    }
                };
                p.sample = Some(idx);
            }
            kit.pads[i] = p;
        }
        Ok(kit)
    }

    /// WAVs in name order on pads 1-16.
    pub fn from_wavs(name: &str, files: Vec<(String, Vec<u8>)>) -> Result<Kit, KitError> {
        let mut kit = Kit {
            name: name.to_string(),
            ..Kit::default()
        };
        let mut files = files;
        files.sort_by(|a, b| a.0.cmp(&b.0));
        for (i, (fname, bytes)) in files.into_iter().take(PADS).enumerate() {
            let sample =
                read_wav(Cursor::new(bytes)).map_err(|e| KitError::Wav(fname.clone(), e))?;
            kit.samples.push(Arc::new(sample));
            kit.sample_names.push(
                fname
                    .trim_end_matches(".wav")
                    .trim_end_matches(".WAV")
                    .to_string(),
            );
            kit.pads[i].sample = Some(i);
        }
        Ok(kit)
    }

    /// A folder holding a term-mpc `project.json`, or else a folder of `.wav` files.
    pub fn load_dir(dir: &Path) -> Result<Kit, KitError> {
        let project = dir.join("project.json");
        if project.is_file() {
            let json =
                std::fs::read_to_string(&project).map_err(|e| KitError::Io(project.clone(), e))?;
            return Kit::from_project_json(&json, |p| read_library_file(dir, p));
        }
        let entries = std::fs::read_dir(dir).map_err(|e| KitError::Io(dir.to_path_buf(), e))?;
        let mut files = Vec::new();
        for entry in entries.flatten() {
            let path = entry.path();
            let is_wav = path
                .extension()
                .is_some_and(|x| x.eq_ignore_ascii_case("wav"));
            if is_wav && path.is_file() {
                let bytes = std::fs::read(&path).map_err(|e| KitError::Io(path.clone(), e))?;
                files.push((entry.file_name().to_string_lossy().into_owned(), bytes));
            }
        }
        if files.is_empty() {
            return Err(KitError::Empty(dir.to_path_buf()));
        }
        let name = dir
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        Kit::from_wavs(&name, files)
    }
}

/// Tries the path as given (relative to the kit folder), then its file name in `samples/` and in the folder.
fn read_library_file(dir: &Path, path: &str) -> std::io::Result<Vec<u8>> {
    let given = Path::new(path);
    let mut candidates = vec![if given.is_absolute() {
        given.to_path_buf()
    } else {
        dir.join(given)
    }];
    if let Some(base) = given.file_name() {
        candidates.push(dir.join("samples").join(base));
        candidates.push(dir.join(base));
    }
    let mut last = std::io::Error::new(std::io::ErrorKind::NotFound, "not found");
    for c in candidates {
        match std::fs::read(&c) {
            Ok(b) => return Ok(b),
            Err(e) => last = e,
        }
    }
    Err(last)
}

fn pad_params(v: &Value) -> PadParams {
    let d = PadParams::default();
    let num = |k: &str, def: f32| v[k].as_f64().map(|x| x as f32).unwrap_or(def);
    let volume_db = match &v["volumeDb"] {
        Value::String(s) if s == "-inf" => f32::NEG_INFINITY,
        other => other.as_f64().map(|x| x as f32).unwrap_or(d.volume_db),
    };
    PadParams {
        sample: None,
        start: num("start", d.start).clamp(0.0, 1.0),
        end: num("end", d.end).clamp(0.0, 1.0),
        reverse: v["reverse"].as_bool().unwrap_or(d.reverse),
        volume_db,
        pan: num("pan", d.pan).clamp(-50.0, 50.0),
        semi: num("semi", d.semi),
        fine: num("fine", d.fine),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tiny_wav() -> Vec<u8> {
        let spec = hound::WavSpec {
            channels: 1,
            sample_rate: 44_100,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        };
        let mut cur = Cursor::new(Vec::new());
        {
            let mut w = hound::WavWriter::new(&mut cur, spec).unwrap();
            w.write_sample(1000i16).unwrap();
            w.finalize().unwrap();
        }
        cur.into_inner()
    }

    #[test]
    fn reads_term_mpc_pad_fields_and_shares_samples() {
        let json = r#"{"version":3,"name":"K","pads":[
            {"sample":"kick"},
            {"sample":"kick","semi":-5,"pan":30,"end":0.35,"reverse":true,"volumeDb":"-inf"},
            {"sample":null}],
            "library":[{"id":"kick","path":"samples/kick.wav"}]}"#;
        let mut asked = Vec::new();
        let kit = Kit::from_project_json(json, |p| {
            asked.push(p.to_string());
            Ok(tiny_wav())
        })
        .unwrap();
        assert_eq!(asked, vec!["samples/kick.wav"]);
        assert_eq!(kit.name, "K");
        assert_eq!(kit.samples.len(), 1);
        assert_eq!(kit.pads[0].sample, Some(0));
        let p = &kit.pads[1];
        assert_eq!(
            (p.sample, p.semi, p.pan, p.end, p.reverse),
            (Some(0), -5.0, 30.0, 0.35, true)
        );
        assert_eq!(p.volume_db, f32::NEG_INFINITY);
        assert_eq!(kit.pads[2].sample, None);
        assert_eq!(kit.sample_name(1), Some("kick"));
    }

    #[test]
    fn missing_library_file_is_an_error() {
        let json = r#"{"pads":[{"sample":"x"}],"library":[]}"#;
        let err =
            Kit::from_project_json(json, |_| Err(std::io::ErrorKind::NotFound.into())).unwrap_err();
        assert!(err.to_string().contains("x.wav"), "{err}");
    }

    #[test]
    fn plain_wavs_go_on_pads_in_name_order() {
        let files = vec![
            ("b.wav".to_string(), tiny_wav()),
            ("a.wav".to_string(), tiny_wav()),
        ];
        let kit = Kit::from_wavs("dir", files).unwrap();
        assert_eq!(kit.sample_name(0), Some("a"));
        assert_eq!(kit.sample_name(1), Some("b"));
        assert_eq!(kit.pads[2].sample, None);
    }
}
