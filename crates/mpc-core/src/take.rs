//! A finished take as term-mpc keeps one: a 24-bit stereo 44.1 kHz WAV in the project's
//! `samples/` folder, named after its pad, in the library and on the pad.

use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::kit::{Kit, PADS};
use crate::mixer::{Event, Mixer, render_offline};
use crate::project::{self, Chop, LibraryEntry, Project, ProjectError, library_id};
use crate::record::{StopReason, Take};
use crate::wav::{Sample, read_wav};

/// term-mpc's engine rate; its loader reads WAVs at this rate without ffmpeg.
pub const TAKE_RATE: u32 = 44_100;
const BANK_NAMES: &[u8; 8] = b"ABCDEFGH";

/// "A1" .. "H16".
pub fn pad_name(pad: usize) -> String {
    let bank = BANK_NAMES.get(pad / PADS).map_or('?', |&b| b as char);
    format!("{bank}{}", pad % PADS + 1)
}

/// term-mpc's `encodeWav24`: 44-byte header, PCM, 2 channels, 24-bit, `round(clamp(v) * 8388607)`.
pub fn encode_wav24(l: &[f32], r: &[f32]) -> Vec<u8> {
    let frames = l.len().min(r.len());
    let data = (frames * 6) as u32;
    let mut out = Vec::with_capacity(44 + data as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&TAKE_RATE.to_le_bytes());
    out.extend_from_slice(&(TAKE_RATE * 6).to_le_bytes());
    out.extend_from_slice(&6u16.to_le_bytes());
    out.extend_from_slice(&24u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data.to_le_bytes());
    let q = |v: f32| -> [u8; 3] {
        let x = (v as f64).clamp(-1.0, 1.0) * 8_388_607.0;
        let n = (x + 0.5).floor() as i32;
        let b = n.to_le_bytes();
        [b[0], b[1], b[2]]
    };
    for i in 0..frames {
        out.extend_from_slice(&q(l[i]));
        out.extend_from_slice(&q(r[i]));
    }
    out
}

/// `<dir>/<name>.wav`, unsafe characters made "-", then "-2", "-3"... while the name is taken.
pub fn unique_path(dir: &Path, name: &str) -> PathBuf {
    let mut base = String::new();
    let mut run = false;
    for c in name.trim().chars() {
        if c.is_ascii_alphanumeric() || " _.-".contains(c) {
            base.push(c);
            run = false;
        } else if !run {
            base.push('-');
            run = true;
        }
    }
    let base: String = base.trim_start_matches('.').chars().take(64).collect();
    let base = if base.is_empty() {
        "sample".into()
    } else {
        base
    };
    let mut path = dir.join(format!("{base}.wav"));
    let mut n = 2;
    while path.exists() {
        path = dir.join(format!("{base}-{n}.wav"));
        n += 1;
    }
    path
}

/// term-mpc's `assignSample` with `freshPatch`: reuses a library entry with the same path,
/// else adds one with a unique id; the pad gets the sample, full start/end, loop point 0
/// and an unchopped chop. Returns the library id.
pub fn assign_sample(project: &mut Project, pad: usize, path: &str) -> String {
    let id = match project.library.iter().find(|e| e.path() == path) {
        Some(e) => e.id().to_string(),
        None => {
            let mut taken: Vec<String> =
                project.library.iter().map(|e| e.id().to_string()).collect();
            let id = library_id(path, &mut taken);
            project.library.push(LibraryEntry::new(&id, path));
            id
        }
    };
    if let Some(p) = project.pads.get_mut(pad) {
        p.sample = Some(id.clone());
        p.params.start = 0.0;
        p.params.end = 1.0;
        p.params.loop_point = 0.0;
        p.chop = Chop {
            extra: std::mem::take(&mut p.chop.extra),
            ..Chop::default()
        };
    }
    id
}

/// The kit side of `assign_sample`: the sample is added and the pad points at it.
pub fn place_on_kit(kit: &mut Kit, pad: usize, sample: Sample, name: &str) -> usize {
    kit.samples.push(Arc::new(sample));
    kit.sample_names.push(name.to_string());
    let idx = kit.samples.len() - 1;
    if let Some(p) = kit.pads.get_mut(pad) {
        p.sample = Some(idx);
        p.start = 0.0;
        p.end = 1.0;
        p.loop_point = 0.0;
    }
    idx
}

/// The take as stored: converted to 44.1 kHz and quantised to 24 bits, so the pad plays
/// exactly what the file holds.
pub fn take_wav(take: &Take) -> (Vec<u8>, Sample) {
    let (l, r) = take.at_rate(TAKE_RATE);
    let bytes = encode_wav24(&l, &r);
    let sample = read_wav(Cursor::new(&bytes)).expect("own encoding decodes");
    (bytes, sample)
}

#[derive(Debug, Clone)]
pub struct Stored {
    pub path: PathBuf,
    /// As written in the library: `./samples/<file>`.
    pub library_path: String,
    pub id: String,
    pub sample: Sample,
}

/// Writes `<project_dir>/samples/<prefix>-<pad>.wav` atomically (never over another file)
/// and assigns it to `pad` in `project`. The project file itself is saved by the caller.
pub fn store_take(
    project_dir: &Path,
    project: &mut Project,
    pad: usize,
    take: &Take,
    prefix: &str,
) -> Result<Stored, ProjectError> {
    let (bytes, sample) = take_wav(take);
    let dir = project_dir.join("samples");
    let path = unique_path(&dir, &format!("{prefix}-{}", pad_name(pad)));
    project::write_atomic(&path, &bytes)?;
    let file = path.file_name().unwrap_or_default().to_string_lossy();
    let library_path = format!("./samples/{file}");
    let id = assign_sample(project, pad, &library_path);
    Ok(Stored {
        path,
        library_path,
        id,
        sample,
    })
}

/// Resample without an input: the kit rendered offline at 44.1 kHz with `events`.
pub fn resample_offline(kit: Kit, events: &[Event], frames: usize) -> Take {
    let mut mixer = Mixer::new(kit, TAKE_RATE);
    let (l, r) = render_offline(&mut mixer, events, frames);
    let peak = l.iter().chain(&r).fold(0.0f32, |m, v| m.max(v.abs()));
    Take {
        rate: TAKE_RATE,
        l,
        r,
        reason: StopReason::Manual,
        pre_roll: 0,
        dropped_frames: 0,
        xruns: 0,
        peak,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pad::PadParams;

    fn scratch() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/test-scratch")
    }

    fn take(rate: u32, l: Vec<f32>) -> Take {
        Take {
            rate,
            r: l.iter().map(|v| -v).collect(),
            l,
            reason: StopReason::Manual,
            pre_roll: 0,
            dropped_frames: 0,
            xruns: 0,
            peak: 1.0,
        }
    }

    #[test]
    fn pad_names_follow_banks() {
        assert_eq!(pad_name(0), "A1");
        assert_eq!(pad_name(15), "A16");
        assert_eq!(pad_name(16), "B1");
        assert_eq!(pad_name(127), "H16");
    }

    #[test]
    fn wav24_matches_term_mpc_bytes_and_reads_back() {
        let bytes = encode_wav24(&[0.0, 1.0, -1.0, 0.5], &[2.0, -2.0, 1e-9, -0.5]);
        assert_eq!(bytes.len(), 44 + 4 * 6);
        assert_eq!(&bytes[..4], b"RIFF");
        assert_eq!(
            u32::from_le_bytes(bytes[24..28].try_into().unwrap()),
            44_100
        );
        assert_eq!(&bytes[44..50], &[0, 0, 0, 0xff, 0xff, 0x7f]);
        assert_eq!(&bytes[50..56], &[0xff, 0xff, 0x7f, 0x01, 0x00, 0x80]);
        let half = (0.5f64 * 8_388_607.0 + 0.5).floor() as i32;
        assert_eq!(&bytes[62..65], &half.to_le_bytes()[..3]);
        let s = read_wav(Cursor::new(bytes)).unwrap();
        assert_eq!(s.rate, 44_100);
        assert!((s.l[1] - 8_388_607.0 / 8_388_608.0).abs() < 1e-7);
        assert_eq!(s.r[0], s.l[1]);
    }

    #[test]
    fn names_are_cleaned_and_never_replace_a_file() {
        let dir = scratch().join("take-names");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(unique_path(&dir, "rec-A1"), dir.join("rec-A1.wav"));
        std::fs::write(dir.join("rec-A1.wav"), b"x").unwrap();
        std::fs::write(dir.join("rec-A1-2.wav"), b"x").unwrap();
        assert_eq!(unique_path(&dir, "rec-A1"), dir.join("rec-A1-3.wav"));
        assert_eq!(unique_path(&dir, "..a/b:c"), dir.join("a-b-c.wav"));
        assert_eq!(unique_path(&dir, "  "), dir.join("sample.wav"));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_take_lands_on_its_pad_in_the_project_and_the_kit() {
        let dir = scratch().join("take-store");
        let _ = std::fs::remove_dir_all(&dir);
        let mut p = Project::new("t");
        p.library
            .push(LibraryEntry::new("rec-B3", "elsewhere/rec-B3.wav"));
        p.pads[18].params.start = 0.4;
        p.pads[18].chop.on = true;
        p.pads[18].chop.points = vec![0.0, 0.5];
        let t = take(
            48_000,
            (0..4800).map(|i| (i as f32 / 4800.0) - 0.5).collect(),
        );
        let a = store_take(&dir, &mut p, 18, &t, "rec").unwrap();
        assert_eq!(a.library_path, "./samples/rec-B3.wav");
        assert_eq!(a.id, "rec-B3-2");
        assert_eq!(a.sample.rate, TAKE_RATE);
        assert_eq!(a.sample.frames(), 4410);
        let pad = &p.pads[18];
        assert_eq!(pad.sample.as_deref(), Some("rec-B3-2"));
        assert_eq!(
            (pad.params.start, pad.chop.on, pad.chop.points.len()),
            (0.0, false, 1)
        );
        let on_disk = read_wav(Cursor::new(std::fs::read(&a.path).unwrap())).unwrap();
        assert_eq!(on_disk, a.sample);
        let b = store_take(&dir, &mut p, 18, &t, "rec").unwrap();
        assert_eq!(b.library_path, "./samples/rec-B3-2.wav");
        assert_eq!(p.library.len(), 3);
        let left: Vec<_> = std::fs::read_dir(dir.join("samples")).unwrap().collect();
        assert_eq!(left.len(), 2, "no temp files left behind");

        project::save(&dir, &p).unwrap();
        let kit = Kit::from_project(&project::load(&dir).unwrap(), |path| {
            crate::kit::read_library_file(&dir, path)
        });
        assert!(kit.missing.is_empty(), "{:?}", kit.missing);
        assert_eq!(*kit.samples[kit.pads[18].sample.unwrap()], b.sample);

        let mut kit = Kit::default();
        kit.pads[2] = PadParams {
            start: 0.3,
            ..PadParams::default()
        };
        let idx = place_on_kit(&mut kit, 2, b.sample.clone(), &b.id);
        assert_eq!((kit.pads[2].sample, kit.pads[2].start), (Some(idx), 0.0));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn offline_resample_renders_the_kit_at_the_take_rate() {
        let mut kit = Kit {
            samples: vec![Arc::new(Sample::mono(TAKE_RATE, vec![0.5; 1000]))],
            sample_names: vec!["s".into()],
            ..Kit::default()
        };
        kit.pads[0].sample = Some(0);
        let ev = [Event::Hit {
            frame: 100,
            pad: 0,
            velocity: 127,
        }];
        let t = resample_offline(kit, &ev, 2000);
        assert_eq!((t.rate, t.frames()), (TAKE_RATE, 2000));
        assert!(t.l[..100].iter().all(|&v| v == 0.0));
        assert!(t.l[100] != 0.0 && t.peak > 0.3);
        assert_eq!(t.at_rate(TAKE_RATE).0, t.l);
    }
}
