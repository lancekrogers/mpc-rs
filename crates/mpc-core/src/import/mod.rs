//! Importing audio files onto pads: WAV, AIFF/AIFF-C, FLAC, Ogg Vorbis and MP3, decoded to
//! stereo float, checked against the device's import limits and stored in the project's
//! `samples/` folder so the project stays portable and term-mpc can open it.
//!
//! A WAV term-mpc plays without ffmpeg (44.1 kHz, PCM 8-32 bit or 32-bit float) is copied
//! byte for byte; anything else is converted to 44.1 kHz with [`SincResampler`] and stored
//! as a 24-bit stereo WAV, as term-mpc does with what it imports.

mod aiff;
mod decode;
mod sinc;
#[cfg(test)]
mod tests;

use std::fmt;
use std::fs::{self, File};
use std::io::{self, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use crate::limits::{IMPORT_BITS, IMPORT_RATES, MAX_SAMPLE_SECONDS};
use crate::project::{self, Project};
use crate::sample_file::encode_wav24;
use crate::take::{TAKE_RATE, assign_sample, unique_path};
use crate::wav::{Sample, read_wav};

pub use sinc::{SincResampler, convert_sinc};

/// File extensions the browser should offer, lower case, without the dot.
pub const EXTENSIONS: [&str; 6] = ["wav", "aif", "aiff", "flac", "ogg", "mp3"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Wav,
    Aiff,
    Flac,
    OggVorbis,
    Mp3,
}

impl Format {
    pub fn name(self) -> &'static str {
        match self {
            Format::Wav => "WAV",
            Format::Aiff => "AIFF",
            Format::Flac => "FLAC",
            Format::OggVorbis => "Ogg Vorbis",
            Format::Mp3 => "MP3",
        }
    }
}

/// What the file holds before conversion.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SourceInfo {
    pub format: Format,
    pub rate: u32,
    pub channels: u16,
    /// PCM bit depth; None for lossy formats.
    pub bits: Option<u16>,
    pub float: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ImportOptions {
    /// Longer files are refused.
    pub max_seconds: f64,
    /// Refuse what the guide does not list: rates other than 44.1, 48 or 96 kHz, and
    /// lossless files that are not 16 or 24-bit integer PCM.
    pub guide_formats_only: bool,
}

impl Default for ImportOptions {
    fn default() -> Self {
        Self {
            max_seconds: MAX_SAMPLE_SECONDS,
            guide_formats_only: true,
        }
    }
}

#[derive(Debug)]
pub enum ImportError {
    Io(io::Error),
    UnknownFormat,
    Decode(Format, String),
    TooLong { seconds: f64, max_seconds: f64 },
    OutsideGuide(String),
    Empty,
}

impl fmt::Display for ImportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ImportError::Io(e) => write!(f, "{e}"),
            ImportError::UnknownFormat => {
                write!(f, "not a WAV, AIFF, FLAC, Ogg Vorbis or MP3 file")
            }
            ImportError::Decode(fmt_, e) => write!(f, "{}: {e}", fmt_.name()),
            ImportError::TooLong {
                seconds,
                max_seconds,
            } => write!(
                f,
                "{:.0} s is longer than the {:.0} minute limit",
                seconds,
                max_seconds / 60.0
            ),
            ImportError::OutsideGuide(what) => write!(f, "{what} is not an import format"),
            ImportError::Empty => write!(f, "no audio in the file"),
        }
    }
}

impl std::error::Error for ImportError {}

impl From<io::Error> for ImportError {
    fn from(e: io::Error) -> Self {
        ImportError::Io(e)
    }
}

impl From<project::ProjectError> for ImportError {
    fn from(e: project::ProjectError) -> Self {
        ImportError::Io(io::Error::other(e.to_string()))
    }
}

/// The format from the first bytes of a file (at least 12; more helps MP3 detection).
pub fn sniff(head: &[u8]) -> Option<Format> {
    let tag = |at: usize, t: &[u8]| head.get(at..at + t.len()) == Some(t);
    if tag(0, b"RIFF") && tag(8, b"WAVE") || tag(0, b"RF64") && tag(8, b"WAVE") {
        Some(Format::Wav)
    } else if tag(0, b"FORM") && (tag(8, b"AIFF") || tag(8, b"AIFC")) {
        Some(Format::Aiff)
    } else if tag(0, b"fLaC") {
        Some(Format::Flac)
    } else if tag(0, b"OggS") {
        Some(Format::OggVorbis)
    } else if tag(0, b"ID3") || nanomp3::detect(head) {
        Some(Format::Mp3)
    } else {
        None
    }
}

pub fn is_audio_file(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| EXTENSIONS.iter().any(|x| x.eq_ignore_ascii_case(e)))
}

/// Refuses what the guide's import specification does not list.
pub fn check_guide(info: &SourceInfo) -> Result<(), ImportError> {
    if !IMPORT_RATES.contains(&info.rate) {
        return Err(ImportError::OutsideGuide(format!("{} Hz", info.rate)));
    }
    if let Some(bits) = info.bits
        && (info.float || !IMPORT_BITS.contains(&bits))
    {
        let kind = if info.float { "float" } else { "integer" };
        return Err(ImportError::OutsideGuide(format!("{bits}-bit {kind}")));
    }
    Ok(())
}

/// term-mpc plays a WAV directly (without ffmpeg) only at 44.1 kHz, in PCM 8, 16, 24 or
/// 32-bit, or 32-bit float.
pub fn term_mpc_plays_directly(info: &SourceInfo) -> bool {
    info.format == Format::Wav
        && info.rate == TAKE_RATE
        && match (info.float, info.bits) {
            (true, Some(32)) => true,
            (false, Some(b)) => [8, 16, 24, 32].contains(&b),
            _ => false,
        }
}

/// Decodes any supported file into stereo float at its own rate.
pub fn decode<R: Read + Seek>(
    mut r: R,
    opts: &ImportOptions,
) -> Result<(SourceInfo, Sample), ImportError> {
    let mut head = vec![0u8; 16 * 1024];
    let mut got = 0;
    while got < head.len() {
        match r.read(&mut head[got..])? {
            0 => break,
            n => got += n,
        }
    }
    head.truncate(got);
    let format = sniff(&head).ok_or(ImportError::UnknownFormat)?;
    r.seek(SeekFrom::Start(0))?;
    let max = opts.max_seconds;
    let (info, sample) = match format {
        Format::Wav => decode::wav(r, max)?,
        Format::Aiff => decode::aiff(r, max)?,
        Format::Flac => decode::flac(io::BufReader::new(r), max)?,
        Format::OggVorbis => decode::ogg(io::BufReader::new(r), max)?,
        Format::Mp3 => decode::mp3(r, max)?,
    };
    if opts.guide_formats_only {
        check_guide(&info)?;
    }
    Ok((info, sample))
}

pub fn decode_file(path: &Path, opts: &ImportOptions) -> Result<(SourceInfo, Sample), ImportError> {
    decode(File::open(path)?, opts)
}

/// The sample at the engine's file rate (44.1 kHz), band-limited.
pub fn to_take_rate(sample: &Sample) -> Sample {
    let (l, r) = convert_sinc(&sample.l, &sample.r, sample.rate, TAKE_RATE);
    Sample {
        rate: TAKE_RATE,
        l,
        r,
    }
}

#[derive(Debug, Clone)]
pub struct Imported {
    pub path: PathBuf,
    /// As written in the library: `./samples/<file>`, or `./samples/<folder>/<file>`.
    pub library_path: String,
    pub id: String,
    /// What the pad plays: the stored file, read back.
    pub sample: Sample,
    pub source: SourceInfo,
    /// The file was copied unchanged (else converted to a 24-bit 44.1 kHz WAV).
    pub copied: bool,
}

/// Decodes `src`, stores it in `<project_dir>/samples/` under the source's name (never
/// over another file) and assigns it to `pad` in `project`. The caller saves the project
/// and puts `sample` on the kit (`take::place_on_kit`).
pub fn import_file(
    project_dir: &Path,
    project: &mut Project,
    pad: usize,
    src: &Path,
    opts: &ImportOptions,
) -> Result<Imported, ImportError> {
    import_file_into(project_dir, "samples", project, pad, src, opts)
}

/// As [`import_file`], into `folder` (relative to the project, `samples` or below it).
pub fn import_file_into(
    project_dir: &Path,
    folder: &str,
    project: &mut Project,
    pad: usize,
    src: &Path,
    opts: &ImportOptions,
) -> Result<Imported, ImportError> {
    let (info, decoded) = decode_file(src, opts)?;
    let dir = project_dir.join(folder);
    fs::create_dir_all(&dir)?;
    let stem = src
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let path = unique_path(&dir, &stem);
    let copied = term_mpc_plays_directly(&info);
    if copied {
        let bytes = fs::read(src)?;
        project::write_atomic(&path, &bytes)?;
    } else {
        let s = to_take_rate(&decoded);
        project::write_atomic(&path, &encode_wav24(TAKE_RATE, &s.l, &s.r))?;
    }
    let sample = read_wav(io::BufReader::new(File::open(&path)?))
        .map_err(|e| ImportError::Decode(Format::Wav, e.to_string()))?;
    let file = path.file_name().unwrap_or_default().to_string_lossy();
    let library_path = format!("./{folder}/{file}");
    let id = assign_sample(project, pad, &library_path);
    Ok(Imported {
        path,
        library_path,
        id,
        sample,
        source: info,
        copied,
    })
}
