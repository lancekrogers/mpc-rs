//! A take written to disk while it records: converted to 44.1 kHz as it arrives and
//! quantised to 24 bits, in exactly the bytes `take::take_wav` would give for the same
//! audio. The file is a hidden `.part` beside the samples until it is finished, then renamed
//! to its pad's name. Every second of audio the header is patched and the data synced, so a
//! take cut short by a crash keeps everything up to the last second; `recover` turns such a
//! file back into a WAV.

use std::fs::{self, File, OpenOptions};
use std::io::{self, BufWriter, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

use crate::project::{Project, ProjectError};
use crate::resample::StreamResampler;
use crate::sample_file::{encode_wav24, quantize24};
use crate::take::{Stored, TAKE_RATE, assign_sample, unique_path};
use crate::wav::read_wav;

pub const PART_EXTENSION: &str = "part";
/// Frames at 44.1 kHz between header patches and syncs.
pub const CHECKPOINT_FRAMES: u64 = TAKE_RATE as u64;
const HEADER: usize = 44;
const FRAME_BYTES: u64 = 6;
const WRITE_BUFFER: usize = 256 * 1024;

pub struct TakeFile {
    part: PathBuf,
    w: BufWriter<File>,
    rs: StreamResampler,
    frames: u64,
    since_sync: u64,
    scratch: Vec<u8>,
}

/// `<dir>/.<name>.<pid>.part`: hidden, and never taken for a sample.
pub fn part_path(dir: &Path, name: &str) -> PathBuf {
    dir.join(format!(".{name}.{}.{PART_EXTENSION}", std::process::id()))
}

impl TakeFile {
    /// Creates the part file (and `dir`) with a header for no audio yet.
    pub fn create(part: &Path, source_rate: u32) -> io::Result<TakeFile> {
        if let Some(dir) = part.parent() {
            fs::create_dir_all(dir)?;
        }
        let mut f = File::create(part)?;
        f.write_all(&encode_wav24(TAKE_RATE, &[], &[]))?;
        f.sync_all()?;
        Ok(TakeFile {
            part: part.to_path_buf(),
            w: BufWriter::with_capacity(WRITE_BUFFER, f),
            rs: StreamResampler::new(source_rate, TAKE_RATE),
            frames: 0,
            since_sync: 0,
            scratch: Vec::with_capacity(WRITE_BUFFER),
        })
    }

    pub fn part(&self) -> &Path {
        &self.part
    }

    /// Frames written so far, at 44.1 kHz.
    pub fn frames(&self) -> u64 {
        self.frames
    }

    /// Source-rate frames.
    pub fn push(&mut self, l: &[f32], r: &[f32]) -> io::Result<()> {
        let Self { rs, scratch, .. } = self;
        scratch.clear();
        for (&a, &b) in l.iter().zip(r) {
            rs.push(a, b, |x, y| {
                scratch.extend_from_slice(&quantize24(x)[..3]);
                scratch.extend_from_slice(&quantize24(y)[..3]);
            });
        }
        self.write_scratch()
    }

    /// Source-rate frames lost upstream, written as silence so time stays true.
    pub fn silence(&mut self, frames: usize) -> io::Result<()> {
        const ZEROS: [f32; 1024] = [0.0; 1024];
        let mut left = frames;
        while left > 0 {
            let n = left.min(ZEROS.len());
            self.push(&ZEROS[..n], &ZEROS[..n])?;
            left -= n;
        }
        Ok(())
    }

    fn write_scratch(&mut self) -> io::Result<()> {
        self.w.write_all(&self.scratch)?;
        let n = self.scratch.len() as u64 / FRAME_BYTES;
        self.frames += n;
        self.since_sync += n;
        if self.since_sync >= CHECKPOINT_FRAMES {
            self.checkpoint()?;
        }
        Ok(())
    }

    /// Patches the header to the frames written and syncs the data.
    pub fn checkpoint(&mut self) -> io::Result<()> {
        self.w.flush()?;
        let f = self.w.get_mut();
        patch_header(f, self.frames * FRAME_BYTES)?;
        f.sync_data()?;
        self.since_sync = 0;
        Ok(())
    }

    /// Writes the rest, completes the header, syncs and renames the file to `dest`.
    /// Returns the frames at 44.1 kHz.
    pub fn finish(mut self, dest: &Path) -> io::Result<u64> {
        let Self { rs, scratch, .. } = &mut self;
        scratch.clear();
        rs.finish(|x, y| {
            scratch.extend_from_slice(&quantize24(x)[..3]);
            scratch.extend_from_slice(&quantize24(y)[..3]);
        });
        self.write_scratch()?;
        self.w.flush()?;
        let f = self.w.get_mut();
        patch_header(f, self.frames * FRAME_BYTES)?;
        f.sync_all()?;
        fs::rename(&self.part, dest)?;
        if let Some(dir) = dest.parent()
            && let Ok(d) = File::open(dir)
        {
            let _ = d.sync_all();
        }
        Ok(self.frames)
    }

    /// Deletes the part file.
    pub fn abandon(self) {
        let part = self.part.clone();
        drop(self);
        let _ = fs::remove_file(part);
    }
}

fn patch_header(f: &mut File, data_len: u64) -> io::Result<()> {
    let data = data_len.min(u32::MAX as u64 - 36) as u32;
    f.seek(SeekFrom::Start(4))?;
    f.write_all(&(36 + data).to_le_bytes())?;
    f.seek(SeekFrom::Start(40))?;
    f.write_all(&data.to_le_bytes())?;
    f.seek(SeekFrom::End(0))?;
    Ok(())
}

#[derive(Debug, Clone, PartialEq)]
pub struct Recovered {
    pub part: PathBuf,
    pub path: PathBuf,
    /// Frames at 44.1 kHz kept.
    pub frames: u64,
}

/// Turns every take part in `dir` left by a process that died into a WAV named after it
/// with `-recovered`, keeping whole frames up to the end of the file. Parts that do not
/// start with a take header are left alone. Call it while holding the project's lock, so
/// no running take is touched.
pub fn recover(dir: &Path) -> io::Result<Vec<Recovered>> {
    let mut out = Vec::new();
    let Ok(entries) = fs::read_dir(dir) else {
        return Ok(out);
    };
    let mut parts: Vec<PathBuf> = entries
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|e| e == PART_EXTENSION))
        .collect();
    parts.sort();
    let expected = encode_wav24(TAKE_RATE, &[], &[]);
    for part in parts {
        let mut f = OpenOptions::new().read(true).write(true).open(&part)?;
        let mut head = [0u8; HEADER];
        if f.read_exact(&mut head).is_err() || !same_layout(&head, &expected) {
            continue;
        }
        let len = f.seek(SeekFrom::End(0))?;
        let data = (len - HEADER as u64) / FRAME_BYTES * FRAME_BYTES;
        f.set_len(HEADER as u64 + data)?;
        patch_header(&mut f, data)?;
        f.sync_all()?;
        drop(f);
        let file = part.file_name().unwrap_or_default().to_string_lossy();
        let name = file
            .trim_start_matches('.')
            .split('.')
            .next()
            .unwrap_or("take");
        let path = unique_path(dir, &format!("{name}-recovered"));
        fs::rename(&part, &path)?;
        out.push(Recovered {
            part,
            path,
            frames: data / FRAME_BYTES,
        });
    }
    Ok(out)
}

/// Equal except the two size fields.
fn same_layout(head: &[u8], expected: &[u8]) -> bool {
    head[..4] == expected[..4] && head[8..40] == expected[8..40]
}

/// A finished take file put on `pad`: assigned in the project and read back for the kit.
/// The file must already be in the project's `samples/` folder.
pub fn adopt(project: &mut Project, pad: usize, path: &Path) -> Result<Stored, ProjectError> {
    let io_err = |e: io::Error| ProjectError::Io(path.to_path_buf(), e);
    let sample = read_wav(io::BufReader::new(File::open(path).map_err(io_err)?))
        .map_err(|e| io_err(io::Error::new(io::ErrorKind::InvalidData, e.to_string())))?;
    let file = path.file_name().unwrap_or_default().to_string_lossy();
    let library_path = format!("./samples/{file}");
    let id = assign_sample(project, pad, &library_path);
    Ok(Stored {
        path: path.to_path_buf(),
        library_path,
        id,
        sample,
    })
}

#[cfg(test)]
mod tests;
