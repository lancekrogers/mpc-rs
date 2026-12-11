//! Offline rendering and audio export, as term-mpc's `engine/render.ts`: a second player with
//! the project's sequences, driven faster than real time. The metronome, count-in and main
//! volume stay out; kit volume and the master limiter stay in. Used for the song mixdown,
//! a sequence mixdown and Resample.

use std::fmt;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use crate::kit::Kit;
use crate::mixer::BLOCK;
use crate::params::js_round;
use crate::player::Player;
use crate::project::{Chop, Metronome, Pad, Project};
use crate::timing::{ticks_per_bar, ticks_per_frame};

/// -96 dBFS: below this the tail counts as silence.
pub const SILENCE: f64 = 1.6e-5;
/// Song export lets voices ring out this long after the last bar.
pub const SONG_TAIL_SECONDS: f64 = 4.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Source {
    /// One pass of a sequence.
    Sequence(usize),
    /// The song list once, from entry `from`.
    Song { from: usize },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RenderOptions {
    pub source: Source,
    /// Voices ring out up to this long after the last bar, trimmed at silence. 0: the
    /// exact length.
    pub tail_seconds: f64,
}

impl RenderOptions {
    /// Song export: the whole song with a 4 s tail.
    pub fn song() -> RenderOptions {
        RenderOptions {
            source: Source::Song { from: 0 },
            tail_seconds: SONG_TAIL_SECONDS,
        }
    }

    /// Resample: one pass of `index`, no tail.
    pub fn sequence(index: usize) -> RenderOptions {
        RenderOptions {
            source: Source::Sequence(index),
            tail_seconds: 0.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Rendered {
    pub l: Vec<f32>,
    pub r: Vec<f32>,
    /// Frames up to the end of the last bar; the tail follows.
    pub musical_frames: usize,
}

impl Rendered {
    pub fn frames(&self) -> usize {
        self.l.len()
    }
}

/// One pass of sequence `index` in frames, unrounded.
pub fn sequence_frames_exact(project: &Project, index: usize, rate: u32) -> f64 {
    let Some(s) = project.sequences.get(index) else {
        return 0.0;
    };
    let ticks = s.bars.max(1) as f64 * ticks_per_bar(project.time_sig) as f64;
    ticks / ticks_per_frame(project.sequence_bpm(index), rate as f64)
}

/// Exact length in frames of what `source` renders, without the tail. A song's sequences
/// are summed before rounding, so no frame is lost or gained between entries.
pub fn render_length(project: &Project, source: Source, rate: u32) -> usize {
    let frames = match source {
        Source::Song { from } => project
            .song
            .iter()
            .skip(from)
            .map(|&i| sequence_frames_exact(project, i, rate))
            .sum(),
        Source::Sequence(i) => sequence_frames_exact(project, i, rate),
    };
    0f64.max((frames - 1e-6).ceil()) as usize
}

/// Renders a sequence or the song. `progress(done, total)` is called about once a second of
/// audio and at the end.
pub fn render(
    kit: Kit,
    project: &Project,
    opts: RenderOptions,
    rate: u32,
    mut progress: Option<&mut dyn FnMut(usize, usize)>,
) -> Rendered {
    let mut p = project.clone();
    p.metronome = Metronome::Off;
    p.count_in = false;
    p.main_volume = 1.0;
    let mut player = Player::new(kit, &p, rate);
    match opts.source {
        Source::Song { from } => player.play_song(from, true),
        Source::Sequence(i) => player.play(Some(i), false, true),
    }
    let musical = render_length(project, opts.source, rate);
    let tail = 0f64.max(js_round(opts.tail_seconds * rate as f64));
    let total = musical + if tail.is_finite() { tail as usize } else { 0 };
    let mut l = vec![0.0; total];
    let mut r = vec![0.0; total];
    let step = rate.max(1) as usize;
    let mut reported = 0;
    let mut done = 0;
    while done < total {
        let n = BLOCK.min(total - done);
        player.render(&mut l[done..done + n], &mut r[done..done + n]);
        if let Some(f) = progress.as_mut()
            && done - reported >= step
        {
            reported = done;
            f(done, total);
        }
        done += n;
    }
    if let Some(f) = progress.as_mut() {
        f(total, total);
    }
    let loud = |i: usize| (l[i] as f64).abs() > SILENCE || (r[i] as f64).abs() > SILENCE;
    let last = (musical..total)
        .rev()
        .find(|&i| loud(i))
        .map_or(musical, |i| i + 1);
    let frames = musical.max(total.min(last));
    l.truncate(frames);
    r.truncate(frames);
    Rendered {
        l,
        r,
        musical_frames: musical,
    }
}

/// Resample: one pass of `index` with no tail, to become a new sample on a pad.
pub fn resample(kit: Kit, project: &Project, index: usize, rate: u32) -> Rendered {
    render(kit, project, RenderOptions::sequence(index), rate, None)
}

/// The file name term-mpc gives a resample of sequence `index`.
pub fn resample_name(index: usize) -> String {
    format!("resample-seq{}", index + 1)
}

/// The pad fields a resample (or any fresh take) resets: the whole sample, no chop. The
/// caller then sets the pad's sample to the new library entry.
pub fn fresh_patch(pad: &mut Pad) {
    pad.params.start = 0.0;
    pad.params.end = 1.0;
    pad.params.loop_point = 0.0;
    pad.chop = Chop::default();
}

/// Stereo float audio as a 24-bit PCM WAV, byte for byte as term-mpc's `encodeWav24`.
pub fn encode_wav24(l: &[f32], r: &[f32], rate: u32) -> Vec<u8> {
    let frames = l.len().min(r.len());
    let data = (frames * 6) as u32;
    let mut out = Vec::with_capacity(44 + frames * 6);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&rate.to_le_bytes());
    out.extend_from_slice(&(rate * 6).to_le_bytes());
    out.extend_from_slice(&6u16.to_le_bytes());
    out.extend_from_slice(&24u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data.to_le_bytes());
    let q = |v: f32| {
        let v = v as f64;
        let x = js_round(v.clamp(-1.0, 1.0) * 8_388_607.0);
        if x.is_nan() { 0 } else { x as i32 }
    };
    for i in 0..frames {
        out.extend_from_slice(&q(l[i]).to_le_bytes()[..3]);
        out.extend_from_slice(&q(r[i]).to_le_bytes()[..3]);
    }
    out
}

/// `<dir>/<name>.wav` for a typed name: characters other than letters, digits, space, `_`,
/// `.` and `-` become `-`, leading dots go, 64 characters at most, `fallback` when nothing
/// is left; `-2`, `-3`… when the name is taken.
pub fn export_path(dir: &Path, name: &str, fallback: &str) -> PathBuf {
    let base = file_base(name, fallback);
    let mut path = dir.join(format!("{base}.wav"));
    let mut n = 2;
    while path.symlink_metadata().is_ok() {
        path = dir.join(format!("{base}-{n}.wav"));
        n += 1;
    }
    path
}

fn file_base(name: &str, fallback: &str) -> String {
    let ok = |c: char| c.is_ascii_alphanumeric() || matches!(c, ' ' | '_' | '.' | '-');
    let mut out = String::new();
    let mut run = false;
    for c in name
        .trim_matches(|c: char| c.is_whitespace() || c == '\u{feff}')
        .chars()
    {
        if ok(c) {
            out.push(c);
            run = false;
        } else if !run {
            out.push('-');
            run = true;
        }
    }
    let out: String = out.trim_start_matches('.').chars().take(64).collect();
    if out.is_empty() {
        fallback.to_string()
    } else {
        out
    }
}

fn fail(path: &Path) -> impl FnOnce(io::Error) -> ExportError + '_ {
    move |err| ExportError {
        path: path.to_path_buf(),
        err,
    }
}

#[derive(Debug)]
pub struct ExportError {
    pub path: PathBuf,
    pub err: io::Error,
}

impl fmt::Display for ExportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.path.display(), self.err)
    }
}

impl std::error::Error for ExportError {}

/// Writes `bytes` as a new file named from `name` in `dir` (created if missing): written to
/// a temp file, synced, then linked into place, so the file appears whole and an existing
/// file is never replaced, even one that appears meanwhile. Returns the path.
pub fn write_new(
    dir: &Path,
    name: &str,
    fallback: &str,
    bytes: &[u8],
) -> Result<PathBuf, ExportError> {
    fs::create_dir_all(dir).map_err(fail(dir))?;
    let first = export_path(dir, name, fallback);
    let tmp = PathBuf::from(format!("{}.{}.tmp", first.display(), std::process::id()));
    let written = (|| {
        let mut f = fs::File::create(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()
    })();
    if let Err(e) = written {
        let _ = fs::remove_file(&tmp);
        return Err(fail(&tmp)(e));
    }
    let mut path = first;
    let result = loop {
        match fs::hard_link(&tmp, &path) {
            Ok(()) => break Ok(path),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {
                path = export_path(dir, name, fallback);
            }
            Err(e) if path.exists() => break Err(fail(&path)(e)),
            Err(_) => match fs::rename(&tmp, &path) {
                Ok(()) => break Ok(path),
                Err(e) => break Err(fail(&path)(e)),
            },
        }
    };
    let _ = fs::remove_file(&tmp);
    result
}

/// Renders `opts` and writes it to `dir` as a 24-bit WAV named from `name`. Returns the path.
pub fn export(
    kit: Kit,
    project: &Project,
    opts: RenderOptions,
    name: &str,
    dir: &Path,
    rate: u32,
    progress: Option<&mut dyn FnMut(usize, usize)>,
) -> Result<PathBuf, ExportError> {
    let out = render(kit, project, opts, rate, progress);
    write_new(dir, name, "song", &encode_wav24(&out.l, &out.r, rate))
}

/// Song export (audio mixdown): the song with its tail.
pub fn export_song(
    kit: Kit,
    project: &Project,
    name: &str,
    dir: &Path,
    rate: u32,
    progress: Option<&mut dyn FnMut(usize, usize)>,
) -> Result<PathBuf, ExportError> {
    export(
        kit,
        project,
        RenderOptions::song(),
        name,
        dir,
        rate,
        progress,
    )
}

/// Saves audio as a new sample WAV (`fallback` name "sample"), as a take or resample is
/// saved. Returns the path.
pub fn save_sample(
    dir: &Path,
    name: &str,
    l: &[f32],
    r: &[f32],
    rate: u32,
) -> Result<PathBuf, ExportError> {
    write_new(dir, name, "sample", &encode_wav24(l, r, rate))
}

#[cfg(test)]
mod tests;
