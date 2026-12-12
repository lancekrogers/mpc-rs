//! Resample one pad: a single full-velocity hit of the pad rendered offline, on its own,
//! through the effects that colour it when it plays alone (the compressor, the Knob FX when
//! it is engaged and the pad feeds it, and any Pad FX given in `fx`, such as latched ones),
//! until the hit and its effect tail have died away. The result goes onto a pad with a new
//! pad's settings, so a full-velocity hit of it sounds like the original did.

use std::fs;
use std::io;
use std::path::Path;

use crate::export::{Rendered, Resampled, SILENCE};
use crate::fx::FxCommand;
use crate::kit::Kit;
use crate::mixer::BLOCK;
use crate::player::Player;
use crate::project::{Metronome, Project};
use crate::sample_edit::{PadPatch, assign_sample};
use crate::sample_file::{encode_wav24, sample_path, write_atomic};
use crate::wav::read_wav;

/// The longest a one-pad resample runs; a looping pad would never fall silent.
pub const TAIL_CAP_SECONDS: f64 = 30.0;
/// Silence this long, with no voice left sounding, ends the render.
/// Silence rendered before the hit when effects are given, so they are heard at their
/// settled amount, as a long-latched effect is live.
pub const SETTLE_FRAMES: usize = 4096;

pub const QUIET_SECONDS: f64 = 0.5;
const RATE: u32 = 44_100;

/// One hit of `pad` at full velocity, rendered alone at `rate` and cut after its last
/// audible frame.
pub fn render_pad(
    kit: Kit,
    project: &Project,
    pad: usize,
    rate: u32,
    fx: &[FxCommand],
) -> Rendered {
    let mut p = project.clone();
    p.metronome = Metronome::Off;
    p.count_in = false;
    p.main_volume = 1.0;
    let mut player = Player::new(kit, &p, rate);
    player.install_fx(&p);
    if let Some(f) = player.mixer_mut().fx_mut() {
        for c in fx {
            f.apply(*c);
        }
    }
    if !fx.is_empty() {
        let (mut l, mut r) = (vec![0.0; SETTLE_FRAMES], vec![0.0; SETTLE_FRAMES]);
        player.render(&mut l, &mut r);
    }
    player.hit(pad, 127);
    let cap = (TAIL_CAP_SECONDS * rate as f64) as usize;
    let quiet = (QUIET_SECONDS * rate as f64) as usize;
    let (mut l, mut r) = (Vec::new(), Vec::new());
    let mut heard = 0;
    while l.len() < cap {
        let at = l.len();
        let n = BLOCK.min(cap - at);
        l.resize(at + n, 0.0);
        r.resize(at + n, 0.0);
        player.render(&mut l[at..], &mut r[at..]);
        if let Some(i) = (at..at + n)
            .rev()
            .find(|&i| (l[i] as f64).abs() > SILENCE || (r[i] as f64).abs() > SILENCE)
        {
            heard = i + 1;
        }
        if l.len() - heard >= quiet && player.mixer().active_voices() == 0 {
            break;
        }
    }
    let frames = heard.max(1);
    l.truncate(frames);
    r.truncate(frames);
    Rendered {
        l,
        r,
        musical_frames: frames,
    }
}

/// The file name of a resample of `pad`.
pub fn bounce_name(pad: usize) -> String {
    format!("resample-pad-{}", crate::take::pad_name(pad))
}

/// Renders `src` as [`render_pad`] does at 44.1 kHz, writes it to `<project_dir>/samples/` and
/// puts it on `dest` with a new pad's settings.
pub fn bounce_to_pad(
    kit: Kit,
    project: &mut Project,
    project_dir: &Path,
    src: usize,
    dest: usize,
    fx: &[FxCommand],
) -> io::Result<Resampled> {
    let out = render_pad(kit, project, src, RATE, fx);
    let bytes = encode_wav24(RATE, &out.l, &out.r);
    let sample = read_wav(io::Cursor::new(&bytes)).map_err(|e| io::Error::other(e.to_string()))?;
    let dir = project_dir.join("samples");
    fs::create_dir_all(&dir)?;
    let path = sample_path(&dir, &bounce_name(src));
    write_atomic(&path, &bytes)?;
    let file = path.file_name().unwrap_or_default().to_string_lossy();
    let library_path = format!("./samples/{file}");
    let patch = PadPatch {
        defaults: true,
        ..PadPatch::default()
    };
    let id = assign_sample(project, dest, &library_path, &patch);
    Ok(Resampled {
        path,
        library_path,
        id,
        sample,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wav::Sample;

    fn kit_with(frames: usize) -> (Kit, Project) {
        let l: Vec<f32> = (0..frames)
            .map(|i| ((i % 50) as f32 / 50.0 - 0.5) * 0.5)
            .collect();
        let s = Sample {
            rate: RATE,
            l: l.clone(),
            r: l,
        };
        let mut kit = Kit {
            sample_names: vec!["a".into()],
            samples: vec![std::sync::Arc::new(s)],
            ..Kit::default()
        };
        kit.pads[0].sample = Some(0);
        kit.pads[1].sample = Some(0);
        let p = Project::new("t");
        (kit, p)
    }

    #[test]
    fn a_dry_pad_is_its_hit_and_nothing_after() {
        let (kit, p) = kit_with(4410);
        let out = render_pad(kit, &p, 0, RATE, &[]);
        assert!((4300..=4410).contains(&out.frames()), "{}", out.frames());
    }

    #[test]
    fn a_looping_pad_stops_at_the_cap() {
        let (mut kit, p) = kit_with(4410);
        kit.pads[0].looping = true;
        let out = render_pad(kit, &p, 0, RATE, &[]);
        assert_eq!(out.frames(), (TAIL_CAP_SECONDS * RATE as f64) as usize);
    }
}
