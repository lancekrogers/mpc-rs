//! term-mpc's migration of its version 1 and 2 state files to a version 3 project.

use serde_json::Value;

use super::{LibraryEntry, Map, Metronome, NoteEvent, Project};
use crate::pad::FilterType;
use crate::params::{clamp_volume_db, js_round};
use crate::timing::PPQ;

const V2_PADS: usize = 16;
const V2_SEQS: usize = 8;
const V2_STEP_TICKS: u32 = PPQ / 4;
/// Keys the old app kept at the top level; they move into `app`.
const APP_KEYS: [&str; 3] = ["introSeen", "inputIndex", "inputName"];

/// Hardware pad number (1 = bottom left) of a top-left-first grid index 0..15.
fn grid_to_pad(grid: usize) -> usize {
    (3 - grid / 4) * 4 + grid % 4 + 1
}

/// A library id from a file path: its base name without extension, made unique.
pub fn library_id(path: &str, taken: &mut Vec<String>) -> String {
    let file = path.rsplit('/').next().unwrap_or("sample");
    let stem = match file.rfind('.') {
        Some(i) if i + 1 < file.len() => &file[..i],
        _ => file,
    };
    let base = if stem.is_empty() { "sample" } else { stem };
    let mut id = base.to_string();
    let mut n = 2;
    while taken.contains(&id) {
        id = format!("{base}-{n}");
        n += 1;
    }
    taken.push(id.clone());
    id
}

fn row<'a>(kit: &'a Map, key: &str) -> &'a [Value] {
    kit.get(key)
        .and_then(Value::as_array)
        .map_or(&[], Vec::as_slice)
}

fn n(v: Option<&Value>, fallback: f64) -> f64 {
    v.and_then(Value::as_f64)
        .filter(|x| x.is_finite())
        .unwrap_or(fallback)
}

fn gain_to_db(gain: f64) -> f64 {
    if gain <= 0.0 {
        f64::NEG_INFINITY
    } else {
        20.0 * gain.log10()
    }
}

fn cutoff_value(hz: f64) -> f64 {
    ((127.0 * (hz.max(20.0) / 20.0).ln()) / 1000f64.ln()).clamp(0.0, 127.0)
}

pub(super) fn v2(raw: &Map) -> Project {
    let mut p = Project::new("Untitled");
    p.migrated = true;
    let mut taken = Vec::new();
    let paths: &[Value] = raw
        .get("library")
        .and_then(Value::as_array)
        .map_or(&[], Vec::as_slice);
    let ids: Vec<Option<String>> = paths
        .iter()
        .map(|v| v.as_str().map(|s| library_id(s, &mut taken)))
        .collect();
    for (v, id) in paths.iter().zip(&ids) {
        if let (Some(path), Some(id)) = (v.as_str(), id) {
            p.library.push(LibraryEntry::new(id, path));
        }
    }

    let empty = Map::new();
    let mut kit = raw
        .get("kit")
        .and_then(Value::as_object)
        .unwrap_or(&empty)
        .clone();
    let first = |key: &str| -> Value {
        raw.get(key)
            .and_then(Value::as_array)
            .and_then(|a| a.first())
            .filter(|v| v.is_array())
            .cloned()
            .unwrap_or(Value::Array(Vec::new()))
    };
    if raw.get("version").and_then(Value::as_f64) == Some(1.0)
        && raw.get("pads").is_some_and(Value::is_array)
    {
        kit = Map::new();
        kit.insert("pads".into(), first("pads"));
        kit.insert("mute".into(), first("mute"));
        kit.insert("level".into(), first("vel"));
    }
    for g in 0..V2_PADS {
        let pad = &mut p.pads[grid_to_pad(g) - 1];
        if let Some(index) = row(&kit, "pads").get(g).and_then(Value::as_f64)
            && !ids.is_empty()
        {
            let len = ids.len() as f64;
            let i = ((js_round(index) % len) + len) % len;
            if let Some(id) = &ids[i as usize] {
                pad.sample = Some(id.clone());
            }
        }
        let start = n(row(&kit, "start").get(g), 0.0).clamp(0.0, 1.0);
        let end = n(row(&kit, "end").get(g), 1.0).clamp(0.0, 1.0);
        let q = &mut pad.params;
        q.start = start.min(end);
        q.end = start.max(end);
        q.semi = js_round(((n(row(&kit, "tune").get(g), 0.5) - 0.5) * 24.0).clamp(-24.0, 24.0));
        let filter = n(row(&kit, "filter").get(g), 1.0).clamp(0.0, 1.0);
        if filter < 0.995 {
            q.filter_type = FilterType::Lpf2;
            q.cutoff = js_round(cutoff_value(200.0 * 2f64.powf(filter * 6.6439)));
        }
        let level = n(row(&kit, "level").get(g), 1.0).clamp(0.0, 4.0);
        q.volume_db = clamp_volume_db(js_round(gain_to_db(level) * 10.0) / 10.0);
        let is_true = |key: &str| row(&kit, key).get(g) == Some(&Value::Bool(true));
        q.mute = is_true("mute");
        q.reverse = is_true("reverse");
        q.note_on = is_true("noteOn");
    }

    p.bpm = n(raw.get("bpm"), 120.0).clamp(30.0, 300.0);
    p.rt_swing = (50.0 + n(raw.get("swing"), 0.0) * 50.0).clamp(50.0, 75.0);
    p.metronome = if raw.get("metronome") == Some(&Value::Bool(true)) {
        Metronome::On
    } else {
        Metronome::Off
    };
    let mut record = Map::new();
    if raw.get("recLength").and_then(Value::as_str) == Some("seq") {
        record.insert("length".into(), "seq".into());
    }
    if let Some(name) = raw.get("inputName").and_then(Value::as_str) {
        record.insert("source".into(), name.into());
    }
    if !record.is_empty() {
        p.rest.insert("record".into(), Value::Object(record));
    }

    let pattern_len = n(raw.get("patternLen"), 16.0);
    let bars = (pattern_len / 16.0).ceil().max(1.0) as u32;
    let grids: &[Value] = raw
        .get("patterns")
        .and_then(Value::as_array)
        .or_else(|| raw.get("seq").and_then(Value::as_array))
        .map_or(&[], Vec::as_slice);
    for (s, seq) in p.sequences.iter_mut().enumerate() {
        seq.bpm = p.bpm;
        if s >= V2_SEQS {
            continue;
        }
        seq.bars = bars;
        let Some(grid) = grids.get(s).and_then(Value::as_array) else {
            continue;
        };
        for (g, steps) in grid.iter().take(V2_PADS).enumerate() {
            let Some(steps) = steps.as_array() else {
                continue;
            };
            let count = steps.len().min(bars as usize * 16);
            for (i, step) in steps.iter().take(count).enumerate() {
                if step == &Value::Bool(true) {
                    let tick = i as u32 * V2_STEP_TICKS;
                    let pad = (grid_to_pad(g) - 1) as u8;
                    seq.events
                        .push(NoteEvent::new(tick, pad, 100, V2_STEP_TICKS));
                }
            }
        }
        seq.events.sort_by_key(|e| e.tick);
    }
    if let Some(chain) = raw.get("chain").and_then(Value::as_array) {
        p.song = chain
            .iter()
            .filter_map(Value::as_f64)
            .filter(|s| s.fract() == 0.0 && *s >= 0.0 && *s < V2_SEQS as f64)
            .map(|s| s as usize)
            .collect();
    }
    let app: Map = match raw.get("app").and_then(Value::as_object) {
        Some(app) => app.clone(),
        None => APP_KEYS
            .iter()
            .filter_map(|k| raw.get(*k).map(|v| (k.to_string(), v.clone())))
            .collect(),
    };
    p.app = Some(app);
    // term-mpc validates the migrated project as it validates any file.
    let mut out = super::read::v3(&super::write::project_map(&p));
    out.migrated = true;
    out
}
