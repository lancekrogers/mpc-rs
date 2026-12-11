//! Renders every case in fixtures/golden with the core and compares it with term-mpc's render.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use mpc_core::{Event, Kit, Mixer, PadParams, Sample, read_wav, render_offline};
use serde_json::Value;

/// Largest allowed per-sample difference. Both sides do the same f64 arithmetic and round to
/// f32 at the same points; what is left comes from libm (pow, exp, tan, cos) differing from V8.
const MAX_ABS: f64 = 1e-6;
/// Allowed RMS difference over the whole render.
const MAX_RMS: f64 = 1e-7;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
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

fn stereo(rate: u32, interleaved: &[f32]) -> Sample {
    Sample {
        rate,
        l: interleaved.iter().step_by(2).copied().collect(),
        r: interleaved.iter().skip(1).step_by(2).copied().collect(),
    }
}

fn load_sample(golden: &Path, file: &str, rate: u32) -> Sample {
    if file.ends_with(".f32") {
        stereo(rate, &read_f32(&golden.join(file)))
    } else {
        let path = root().join(file);
        read_wav(std::fs::File::open(&path).unwrap()).unwrap()
    }
}

struct Case {
    name: String,
    mixer: Mixer,
    events: Vec<Event>,
    /// Pad parameter changes applied at a frame, before that frame's events.
    changes: Vec<(usize, usize, PadParams)>,
    frames: usize,
    want: Vec<f32>,
}

fn load_case(golden: &Path, name: &str, rate: u32) -> Case {
    let doc: Value = serde_json::from_str(
        &std::fs::read_to_string(golden.join(format!("cases/{name}.json"))).unwrap(),
    )
    .unwrap();
    let mut kit = Kit {
        name: name.to_string(),
        bpm: doc["bpm"].as_f64().unwrap(),
        volume_db: doc["kitVolumeDb"].as_f64().unwrap(),
        ..Kit::default()
    };
    for (id, file) in doc["samples"].as_object().unwrap() {
        kit.samples
            .push(Arc::new(load_sample(golden, file.as_str().unwrap(), rate)));
        kit.sample_names.push(id.clone());
    }
    for (pad, raw) in doc["pads"].as_object().unwrap() {
        let mut p = PadParams::from_json(raw);
        let id = raw["sample"].as_str().unwrap();
        p.sample = kit.sample_names.iter().position(|n| n == id);
        kit.pads[pad.parse::<usize>().unwrap()] = p;
    }
    let mut raw_pads = doc["pads"].clone();
    let mut changes = Vec::new();
    for c in doc["changes"].as_array().map_or(&[][..], Vec::as_slice) {
        let pad = c["pad"].as_u64().unwrap() as usize;
        let raw = &mut raw_pads[pad.to_string()];
        for (k, v) in c["set"].as_object().unwrap() {
            raw[k] = v.clone();
        }
        let mut p = PadParams::from_json(raw);
        p.sample = kit.pads[pad].sample;
        changes.push((c["frame"].as_u64().unwrap() as usize, pad, p));
    }
    let events = doc["events"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| {
            let frame = e["frame"].as_u64().unwrap() as usize;
            let pad = e["pad"].as_u64().unwrap() as usize;
            if e["up"].as_bool() == Some(true) {
                Event::Release { frame, pad }
            } else {
                let velocity = e["vel"].as_u64().unwrap_or(127) as u8;
                Event::Hit {
                    frame,
                    pad,
                    velocity,
                }
            }
        })
        .collect();
    let mut mixer = Mixer::new(kit, rate);
    mixer.set_main_volume(doc["mainVolume"].as_f64().unwrap());
    Case {
        name: name.to_string(),
        mixer,
        events,
        changes,
        frames: doc["frames"].as_u64().unwrap() as usize,
        want: read_f32(&golden.join(format!("cases/{name}.f32"))),
    }
}

/// Renders up to each parameter change, applies it, and goes on.
fn render(case: &mut Case) -> (Vec<f32>, Vec<f32>) {
    let (mut l, mut r) = (Vec::new(), Vec::new());
    let mut at = 0;
    let mut stops: Vec<usize> = case.changes.iter().map(|c| c.0).collect();
    stops.push(case.frames);
    for stop in stops {
        let events: Vec<Event> = case
            .events
            .iter()
            .filter(|e| e.frame() >= at && e.frame() < stop)
            .map(|e| match *e {
                Event::Hit {
                    frame,
                    pad,
                    velocity,
                } => Event::Hit {
                    frame: frame - at,
                    pad,
                    velocity,
                },
                Event::Release { frame, pad } => Event::Release {
                    frame: frame - at,
                    pad,
                },
            })
            .collect();
        let (bl, br) = render_offline(&mut case.mixer, &events, stop - at);
        l.extend(bl);
        r.extend(br);
        for (frame, pad, p) in &case.changes {
            if *frame == stop {
                case.mixer.set_pad(*pad, p.clone());
            }
        }
        at = stop;
    }
    (l, r)
}

struct Diff {
    max_abs: f64,
    rms: f64,
    first: Option<(usize, usize, f32, f32)>,
}

fn compare(got_l: &[f32], got_r: &[f32], want: &[f32]) -> Diff {
    assert_eq!(want.len(), got_l.len() * 2, "render length");
    let mut d = Diff {
        max_abs: 0.0,
        rms: 0.0,
        first: None,
    };
    let mut sum = 0.0;
    for (i, (&l, &r)) in got_l.iter().zip(got_r).enumerate() {
        for (ch, got) in [(0, l), (1, r)] {
            let w = want[i * 2 + ch];
            let e = (got as f64 - w as f64).abs();
            if e > MAX_ABS && d.first.is_none() {
                d.first = Some((i, ch, got, w));
            }
            d.max_abs = d.max_abs.max(e);
            sum += e * e;
        }
    }
    d.rms = (sum / want.len() as f64).sqrt();
    d
}

fn index() -> (PathBuf, u32, Vec<String>) {
    let golden = root().join("fixtures/golden");
    let index: Value =
        serde_json::from_str(&std::fs::read_to_string(golden.join("index.json")).unwrap()).unwrap();
    assert_eq!(index["block"].as_u64(), Some(mpc_core::BLOCK as u64));
    let rate = index["sampleRate"].as_u64().unwrap() as u32;
    let names = index["cases"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["name"].as_str().unwrap().to_string())
        .collect();
    (golden, rate, names)
}

/// Each group is one requirement. In term-mpc's own render every case except the default,
/// poly and kit cases differs from a default pad by more than 1e-3.
const GROUPS: [(&str, &[&str]); 7] = [
    (
        "region",
        &["sine_default", "start_end", "reverse", "loop_", "note_on"],
    ),
    (
        "level",
        &[
            "velocity", "vel_sens", "volume_", "pan_", "amp_", "tune_", "offset", "params_",
        ],
    ),
    ("filter", &["filter_"]),
    ("warp", &["warp_"]),
    (
        "voices",
        &[
            "poly_",
            "mono_",
            "mute_group",
            "pad_link",
            "pad_mute",
            "voice_steal",
            "voice_pool",
        ],
    ),
    (
        "master",
        &["kit_volume", "main_volume", "limiter_", "clamp_"],
    ),
    ("kit", &["kit_bank"]),
];

fn group_of(name: &str) -> &'static str {
    GROUPS
        .iter()
        .find(|(_, prefixes)| prefixes.iter().any(|p| name.starts_with(p)))
        .map_or("none", |(g, _)| g)
}

fn check(group: &str) {
    let (golden, rate, names) = index();
    let mut failures = Vec::new();
    let mut ran = 0;
    for name in names.iter().filter(|n| group_of(n) == group) {
        let mut case = load_case(&golden, name, rate);
        let (l, r) = render(&mut case);
        let d = compare(&l, &r, &case.want);
        ran += 1;
        println!("{:<28} max {:.3e}  rms {:.3e}", case.name, d.max_abs, d.rms);
        if d.max_abs > MAX_ABS || d.rms > MAX_RMS {
            let at = d.first.map_or(String::from("-"), |(i, ch, g, w)| {
                format!("frame {i} ch {ch}: core {g} term-mpc {w}")
            });
            failures.push(format!(
                "{}: max {:.3e} rms {:.3e}, first over {MAX_ABS:e} at {at}",
                case.name, d.max_abs, d.rms
            ));
        }
    }
    assert!(ran > 0, "no cases in group {group}");
    assert!(failures.is_empty(), "\n{}", failures.join("\n"));
}

#[test]
fn every_fixture_case_belongs_to_a_group() {
    let (_, _, names) = index();
    assert!(names.len() >= 40, "{} cases", names.len());
    let loose: Vec<_> = names.iter().filter(|n| group_of(n) == "none").collect();
    assert!(loose.is_empty(), "ungrouped cases: {loose:?}");
}

#[test]
fn start_end_loop_reverse_and_note_on_match() {
    check("region");
}

#[test]
fn velocity_volume_pan_envelope_tune_and_offset_match() {
    check("level");
}

#[test]
fn filters_and_filter_envelope_match() {
    check("filter");
}

#[test]
fn warp_stretch_and_pitch_match() {
    check("warp");
}

#[test]
fn voice_rules_across_pads_match() {
    check("voices");
}

#[test]
fn kit_and_main_volume_guard_and_limiter_match() {
    check("master");
}

#[test]
fn basic_kit_hits_match() {
    check("kit");
}
