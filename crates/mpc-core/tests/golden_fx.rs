//! Renders every case in fixtures/golden-fx with the core's effects and compares it with
//! term-mpc's render; checks the parameter tables; and proves the effects do not depend on how
//! a block is split into render calls.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use mpc_core::fx::FxCommand;
use mpc_core::fx::compressor::{CompressorPatch, compressor_spec};
use mpc_core::fx::flex_beat::{FlexMode, flex_beat_spec, flex_pads};
use mpc_core::fx::knob::specs::knob_fx_specs;
use mpc_core::fx::pad_specs::pad_fx_specs;
use mpc_core::fx::params::{Curve, EffectSpec};
use mpc_core::fx::settings::FxSettings;
use mpc_core::{BLOCK, Kit, Mixer, PadParams, Sample, read_wav};
use serde_json::Value;

/// Same policy as the voice goldens: libm can differ from V8 by an ulp.
const MAX_ABS: f64 = 1e-6;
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

fn load_sample(dir: &Path, file: &str, rate: u32) -> Sample {
    if file.ends_with(".f32") {
        let x = read_f32(&dir.join(file));
        Sample {
            rate,
            l: x.iter().step_by(2).copied().collect(),
            r: x.iter().skip(1).step_by(2).copied().collect(),
        }
    } else {
        read_wav(std::fs::File::open(root().join(file)).unwrap()).unwrap()
    }
}

enum Action {
    Fx(FxCommand),
    Load(String),
}

struct Case {
    name: String,
    doc: Value,
    frames: usize,
    rate: u32,
    dir: PathBuf,
    /// (frame, pad, velocity or None for a release), in file order.
    events: Vec<(usize, usize, Option<u8>)>,
    commands: Vec<(usize, Action)>,
    ticks: Vec<f64>,
    /// Pad parameter changes (voice goldens) applied at a block start.
    changes: Vec<(usize, usize, PadParams)>,
    want: Vec<f32>,
}

fn num(v: &Value) -> f64 {
    v.as_f64().unwrap()
}

fn idx(v: &Value) -> usize {
    v.as_u64().unwrap() as usize
}

fn action(c: &Value) -> Action {
    let b = |k: &str| c[k].as_bool().unwrap();
    let cmd = match c["type"].as_str().unwrap() {
        "knobFx.load" => return Action::Load(c["name"].as_str().unwrap().to_string()),
        "padFx.down" => FxCommand::PadFxDown {
            pad: idx(&c["pad"]),
            pressure: c["pressure"].as_f64().unwrap_or(1.0),
        },
        "padFx.pressure" => FxCommand::PadFxPressure {
            pad: idx(&c["pad"]),
            pressure: num(&c["pressure"]),
        },
        "padFx.up" => FxCommand::PadFxUp {
            pad: idx(&c["pad"]),
        },
        "padFx.param" => FxCommand::PadFxParam {
            pad: idx(&c["pad"]),
            index: idx(&c["index"]),
            value: num(&c["value"]),
        },
        "padFx.latch" => FxCommand::PadFxLatch(b("on")),
        "padFx.unlatch" => FxCommand::PadFxUnlatch {
            pad: idx(&c["pad"]),
        },
        "knobFx.param" => FxCommand::KnobFxParam {
            index: idx(&c["index"]),
            value: num(&c["value"]),
        },
        "knobFx.on" => FxCommand::KnobFxOn(b("on")),
        "knobFx.bypass" => FxCommand::KnobFxBypass(b("bypass")),
        "knobFx.pad" => FxCommand::KnobFxPad {
            pad: idx(&c["pad"]),
            on: c["on"].as_bool(),
        },
        "knobFx.all" => FxCommand::KnobFxAll(c["on"].as_bool() != Some(false)),
        "flex.pad" => FxCommand::FlexPad(idx(&c["pad"])),
        "flex.mode" => FxCommand::FlexMode(FlexMode::parse(c["mode"].as_str().unwrap()).unwrap()),
        "flex.quantize" => FxCommand::FlexQuantize(b("on")),
        "flex.mix" => FxCommand::FlexMix(num(&c["value"])),
        "comp.set" => FxCommand::Compressor(CompressorPatch {
            bypass: c["bypass"].as_bool(),
            color: c["color"].as_bool(),
            attack: c["attack"].as_f64(),
            release: c["release"].as_f64(),
            amount: c["amount"].as_f64(),
            in_boost: c["inBoost"].as_f64(),
        }),
        other => panic!("unknown command {other}"),
    };
    Action::Fx(cmd)
}

fn load_case(dir: &Path, name: &str, rate: u32) -> Case {
    let doc: Value = serde_json::from_str(
        &std::fs::read_to_string(dir.join(format!("cases/{name}.json"))).unwrap(),
    )
    .unwrap();
    let events = doc["events"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| {
            let vel =
                (e["up"].as_bool() != Some(true)).then(|| e["vel"].as_u64().unwrap_or(127) as u8);
            (idx(&e["frame"]), idx(&e["pad"]), vel)
        })
        .collect();
    let commands = doc["commands"]
        .as_array()
        .map_or(&[][..], Vec::as_slice)
        .iter()
        .map(|c| (idx(&c["frame"]), action(&c["cmd"])))
        .collect();
    let ticks = doc["ticks"]
        .as_array()
        .map_or(&[][..], Vec::as_slice)
        .iter()
        .map(num)
        .collect();
    let mut raw_pads = doc["pads"].clone();
    let mut changes = Vec::new();
    for c in doc["changes"].as_array().map_or(&[][..], Vec::as_slice) {
        let pad = idx(&c["pad"]);
        let raw = &mut raw_pads[pad.to_string()];
        for (k, v) in c["set"].as_object().unwrap() {
            raw[k] = v.clone();
        }
        changes.push((idx(&c["frame"]), pad, PadParams::from_json(raw)));
    }
    Case {
        changes,
        name: name.to_string(),
        frames: idx(&doc["frames"]),
        want: read_f32(&dir.join(format!("cases/{name}.f32"))),
        doc,
        rate,
        dir: dir.to_path_buf(),
        events,
        commands,
        ticks,
    }
}

fn mixer(case: &Case) -> Mixer {
    let doc = &case.doc;
    let mut kit = Kit {
        name: case.name.clone(),
        bpm: num(&doc["bpm"]),
        volume_db: num(&doc["kitVolumeDb"]),
        ..Kit::default()
    };
    for (id, file) in doc["samples"].as_object().unwrap() {
        kit.samples.push(Arc::new(load_sample(
            &case.dir,
            file.as_str().unwrap(),
            case.rate,
        )));
        kit.sample_names.push(id.clone());
    }
    for (pad, raw) in doc["pads"].as_object().unwrap() {
        let mut p = PadParams::from_json(raw);
        let id = raw["sample"].as_str().unwrap();
        p.sample = kit.sample_names.iter().position(|n| n == id);
        kit.pads[pad.parse::<usize>().unwrap()] = p;
    }
    let mut m = Mixer::new(kit, case.rate);
    m.set_main_volume(num(&doc["mainVolume"]));
    let settings = FxSettings::from_project(doc.get("fx").unwrap_or(&Value::Null));
    m.install_fx().apply_settings(&settings);
    m
}

/// Renders the case, cutting render calls at every event, every block start and every `steps`
/// boundary (cycled); commands and the transport apply at block starts.
fn render(case: &Case, steps: &[usize]) -> (Vec<f32>, Vec<f32>) {
    let mut m = mixer(case);
    let n = case.frames;
    let (mut l, mut r) = (vec![0.0; n], vec![0.0; n]);
    let mut at = 0;
    let mut step = 0;
    let mut ragged = steps.first().copied().unwrap_or(n);
    while at < n {
        if at % BLOCK == 0 {
            let fx = m.fx_mut().unwrap();
            if let Some(&t) = case.ticks.get(at / BLOCK) {
                fx.set_transport(true, t);
            }
            for (_, pad, p) in case.changes.iter().filter(|c| c.0 == at) {
                let mut p = p.clone();
                p.sample = m.kit().pads[*pad].sample;
                m.set_pad(*pad, p);
            }
            for (_, a) in case.commands.iter().filter(|c| c.0 == at) {
                match a {
                    Action::Fx(c) => m.fx_mut().unwrap().apply(*c),
                    Action::Load(name) => assert!(m.fx_mut().unwrap().load_knob_fx(name)),
                }
            }
        }
        for &(_, pad, vel) in case.events.iter().filter(|e| e.0 == at) {
            match vel {
                Some(v) => {
                    m.trigger(pad, v);
                }
                None => m.release(pad),
            }
        }
        let mut next = ((at / BLOCK) + 1) * BLOCK;
        if let Some(e) = case.events.iter().map(|e| e.0).filter(|&f| f > at).min() {
            next = next.min(e);
        }
        if !steps.is_empty() {
            next = next.min(ragged);
        }
        let next = next.min(n);
        m.render(&mut l[at..next], &mut r[at..next]);
        at = next;
        if !steps.is_empty() && at >= ragged {
            step += 1;
            ragged = at + steps[step % steps.len()];
        }
    }
    (l, r)
}

fn compare(l: &[f32], r: &[f32], want: &[f32]) -> (f64, f64, Option<(usize, f32, f32)>) {
    assert_eq!(want.len(), l.len() * 2, "render length");
    let (mut max, mut sum, mut first) = (0f64, 0.0, None);
    for (i, (&a, &b)) in l.iter().zip(r).enumerate() {
        for (ch, got) in [(0, a), (1, b)] {
            let w = want[i * 2 + ch];
            let e = (got as f64 - w as f64).abs();
            if e > MAX_ABS && first.is_none() {
                first = Some((i, got, w));
            }
            max = max.max(e);
            sum += e * e;
        }
    }
    (max, (sum / want.len() as f64).sqrt(), first)
}

fn index(dir: &str) -> (PathBuf, u32, Vec<String>) {
    let dir = root().join(dir);
    let index: Value =
        serde_json::from_str(&std::fs::read_to_string(dir.join("index.json")).unwrap()).unwrap();
    assert_eq!(index["block"].as_u64(), Some(BLOCK as u64));
    let rate = index["sampleRate"].as_u64().unwrap() as u32;
    let names = index["cases"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["name"].as_str().unwrap().to_string())
        .collect();
    (dir, rate, names)
}

fn check(dir: &str, prefixes: &[&str]) {
    let (dir, rate, names) = index(dir);
    let mut failures = Vec::new();
    let mut ran = 0;
    for name in names
        .iter()
        .filter(|n| prefixes.iter().any(|p| n.starts_with(p)))
    {
        let case = load_case(&dir, name, rate);
        let (l, r) = render(&case, &[]);
        let (max, rms, first) = compare(&l, &r, &case.want);
        ran += 1;
        println!("{name:<34} max {max:.3e}  rms {rms:.3e}");
        if max > MAX_ABS || rms > MAX_RMS {
            let at = first.map_or("-".into(), |(i, g, w)| {
                format!("frame {i}: core {g} term-mpc {w}")
            });
            failures.push(format!(
                "{name}: max {max:.3e} rms {rms:.3e}, first over at {at}"
            ));
        }
    }
    assert!(ran > 0, "no cases for {prefixes:?}");
    assert!(failures.is_empty(), "\n{}", failures.join("\n"));
}

const GROUPS: [&str; 6] = ["knob_", "pad_", "flex_", "comp_", "sync_", "chain_"];

#[test]
fn every_fx_case_belongs_to_a_group() {
    let (_, _, names) = index("fixtures/golden-fx");
    assert!(names.len() >= 150, "{} cases", names.len());
    let loose: Vec<_> = names
        .iter()
        .filter(|n| !GROUPS.iter().any(|g| n.starts_with(g)))
        .collect();
    assert!(loose.is_empty(), "ungrouped cases: {loose:?}");
}

#[test]
fn knob_fx_bus_and_every_knob_effect_match() {
    check("fixtures/golden-fx", &["knob_"]);
}

#[test]
fn pad_fx_match() {
    check("fixtures/golden-fx", &["pad_"]);
}

#[test]
fn flex_beat_matches() {
    check("fixtures/golden-fx", &["flex_"]);
}

#[test]
fn compressor_matches() {
    check("fixtures/golden-fx", &["comp_"]);
}

#[test]
fn transport_synced_effects_and_chains_match() {
    check("fixtures/golden-fx", &["sync_", "chain_"]);
}

/// term-mpc checks every voice golden is unchanged with its effects installed and idle.
#[test]
fn voice_goldens_are_unchanged_with_effects_installed() {
    check("fixtures/golden", &[""]);
}

/// Any split of a block into render calls gives the same samples as whole blocks.
#[test]
fn ragged_render_calls_match_whole_blocks() {
    let (dir, rate, names) = index("fixtures/golden-fx");
    let mut failures = Vec::new();
    for name in &names {
        let case = load_case(&dir, name, rate);
        let (wl, wr) = render(&case, &[]);
        let (gl, gr) = render(&case, &[1, 7, 100, 333, 64, 2]);
        if wl != gl || wr != gr {
            let i = (0..wl.len())
                .find(|&i| wl[i] != gl[i] || wr[i] != gr[i])
                .unwrap();
            failures.push(format!("{name}: first difference at frame {i}"));
        }
    }
    assert!(failures.is_empty(), "\n{}", failures.join("\n"));
}

fn same_spec(ours: &EffectSpec, theirs: &Value, choices_too: bool) -> Result<(), String> {
    let n = ours.name;
    if theirs["name"].as_str() != Some(n) {
        return Err(format!("{n}: name {}", theirs["name"]));
    }
    let params = theirs["params"].as_array().unwrap();
    if params.len() != ours.params.len() {
        return Err(format!("{n}: {} parameters", params.len()));
    }
    for (k, (p, t)) in ours.params.iter().zip(params).enumerate() {
        let (Some(p), false) = (p, t.is_null()) else {
            if p.is_none() && t.is_null() {
                continue;
            }
            return Err(format!("{n} {k}: presence"));
        };
        let curve = match p.curve {
            Curve::Linear => "linear",
            Curve::Exp => "exp",
            Curve::Choice => "choice",
        };
        let fields_ok = t["label"].as_str() == Some(p.label)
            && t["min"].as_f64() == Some(p.min)
            && t["max"].as_f64() == Some(p.max)
            && t["default"].as_f64().map(f64::to_bits) == Some(p.default.to_bits())
            && t["unit"].as_str() == Some(p.unit)
            && t["decimals"].as_u64() == Some(p.decimals as u64)
            && t["curve"].as_str() == Some(curve)
            && t["minInf"].as_bool().unwrap_or(false) == p.min_inf
            && t["maxInf"].as_bool().unwrap_or(false) == p.max_inf;
        if !fields_ok {
            return Err(format!("{n} {k}: {t} vs {p:?}"));
        }
        let list = |v: &Value| -> Option<Vec<String>> {
            v.as_array()
                .map(|a| a.iter().map(|s| s.as_str().unwrap().to_string()).collect())
        };
        let ours_choices = p
            .choices
            .map(|c| c.iter().map(|s| s.to_string()).collect::<Vec<_>>());
        let theirs_choices = list(&t["choices"]);
        let choices_ok = if choices_too {
            ours_choices == theirs_choices
        } else {
            ours_choices.map(|c| c.len()) == theirs_choices.map(|c| c.len())
        };
        let sync_ok = match p.sync {
            None => t["sync"].is_null(),
            Some((param, c)) => {
                t["sync"]["param"].as_u64() == Some(param as u64)
                    && list(&t["sync"]["choices"])
                        == Some(c.iter().map(|s| s.to_string()).collect())
            }
        };
        if !choices_ok || !sync_ok {
            return Err(format!("{n} {k}: choices or sync"));
        }
    }
    Ok(())
}

#[test]
fn parameter_tables_match_term_mpc() {
    let specs: Value = serde_json::from_str(
        &std::fs::read_to_string(root().join("fixtures/golden-fx/specs.json")).unwrap(),
    )
    .unwrap();
    let mut errors = Vec::new();
    let knob = knob_fx_specs();
    assert_eq!(knob.len(), specs["knobFx"].as_array().unwrap().len());
    for (ours, theirs) in knob.iter().zip(specs["knobFx"].as_array().unwrap()) {
        // The Vintage Emulator's type list is renamed here; its length and indices are kept.
        let names_too = ours.name != "Vintage Emulator";
        errors.extend(same_spec(ours, theirs, names_too).err());
    }
    let pad = pad_fx_specs();
    assert_eq!(pad.len(), specs["padFx"].as_array().unwrap().len());
    for (ours, theirs) in pad.iter().zip(specs["padFx"].as_array().unwrap()) {
        errors.extend(same_spec(ours, theirs, true).err());
    }
    errors.extend(same_spec(&compressor_spec(), &specs["compressor"][0], true).err());
    errors.extend(same_spec(&flex_beat_spec(), &specs["flexBeat"][0], true).err());
    let theirs: Vec<&str> = specs["flexPads"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap())
        .collect();
    assert_eq!(flex_pads().to_vec(), theirs);
    assert!(errors.is_empty(), "\n{}", errors.join("\n"));
}

fn same_json(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => x.as_f64() == y.as_f64(),
        (Value::Array(x), Value::Array(y)) => {
            x.len() == y.len() && x.iter().zip(y).all(|(p, q)| same_json(p, q))
        }
        (Value::Object(x), Value::Object(y)) => {
            x.len() == y.len()
                && x.iter()
                    .all(|(k, v)| y.get(k).is_some_and(|w| same_json(v, w)))
        }
        _ => a == b,
    }
}

/// The settings a project stores read back and write out exactly as term-mpc wrote them.
#[test]
fn settings_write_back_as_term_mpc_wrote_them() {
    let (dir, _, names) = index("fixtures/golden-fx");
    let mut failures = Vec::new();
    for name in &names {
        let doc: Value = serde_json::from_str(
            &std::fs::read_to_string(dir.join(format!("cases/{name}.json"))).unwrap(),
        )
        .unwrap();
        let fx = &doc["fx"];
        assert!(fx.is_object(), "{name}: no fx settings");
        let written = Value::Object(
            FxSettings::from_project(fx)
                .to_project()
                .into_iter()
                .map(|(k, v)| (k.to_string(), v))
                .collect(),
        );
        if !same_json(&written, fx) {
            failures.push(format!("{name}: wrote {written}\nterm-mpc {fx}"));
        }
    }
    assert!(failures.is_empty(), "\n{}", failures.join("\n"));
}
