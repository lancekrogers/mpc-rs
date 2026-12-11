use std::fmt;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::pad::PadParams;
use crate::project::{self, Project, ProjectError};
use crate::wav::{Sample, WavError, read_wav};

/// Pads in a bank, and on the grid.
pub const PADS: usize = 16;
pub const BANKS: usize = 8;
pub const PAD_COUNT: usize = PADS * BANKS;

#[derive(Debug, Clone)]
pub struct Kit {
    pub name: String,
    pub samples: Vec<Arc<Sample>>,
    pub sample_names: Vec<String>,
    /// All eight banks.
    pub pads: Vec<PadParams>,
    pub bpm: f64,
    /// Kit volume in dB.
    pub volume_db: f64,
    /// Library samples that could not be loaded: (id, reason). Their pads stay silent.
    pub missing: Vec<(String, String)>,
}

impl Default for Kit {
    fn default() -> Self {
        Self {
            name: String::new(),
            samples: Vec::new(),
            sample_names: Vec::new(),
            pads: vec![PadParams::default(); PAD_COUNT],
            bpm: 120.0,
            volume_db: 0.0,
            missing: Vec::new(),
        }
    }
}

#[derive(Debug)]
pub enum KitError {
    Io(PathBuf, std::io::Error),
    Project(ProjectError),
    Wav(String, WavError),
    Empty(PathBuf),
}

impl fmt::Display for KitError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            KitError::Io(p, e) => write!(f, "{}: {e}", p.display()),
            KitError::Project(e) => write!(f, "{e}"),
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

    /// Reads a term-mpc project. `load` receives each library path as written in the file.
    pub fn from_project_json(
        json: &str,
        load: impl FnMut(&str) -> std::io::Result<Vec<u8>>,
    ) -> Result<Kit, KitError> {
        let p = Project::from_json(json).map_err(KitError::Project)?;
        Ok(Kit::from_project(&p, load))
    }

    /// The project's pads with their samples. A sample that cannot be read is listed in
    /// `missing` and its pads stay silent.
    pub fn from_project(
        p: &Project,
        mut load: impl FnMut(&str) -> std::io::Result<Vec<u8>>,
    ) -> Kit {
        let mut kit = Kit {
            name: p.name.clone(),
            bpm: p.bpm,
            volume_db: p.kit_volume_db,
            ..Kit::default()
        };
        let mut tried: Vec<(String, Option<usize>)> = Vec::new();
        for (i, pad) in p.pads.iter().enumerate().take(PAD_COUNT) {
            let mut params = pad.params.clone();
            params.sample = None;
            if let Some(id) = &pad.sample {
                let idx = match tried.iter().find(|(t, _)| t == id) {
                    Some((_, idx)) => *idx,
                    None => {
                        let path = p.library_path(id).unwrap_or_default().to_string();
                        let loaded = load(&path)
                            .map_err(|e| e.to_string())
                            .and_then(|b| read_wav(Cursor::new(b)).map_err(|e| e.to_string()));
                        let idx = match loaded {
                            Ok(sample) => {
                                kit.samples.push(Arc::new(sample));
                                kit.sample_names.push(id.clone());
                                Some(kit.samples.len() - 1)
                            }
                            Err(e) => {
                                kit.missing.push((id.clone(), format!("{path}: {e}")));
                                None
                            }
                        };
                        tried.push((id.clone(), idx));
                        idx
                    }
                };
                params.sample = idx;
            }
            kit.pads[i] = params;
        }
        kit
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
        if dir.join(project::PROJECT_FILE).is_file() {
            let p = project::load(dir).map_err(KitError::Project)?;
            return Ok(Kit::from_project(&p, |path| read_library_file(dir, path)));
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

/// Reads a library file from the first place it is found (see `project::library_candidates`).
pub fn read_library_file(dir: &Path, path: &str) -> std::io::Result<Vec<u8>> {
    let mut last = std::io::Error::new(std::io::ErrorKind::NotFound, "not found");
    for c in project::library_candidates(dir, path) {
        match std::fs::read(&c) {
            Ok(b) => return Ok(b),
            Err(e) => last = e,
        }
    }
    Err(last)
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
        let json = r#"{"version":3,"name":"K","bpm":90,"kitVolumeDb":-3,"pads":[
            {"sample":"kick"},
            {"sample":"kick","semi":-5,"pan":30,"end":0.35,"reverse":true,"volumeDb":"-inf"},
            {"sample":null,"filterType":"hpf4","noteOn":true,"muteGroup":2}],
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
        assert_eq!(p.volume_db, f64::NEG_INFINITY);
        assert_eq!(kit.pads[2].sample, None);
        assert_eq!(kit.pads[2].filter_type, crate::FilterType::Hpf4);
        assert!(kit.pads[2].note_on);
        assert_eq!(kit.pads[2].mute_group, 2);
        assert_eq!((kit.bpm, kit.volume_db), (90.0, -3.0));
        assert_eq!(kit.sample_name(1), Some("kick"));
    }

    #[test]
    fn a_missing_sample_leaves_its_pads_silent_and_is_named() {
        let json = r#"{"version":3,"pads":[{"sample":"x"},{"sample":"x"},{"sample":"gone"}],
            "library":[{"id":"x","path":"samples/x.wav"}]}"#;
        let mut asked = 0;
        let kit = Kit::from_project_json(json, |_| {
            asked += 1;
            Err(std::io::ErrorKind::NotFound.into())
        })
        .unwrap();
        assert_eq!(asked, 1);
        assert_eq!(kit.pads[0].sample, None);
        assert_eq!(
            kit.pads[2].sample, None,
            "an id not in the library is no sample"
        );
        assert_eq!(kit.missing.len(), 1);
        assert!(
            kit.missing[0].1.contains("samples/x.wav"),
            "{:?}",
            kit.missing
        );
        assert!(Kit::from_project_json("[1]", |_| Ok(Vec::new())).is_err());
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
