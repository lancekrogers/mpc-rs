//! New sample files: 24-bit stereo WAVs written atomically under a name that does not replace
//! an existing file, in the layout term-mpc writes and reads.

use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use crate::params::js_round;
use crate::wav::Sample;

/// 24-bit stereo PCM WAV with a 44-byte header.
pub fn encode_wav24(rate: u32, l: &[f32], r: &[f32]) -> Vec<u8> {
    let frames = l.len().min(r.len());
    let data_len = (frames * 6) as u32;
    let mut out = Vec::with_capacity(44 + frames * 6);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_len).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&rate.to_le_bytes());
    out.extend_from_slice(&(rate * 6).to_le_bytes());
    out.extend_from_slice(&6u16.to_le_bytes());
    out.extend_from_slice(&24u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    for f in 0..frames {
        out.extend_from_slice(&quantize24(l[f])[..3]);
        out.extend_from_slice(&quantize24(r[f])[..3]);
    }
    out
}

pub(crate) fn quantize24(v: f32) -> [u8; 4] {
    let v = v as f64;
    let q = js_round(v.clamp(-1.0, 1.0) * 8_388_607.0);
    (if q.is_nan() { 0 } else { q as i32 }).to_le_bytes()
}

/// Writes `bytes` to `<path>.<pid>.tmp`, syncs it and renames it over `path`.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(format!(".{}.tmp", std::process::id()));
    let tmp = PathBuf::from(tmp);
    let written = fs::File::create(&tmp).and_then(|mut f| {
        f.write_all(bytes)?;
        f.sync_all()
    });
    if let Err(e) = written.and_then(|()| fs::rename(&tmp, path)) {
        let _ = fs::remove_file(&tmp);
        return Err(e);
    }
    Ok(())
}

/// `<dir>/<name>.wav`, with unsafe characters made "-", and "-2", "-3"… added while the name
/// is taken. The name cannot leave `dir`.
pub fn sample_path(dir: &Path, name: &str) -> PathBuf {
    let base = safe_name(name);
    let mut path = dir.join(format!("{base}.wav"));
    let mut n = 2;
    while path.exists() {
        path = dir.join(format!("{base}-{n}.wav"));
        n += 1;
    }
    path
}

fn safe_name(name: &str) -> String {
    let trimmed =
        name.trim_matches(|c: char| (c.is_whitespace() && c != '\u{85}') || c == '\u{feff}');
    let mut out = String::new();
    let mut run = false;
    for c in trimmed.chars() {
        let ok = c.is_ascii_alphanumeric() || matches!(c, ' ' | '_' | '.' | '-');
        if ok {
            out.push(c);
        } else if !run {
            out.push('-');
        }
        run = !ok;
    }
    let mut out = out.trim_start_matches('.').to_string();
    out.truncate(64);
    if out.is_empty() {
        "sample".to_string()
    } else {
        out
    }
}

/// Writes `sample` as a new 24-bit WAV in `dir` (created if missing; no file is replaced) and
/// returns its path.
pub fn save_sample(dir: &Path, name: &str, sample: &Sample) -> io::Result<PathBuf> {
    fs::create_dir_all(dir)?;
    let path = sample_path(dir, name);
    write_atomic(&path, &encode_wav24(sample.rate, &sample.l, &sample.r))?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_made_safe() {
        assert_eq!(safe_name("../../etc/x"), "-..-etc-x");
        assert_eq!(safe_name("  Loop 1 "), "Loop 1");
        assert_eq!(safe_name("..."), "sample");
        assert_eq!(safe_name("kick ★★ snare"), "kick - snare");
        assert_eq!(safe_name("\u{feff}a"), "a");
        assert_eq!(safe_name("\u{85}a"), "-a");
        assert_eq!(safe_name(&"x".repeat(70)).len(), 64);
    }

    #[test]
    fn rounding_follows_javascript() {
        let q = |v: f32| i32::from_le_bytes(quantize24(v));
        assert_eq!(q(1.0), 8_388_607);
        assert_eq!(q(-1.0), -8_388_607);
        assert_eq!(q(2.0), 8_388_607);
        assert_eq!(q(-0.5), -4_194_303);
        assert_eq!(q(0.5), 4_194_304);
        assert_eq!(q(f32::NAN), 0);
    }
}
