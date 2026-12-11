//! Slice playback, 16 Levels and Full Level, rendered by the core and compared with term-mpc's
//! renders in fixtures/golden-chop.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use mpc_core::levels::SixteenLevels;
use mpc_core::{Kit, Mixer, PadParams, Sample};
use serde_json::Value;

/// Same policy as the playback goldens: libm may differ from V8 by an ulp.
const MAX_ABS: f64 = 1e-6;
const MAX_RMS: f64 = 1e-7;

fn golden() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/golden-chop")
}

fn read_f32(path: &Path) -> Vec<f32> {
    let bytes = std::fs::read(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    bytes
        .as_chunks::<4>()
        .0
        .iter()
        .map(|b| f32::from_le_bytes(*b))
        .collect()
}

fn load_sample(file: &str, mono: bool, rate: u32) -> Sample {
    let data = read_f32(&golden().join(file));
    if mono {
        return Sample::mono(rate, data);
    }
    Sample {
        rate,
        l: data.iter().step_by(2).copied().collect(),
        r: data.iter().skip(1).step_by(2).copied().collect(),
    }
}

#[derive(Clone, Copy)]
struct Hit {
    frame: usize,
    pad: usize,
    vel: u8,
    slice: Option<usize>,
    up: bool,
    live: bool,
}

fn render(doc: &Value, mono: &[String], rate: u32) -> (Vec<f32>, Vec<f32>) {
    let mut kit = Kit {
        bpm: doc["bpm"].as_f64().unwrap(),
        ..Kit::default()
    };
    for (id, file) in doc["samples"].as_object().unwrap() {
        let s = load_sample(file.as_str().unwrap(), mono.contains(id), rate);
        kit.samples.push(Arc::new(s));
        kit.sample_names.push(id.clone());
    }
    for (pad, raw) in doc["pads"].as_object().unwrap() {
        let mut p = PadParams::from_json(raw);
        p.sample = kit.sample_names.iter().position(|n| raw["sample"] == **n);
        kit.pads[pad.parse::<usize>().unwrap()] = p;
    }
    let mut mixer = Mixer::new(kit, rate);
    for (pad, points) in doc["slices"].as_object().unwrap() {
        let points: Vec<f64> = serde_json::from_value(points.clone()).unwrap();
        mixer.set_slices(pad.parse().unwrap(), &points);
    }
    mixer.set_full_level(doc["fullLevel"].as_bool().unwrap());
    mixer.set_sixteen_levels(SixteenLevels::from_json(&doc["sixteenLevels"]));

    let mut hits: Vec<Hit> = doc["events"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| Hit {
            frame: e["frame"].as_u64().unwrap() as usize,
            pad: e["pad"].as_u64().unwrap() as usize,
            vel: e["vel"].as_u64().unwrap_or(127) as u8,
            slice: e["slice"].as_u64().map(|s| s as usize),
            up: e["up"].as_bool() == Some(true),
            live: e["live"].as_bool() == Some(true),
        })
        .collect();
    // Live commands reach the engine before the block; sequenced ones inside it.
    hits.sort_by_key(|h| (h.frame, !h.live));
    let frames = doc["frames"].as_u64().unwrap() as usize;
    let (mut l, mut r) = (vec![0.0; frames], vec![0.0; frames]);
    let mut at = 0;
    for h in hits.iter().chain([&Hit {
        frame: frames,
        pad: 0,
        vel: 0,
        slice: None,
        up: true,
        live: true,
    }]) {
        mixer.render(&mut l[at..h.frame], &mut r[at..h.frame]);
        at = h.frame;
        if at == frames {
            break;
        }
        if h.up {
            mixer.release(h.pad);
        } else {
            mixer.play(h.pad, h.vel, h.slice, !h.live);
        }
    }
    (l, r)
}

#[test]
fn chop_renders_match_term_mpc() {
    let index: Value =
        serde_json::from_str(&std::fs::read_to_string(golden().join("index.json")).unwrap())
            .unwrap();
    assert_eq!(index["block"].as_u64(), Some(mpc_core::BLOCK as u64));
    let rate = index["sampleRate"].as_u64().unwrap() as u32;
    let mono: Vec<String> = serde_json::from_value(index["mono"].clone()).unwrap();
    let cases = index["cases"].as_array().unwrap();
    assert!(cases.len() >= 20);
    let mut failures = Vec::new();
    let mut worst = 0.0f64;
    for c in cases {
        let name = c["name"].as_str().unwrap();
        let doc: Value = serde_json::from_str(
            &std::fs::read_to_string(golden().join(format!("cases/{name}.json"))).unwrap(),
        )
        .unwrap();
        let (l, r) = render(&doc, &mono, rate);
        let want = read_f32(&golden().join(format!("cases/{name}.f32")));
        assert_eq!(want.len(), l.len() * 2, "{name}: length");
        let (mut max_abs, mut sum, mut first) = (0.0f64, 0.0f64, None);
        for (i, w) in want.chunks(2).enumerate() {
            for (ch, got) in [(0, l[i]), (1, r[i])] {
                let e = (got as f64 - w[ch] as f64).abs();
                if e > MAX_ABS && first.is_none() {
                    first = Some((i, ch, got, w[ch]));
                }
                max_abs = max_abs.max(e);
                sum += e * e;
            }
        }
        let rms = (sum / want.len() as f64).sqrt();
        worst = worst.max(max_abs);
        if max_abs > MAX_ABS || rms > MAX_RMS {
            failures.push(format!(
                "{name}: max {max_abs:e}, rms {rms:e}, first {first:?}"
            ));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
    eprintln!("{} chop render cases, worst max abs {worst:e}", cases.len());
}
