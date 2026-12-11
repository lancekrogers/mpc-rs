//! Writes sample WAVs the way the edits do (trim, normalize, extract, special values), each with
//! a `.f32` copy of the floats it holds. `scripts/golden-chop/readback.mts` then reads them with
//! term-mpc's loader.
//! usage: sample_wavs <fixtures/golden-chop> <out-dir>

use std::path::Path;

use mpc_core::PadParams;
use mpc_core::sample_edit::{extract_slice, normalize_sample, trim_sample};
use mpc_core::sample_file::save_sample;
use mpc_core::wav::Sample;

fn read_stereo(path: &Path) -> std::io::Result<Sample> {
    let data: Vec<f32> = std::fs::read(path)?
        .as_chunks::<4>()
        .0
        .iter()
        .map(|b| f32::from_le_bytes(*b))
        .collect();
    Ok(Sample {
        rate: 44100,
        l: data.iter().step_by(2).copied().collect(),
        r: data.iter().skip(1).step_by(2).copied().collect(),
    })
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [fixtures, out] = args.as_slice() else {
        return Err("usage: sample_wavs <fixtures/golden-chop> <out-dir>".into());
    };
    let fixtures = Path::new(fixtures);
    let out = Path::new(out);
    let steps = read_stereo(&fixtures.join("samples/steps.f32"))?;
    let noise = read_stereo(&fixtures.join("samples/noise.f32"))?;
    let special = read_stereo(&fixtures.join("wav/source.f32"))?;
    let pad = PadParams {
        start: 0.1,
        end: 0.8,
        ..PadParams::default()
    };
    let samples = [
        ("trim", trim_sample(&steps, &pad).sample),
        ("normalize", normalize_sample(&noise, &pad).sample),
        (
            "slice 3",
            extract_slice(&steps, &pad, &[0.0, 0.3, 0.6], 2).sample,
        ),
        ("special ★", special),
        ("empty", Sample::mono(44100, Vec::new())),
    ];
    for (name, s) in samples {
        let path = save_sample(out, name, &s)?;
        let mut floats = Vec::with_capacity(s.l.len() * 8);
        for (l, r) in s.l.iter().zip(&s.r) {
            floats.extend_from_slice(&l.to_le_bytes());
            floats.extend_from_slice(&r.to_le_bytes());
        }
        std::fs::write(path.with_extension("f32"), floats)?;
        println!("{}", path.display());
    }
    Ok(())
}
