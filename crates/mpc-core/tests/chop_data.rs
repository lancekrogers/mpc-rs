//! Slice points, slice edits, sample edits, waveform data, file names and WAV bytes, compared
//! for exact equality with term-mpc's results in fixtures/golden-chop.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use mpc_core::chop::{self, MAX_SLICES};
use mpc_core::project::{Chop, ChopType};
use mpc_core::sample_edit::{self, Channel};
use mpc_core::sample_file::{encode_wav24, sample_path, save_sample};
use mpc_core::{PadParams, Sample, read_wav};
use serde_json::Value;

fn golden() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/golden-chop")
}

fn load(rel: &str) -> Value {
    serde_json::from_str(&std::fs::read_to_string(golden().join(rel)).unwrap()).unwrap()
}

fn read_f32(path: &Path) -> Vec<f32> {
    std::fs::read(path)
        .unwrap()
        .as_chunks::<4>()
        .0
        .iter()
        .map(|b| f32::from_le_bytes(*b))
        .collect()
}

fn samples() -> HashMap<String, Sample> {
    let index = load("index.json");
    let mono: Vec<String> = serde_json::from_value(index["mono"].clone()).unwrap();
    let mut out = HashMap::new();
    for entry in std::fs::read_dir(golden().join("samples")).unwrap() {
        let path = entry.unwrap().path();
        let id = path.file_stem().unwrap().to_str().unwrap().to_string();
        let data = read_f32(&path);
        let s = if mono.contains(&id) {
            Sample::mono(44100, data)
        } else {
            Sample {
                rate: 44100,
                l: data.iter().step_by(2).copied().collect(),
                r: data.iter().skip(1).step_by(2).copied().collect(),
            }
        };
        out.insert(id, s);
    }
    out
}

fn f(v: &Value) -> f64 {
    v.as_f64().unwrap_or_else(|| panic!("not a number: {v}"))
}

fn list(v: &Value) -> Vec<f64> {
    v.as_array().unwrap().iter().map(f).collect()
}

fn chop_type(s: &str) -> ChopType {
    match s {
        "threshold" => ChopType::Threshold,
        "regions4" => ChopType::Regions4,
        "regions8" => ChopType::Regions8,
        "regions16" => ChopType::Regions16,
        "manual" => ChopType::Manual,
        _ => panic!("chop type {s}"),
    }
}

fn read_chop(v: &Value) -> Chop {
    Chop {
        on: v["on"].as_bool().unwrap(),
        kind: chop_type(v["type"].as_str().unwrap()),
        threshold: f(&v["threshold"]),
        points: list(&v["points"]),
        ..Chop::default()
    }
}

fn pad(v: &Value) -> PadParams {
    PadParams {
        start: f(&v["start"]),
        end: f(&v["end"]),
        loop_point: f(&v["loopPoint"]),
        ..PadParams::default()
    }
}

#[test]
fn threshold_chops_match_exactly() {
    let samples = samples();
    let doc = load("data/chop.json");
    let cases = doc["threshold"].as_array().unwrap();
    let mut bad = Vec::new();
    let mut sizes = HashSet::new();
    for c in cases {
        let s = &samples[c["sample"].as_str().unwrap()];
        let got = chop::chop_threshold(s, f(&c["start"]), f(&c["end"]), f(&c["threshold"]));
        let want = list(&c["points"]);
        sizes.insert(want.len());
        if got != want {
            bad.push(format!("{c}\n  got {got:?}"));
        }
    }
    assert!(
        bad.is_empty(),
        "{} of {}:\n{}",
        bad.len(),
        cases.len(),
        bad.join("\n")
    );
    assert!(sizes.contains(&1) && sizes.contains(&MAX_SLICES) && sizes.len() > 6);
}

#[test]
fn rechop_and_edited_chop_match() {
    let samples = samples();
    let doc = load("data/chop.json");
    for c in doc["rechops"].as_array().unwrap() {
        let s = &samples[c["sample"].as_str().unwrap()];
        let got = chop::rechop(
            &read_chop(&c["chop"]),
            s,
            f(&c["start"]),
            f(&c["end"]),
            chop_type(c["type"].as_str().unwrap()),
            f(&c["threshold"]),
        );
        assert_eq!(got, read_chop(&c["out"]), "{c}");
    }
    let base = Chop {
        on: false,
        kind: ChopType::Threshold,
        threshold: 40.0,
        points: vec![0.0, 0.5],
        ..Chop::default()
    };
    assert_eq!(
        chop::edited_chop(&base, &[0.7, 0.2, 0.0]),
        read_chop(&doc["edited"])
    );
}

#[test]
fn slice_edits_match_exactly() {
    let doc = load("data/chop.json");
    let ops = doc["ops"].as_array().unwrap();
    let mut bad = Vec::new();
    for o in ops {
        let i = o["i"].as_u64().unwrap_or(0) as usize;
        let at = o["at"].as_f64().unwrap_or(0.0);
        let p = o.get("points").map(list).unwrap_or_default();
        let got: Vec<f64> = match o["op"].as_str().unwrap() {
            "clean" => chop::clean_points(&p),
            "regions" => chop::chop_regions(o["count"].as_u64().unwrap() as usize),
            "split" => chop::split_slice(&p, i),
            "merge" => chop::merge_slice(&p, i),
            "remove" => chop::remove_slice(&p, i),
            "setStart" => chop::set_slice_start(&p, i, at),
            "setEnd" => chop::set_slice_end(&p, i, at),
            "add" => chop::add_slice_point(&p, at),
            "bounds" => {
                let (a, b) = chop::slice_bounds(&p, i);
                vec![a, b]
            }
            "window" => {
                let frames = o["frames"].as_u64().unwrap() as usize;
                let (a, b) = chop::window_frames(frames, f(&o["start"]), f(&o["end"]));
                vec![a as f64, b as f64]
            }
            op => panic!("unknown op {op}"),
        };
        if got != list(&o["out"]) {
            bad.push(format!("{o}\n  got {got:?}"));
        }
    }
    assert!(
        bad.is_empty(),
        "{} of {}:\n{}",
        bad.len(),
        ops.len(),
        bad.join("\n")
    );
    assert!(ops.len() > 500);
}

fn fnv(s: &Sample) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for (l, r) in s.l.iter().zip(&s.r) {
        for b in l.to_le_bytes().into_iter().chain(r.to_le_bytes()) {
            h = (h ^ b as u64).wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    format!("{h:016x}")
}

#[test]
fn sample_edits_match_bit_for_bit() {
    let samples = samples();
    let doc = load("data/edits.json");
    let edits = doc["edits"].as_array().unwrap();
    for e in edits {
        let src = &samples[e["sample"].as_str().unwrap()];
        let p = pad(&e["pad"]);
        let got = match e["op"].as_str().unwrap() {
            "trim" => sample_edit::trim_sample(src, &p),
            "normalize" => sample_edit::normalize_sample(src, &p),
            "extract" => sample_edit::extract_slice(
                src,
                &p,
                &list(&e["points"]),
                e["slice"].as_u64().unwrap() as usize,
            ),
            op => panic!("unknown edit {op}"),
        };
        assert_eq!(
            got.sample.frames() as u64,
            e["frames"].as_u64().unwrap(),
            "{e}"
        );
        let ends: Vec<f64> = if got.sample.frames() == 0 {
            vec![]
        } else {
            let n = got.sample.frames() - 1;
            [
                got.sample.l[0],
                got.sample.r[0],
                got.sample.l[n],
                got.sample.r[n],
            ]
            .map(f64::from)
            .to_vec()
        };
        assert_eq!(ends, list(&e["out"]["ends"]), "{e}");
        assert_eq!(fnv(&got.sample), e["out"]["fnv"].as_str().unwrap(), "{e}");
        if let Some(patch) = e.get("patch").and_then(Value::as_object) {
            assert_eq!(got.pad.start, patch.get("start").map(f), "{e}");
            assert_eq!(got.pad.end, patch.get("end").map(f), "{e}");
            assert_eq!(got.pad.loop_point, patch.get("loopPoint").map(f), "{e}");
        } else {
            assert!(got.pad.defaults, "{e}");
        }
    }
    assert_eq!(edits.len(), 100);
}

#[test]
fn waveform_peaks_and_zoom_match() {
    let samples = samples();
    let doc = load("data/edits.json");
    for p in doc["peaks"].as_array().unwrap() {
        let ch = match p["channel"].as_str() {
            Some("l") => Some(Channel::Left),
            Some("r") => Some(Channel::Right),
            _ => None,
        };
        let (min, max) = sample_edit::peaks(
            &samples["steps"],
            p["from"].as_u64().unwrap() as usize,
            p["to"].as_u64().unwrap() as usize,
            p["columns"].as_u64().unwrap() as usize,
            ch,
        );
        let as64 = |v: Vec<f32>| v.into_iter().map(f64::from).collect::<Vec<_>>();
        assert_eq!(as64(min), list(&p["min"]), "{p}");
        assert_eq!(as64(max), list(&p["max"]), "{p}");
    }
    for z in doc["zooms"].as_array().unwrap() {
        let (a, b) = sample_edit::zoom_range(
            z["frames"].as_u64().unwrap() as usize,
            f(&z["at"]),
            f(&z["zoom"]),
            z["minSpan"].as_u64().unwrap() as usize,
        );
        assert_eq!(vec![a as f64, b as f64], list(&z["out"]), "{z}");
    }
}

#[test]
fn file_names_and_library_ids_match() {
    let doc = load("data/edits.json");
    let dir = golden().join("no-such-dir");
    assert!(!dir.exists());
    for n in doc["names"].as_array().unwrap() {
        let path = sample_path(&dir, n["name"].as_str().unwrap());
        assert_eq!(path.parent(), Some(dir.as_path()));
        assert_eq!(path.file_name().unwrap().to_str(), n["out"].as_str(), "{n}");
    }
    for i in doc["ids"].as_array().unwrap() {
        let taken: HashSet<String> = serde_json::from_value(i["taken"].clone()).unwrap();
        let id = sample_edit::library_id(i["path"].as_str().unwrap(), &taken);
        assert_eq!(Some(id.as_str()), i["out"].as_str(), "{i}");
    }
}

#[test]
fn wav_bytes_match_and_save_never_replaces() {
    let src = read_f32(&golden().join("wav/source.f32"));
    let l: Vec<f32> = src.iter().step_by(2).copied().collect();
    let r: Vec<f32> = src.iter().skip(1).step_by(2).copied().collect();
    let want = std::fs::read(golden().join("wav/encoded.wav")).unwrap();
    let got = encode_wav24(44100, &l, &r);
    let first = got.iter().zip(&want).position(|(a, b)| a != b);
    assert_eq!((got.len(), first), (want.len(), None));

    let dir =
        Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("chop-wavs-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let taken = dir.join("Loop 1.wav");
    std::fs::write(&taken, "not mine").unwrap();
    let sample = Sample { rate: 44100, l, r };
    let path = save_sample(&dir, "Loop 1", &sample).unwrap();
    assert_eq!(path, dir.join("Loop 1-2.wav"));
    assert_eq!(std::fs::read_to_string(&taken).unwrap(), "not mine");
    assert_eq!(std::fs::read(&path).unwrap(), want);
    let back = read_wav(std::fs::File::open(&path).unwrap()).unwrap();
    assert_eq!((back.rate, back.frames()), (44100, sample.frames()));
    let leftovers: Vec<_> = std::fs::read_dir(&dir)
        .unwrap()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_name().to_string_lossy().ends_with(".tmp"))
        .collect();
    assert!(leftovers.is_empty());
    std::fs::remove_file(&path).unwrap();
    std::fs::remove_file(&taken).unwrap();
    std::fs::remove_dir(&dir).unwrap();
}
