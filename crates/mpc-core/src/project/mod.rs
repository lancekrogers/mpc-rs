//! term-mpc's project file (version 3): read, validated as term-mpc validates it, and written
//! back in its shape. What the core does not use is kept as read.

mod migrate;
mod read;
mod write;

use std::fmt;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::kit::PAD_COUNT;
use crate::pad::PadParams;
use crate::timing::{Division, ticks_per_bar};

pub use migrate::library_id;
pub use write::js_number;

pub type Map = serde_json::Map<String, Value>;

pub const SEQUENCE_COUNT: usize = 128;
/// Bars a sequence can be set to by hand; song export can make longer ones.
pub const MAX_BARS: u32 = 128;
pub const MAX_SEQUENCE_BARS: u32 = 2048;
pub const PROJECT_FILE: &str = "project.json";
/// term-mpc's marker for a project open in a running term-mpc.
pub const LOCK_FILE: &str = ".term-mpc.lock";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BpmMode {
    Seq,
    #[default]
    Gbl,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Metronome {
    #[default]
    Off,
    On,
    Record,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ChopType {
    #[default]
    Threshold,
    Regions4,
    Regions8,
    Regions16,
    Manual,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AutoParam {
    Volume,
    Pan,
    Semi,
    Fine,
    AmpAttack,
    AmpDecay,
    FenvAttack,
    FenvDecay,
    FenvDepth,
    VelSens,
    Offset,
    Cutoff,
    Reso,
    /// The pad's mute: 1 muted, 0 not. Recorded from MUTE taps while recording.
    Mute,
}

impl AutoParam {
    pub const ALL: [AutoParam; 14] = [
        AutoParam::Volume,
        AutoParam::Pan,
        AutoParam::Semi,
        AutoParam::Fine,
        AutoParam::AmpAttack,
        AutoParam::AmpDecay,
        AutoParam::FenvAttack,
        AutoParam::FenvDecay,
        AutoParam::FenvDepth,
        AutoParam::VelSens,
        AutoParam::Offset,
        AutoParam::Cutoff,
        AutoParam::Reso,
        AutoParam::Mute,
    ];

    pub fn name(self) -> &'static str {
        match self {
            AutoParam::Volume => "volume",
            AutoParam::Pan => "pan",
            AutoParam::Semi => "semi",
            AutoParam::Fine => "fine",
            AutoParam::AmpAttack => "ampAttack",
            AutoParam::AmpDecay => "ampDecay",
            AutoParam::FenvAttack => "fenvAttack",
            AutoParam::FenvDecay => "fenvDecay",
            AutoParam::FenvDepth => "fenvDepth",
            AutoParam::VelSens => "velSens",
            AutoParam::Offset => "offset",
            AutoParam::Cutoff => "cutoff",
            AutoParam::Reso => "reso",
            AutoParam::Mute => "mute",
        }
    }

    pub fn from_name(s: &str) -> Option<AutoParam> {
        AutoParam::ALL.into_iter().find(|p| p.name() == s)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Chop {
    pub on: bool,
    pub kind: ChopType,
    pub threshold: f64,
    /// Slice starts as fractions of the pad's window, ascending, the first 0.
    pub points: Vec<f64>,
    pub extra: Map,
}

impl Default for Chop {
    fn default() -> Self {
        Chop {
            on: false,
            kind: ChopType::Threshold,
            threshold: 50.0,
            points: vec![0.0],
            extra: Map::new(),
        }
    }
}

/// A project pad: its sample by library id, the Sample Mode parameters and the chop.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Pad {
    pub sample: Option<String>,
    /// `params.sample` is unused here; the kit fills it.
    pub params: PadParams,
    pub chop: Chop,
    pub extra: Map,
}

#[derive(Debug, Clone, PartialEq)]
pub struct NoteEvent {
    pub tick: u32,
    pub pad: u8,
    pub vel: u8,
    pub dur: u32,
    pub slice: Option<u8>,
    pub extra: Option<Box<Map>>,
}

impl NoteEvent {
    pub fn new(tick: u32, pad: u8, vel: u8, dur: u32) -> Self {
        NoteEvent {
            tick,
            pad,
            vel,
            dur,
            slice: None,
            extra: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AutoEvent {
    pub tick: u32,
    pub pad: u8,
    pub param: AutoParam,
    pub value: f64,
    pub extra: Option<Box<Map>>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Sequence {
    pub bars: u32,
    pub bpm: f64,
    /// Sorted by tick; equal ticks keep the order they were added in.
    pub events: Vec<NoteEvent>,
    pub automation: Vec<AutoEvent>,
    pub extra: Map,
}

impl Default for Sequence {
    fn default() -> Self {
        Sequence {
            bars: 2,
            bpm: 120.0,
            events: Vec::new(),
            automation: Vec::new(),
            extra: Map::new(),
        }
    }
}

impl Sequence {
    /// A sequence as term-mpc validates one it is sent (`validSequence`).
    pub fn from_json(v: &serde_json::Value, time_sig: [u32; 2]) -> Sequence {
        read::sequence(v, time_sig)
    }

    pub fn ticks(&self, time_sig: [u32; 2]) -> u32 {
        self.bars.max(1) * ticks_per_bar(time_sig)
    }

    /// Inserts after any event on the same tick.
    pub fn insert(&mut self, ev: NoteEvent) {
        let at = self.events.partition_point(|e| e.tick <= ev.tick);
        self.events.insert(at, ev);
    }
}

/// A library entry as read: `id` and `path` plus any other keys, kept in their order.
#[derive(Debug, Clone, PartialEq)]
pub struct LibraryEntry {
    raw: Map,
}

impl LibraryEntry {
    pub fn new(id: &str, path: &str) -> Self {
        let mut raw = Map::new();
        raw.insert("id".into(), id.into());
        raw.insert("path".into(), path.into());
        LibraryEntry { raw }
    }

    /// An object with a non-empty string `id` and a string `path`, as term-mpc accepts.
    pub(crate) fn from_raw(raw: &Map) -> Option<Self> {
        raw.get("id")?.as_str().filter(|s| !s.is_empty())?;
        raw.get("path")?.as_str()?;
        Some(LibraryEntry { raw: raw.clone() })
    }

    pub fn id(&self) -> &str {
        self.raw["id"].as_str().unwrap_or_default()
    }

    pub fn path(&self) -> &str {
        self.raw["path"].as_str().unwrap_or_default()
    }

    pub fn set_path(&mut self, path: &str) {
        self.raw.insert("path".into(), path.into());
    }

    pub(crate) fn raw(&self) -> &Map {
        &self.raw
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Project {
    pub name: String,
    pub pads: Vec<Pad>,
    pub sequences: Vec<Sequence>,
    pub song: Vec<usize>,
    pub bpm: f64,
    pub bpm_mode: BpmMode,
    pub time_sig: [u32; 2],
    pub q: Division,
    pub swing: f64,
    pub rt_swing: f64,
    pub rec_quantize: bool,
    pub metronome: Metronome,
    pub metro_volume: f64,
    pub count_in: bool,
    pub kit_volume_db: f64,
    pub main_volume: f64,
    pub library: Vec<LibraryEntry>,
    /// term-mpc's app settings stored beside the project.
    pub app: Option<Map>,
    /// Every other top-level key, as read and in file order.
    pub rest: Map,
    /// Read from a version 1 or 2 state file.
    pub migrated: bool,
}

impl Default for Project {
    fn default() -> Self {
        Project::new("Untitled")
    }
}

impl Project {
    pub fn new(name: &str) -> Project {
        Project {
            name: name.to_string(),
            pads: vec![Pad::default(); PAD_COUNT],
            sequences: vec![Sequence::default(); SEQUENCE_COUNT],
            song: Vec::new(),
            bpm: 120.0,
            bpm_mode: BpmMode::Gbl,
            time_sig: [4, 4],
            q: Division::Q16,
            swing: 50.0,
            rt_swing: 50.0,
            rec_quantize: false,
            metronome: Metronome::Off,
            metro_volume: 0.5,
            count_in: false,
            kit_volume_db: 0.0,
            main_volume: 1.0,
            library: Vec::new(),
            app: None,
            rest: Map::new(),
            migrated: false,
        }
    }

    /// Parses project JSON. Malformed fields fall back as term-mpc's do; only text that is
    /// not a JSON object is refused.
    pub fn from_json(text: &str) -> Result<Project, ProjectError> {
        let raw: Value = serde_json::from_str(text).map_err(ProjectError::Json)?;
        read::project(raw)
    }

    /// The file contents term-mpc would write for this project.
    pub fn to_json(&self) -> String {
        write::project(self)
    }

    /// The tempo a sequence plays at.
    pub fn sequence_bpm(&self, index: usize) -> f64 {
        match (self.bpm_mode, self.sequences.get(index)) {
            (BpmMode::Seq, Some(s)) => s.bpm,
            _ => self.bpm,
        }
    }

    pub fn library_path(&self, id: &str) -> Option<&str> {
        self.library
            .iter()
            .find(|e| e.id() == id)
            .map(LibraryEntry::path)
    }
}

#[derive(Debug)]
pub enum ProjectError {
    Io(PathBuf, std::io::Error),
    Json(serde_json::Error),
    NotAnObject,
    Locked(String),
}

impl fmt::Display for ProjectError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ProjectError::Io(p, e) => write!(f, "{}: {e}", p.display()),
            ProjectError::Json(e) => write!(f, "{PROJECT_FILE} is not valid JSON: {e}"),
            ProjectError::NotAnObject => write!(f, "{PROJECT_FILE} does not hold a project"),
            ProjectError::Locked(who) => write!(f, "open in {who}; not saved"),
        }
    }
}

impl std::error::Error for ProjectError {}

/// Reads `<dir>/project.json`.
pub fn load(dir: &Path) -> Result<Project, ProjectError> {
    let path = dir.join(PROJECT_FILE);
    let text = fs::read_to_string(&path).map_err(|e| ProjectError::Io(path.clone(), e))?;
    Project::from_json(&text)
}

/// The term-mpc that has the project in `dir` open, from its lock file. Whether that process
/// is still running cannot be told here, so any lock counts.
pub fn lock_holder(dir: &Path) -> Option<String> {
    let text = fs::read_to_string(dir.join(LOCK_FILE)).ok()?;
    let v: Value = serde_json::from_str(&text).ok()?;
    let pid = v["pid"].as_f64()?;
    let host = v["host"].as_str()?;
    Some(format!(
        "term-mpc on {host} (pid {pid}); quit it, or delete {LOCK_FILE} if it is not running"
    ))
}

/// Writes `<dir>/project.json` atomically: a temp file beside it, synced, then renamed over it.
/// Refused while term-mpc holds the project.
pub fn save(dir: &Path, project: &Project) -> Result<(), ProjectError> {
    if let Some(who) = lock_holder(dir) {
        return Err(ProjectError::Locked(who));
    }
    write_atomic(&dir.join(PROJECT_FILE), project.to_json().as_bytes())
}

pub fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), ProjectError> {
    let dir = path.parent().unwrap_or(Path::new("."));
    fs::create_dir_all(dir).map_err(|e| ProjectError::Io(dir.to_path_buf(), e))?;
    let name = path
        .file_name()
        .map_or("project".into(), |n| n.to_string_lossy());
    let tmp = dir.join(format!("{name}.{}.tmp", std::process::id()));
    let result = (|| {
        let mut f = fs::File::create(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
        drop(f);
        fs::rename(&tmp, path)
    })();
    result.map_err(|e| {
        let _ = fs::remove_file(&tmp);
        ProjectError::Io(path.to_path_buf(), e)
    })
}

/// Where a library path may be, in the order to try: `./x` is inside the project folder;
/// other relative paths are relative to term-mpc's folder, which is looked for among the
/// project's parent folders; then the file name in the project's `samples/` and folder.
pub fn library_candidates(dir: &Path, path: &str) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let given = Path::new(path);
    if let Some(local) = path.strip_prefix("./") {
        out.push(dir.join(local));
    } else if given.is_absolute() {
        out.push(given.to_path_buf());
    } else {
        out.push(dir.join(given));
        out.extend(dir.ancestors().skip(1).take(3).map(|a| a.join(given)));
    }
    if let Some(base) = given.file_name() {
        out.push(dir.join("samples").join(base));
        out.push(dir.join(base));
    }
    out.dedup();
    out
}

#[cfg(test)]
mod tests;
