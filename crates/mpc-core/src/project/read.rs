use serde_json::Value;

use super::{
    AutoEvent, AutoParam, BpmMode, Chop, ChopType, LibraryEntry, MAX_BARS, MAX_SEQUENCE_BARS, Map,
    Metronome, NoteEvent, Pad, Project, ProjectError, SEQUENCE_COUNT, Sequence, migrate,
};
use crate::kit::PAD_COUNT;
use crate::pad::{PadParams, volume};
use crate::params::js_round;
use crate::timing::{Division, PPQ, ticks_per_bar};

/// Top-level keys this module reads into typed fields.
pub(super) const TYPED: [&str; 19] = [
    "version",
    "name",
    "pads",
    "sequences",
    "song",
    "bpm",
    "bpmMode",
    "timeSig",
    "q",
    "swing",
    "rtSwing",
    "recQuantize",
    "metronome",
    "metroVolume",
    "countIn",
    "kitVolumeDb",
    "mainVolume",
    "library",
    "app",
];
pub(super) const PAD_KEYS: [&str; 32] = [
    "sample",
    "start",
    "end",
    "loopPoint",
    "loop",
    "loopLock",
    "reverse",
    "noteOn",
    "mute",
    "volumeDb",
    "pan",
    "ampAttack",
    "ampDecay",
    "ampDecayFrom",
    "velSens",
    "semi",
    "fine",
    "warp",
    "warpMode",
    "beats",
    "poly",
    "muteGroup",
    "padLink",
    "offset",
    "cutoff",
    "reso",
    "filterType",
    "fenvAttack",
    "fenvDecay",
    "fenvDecayFrom",
    "fenvDepth",
    "chop",
];
const CHOP_KEYS: [&str; 4] = ["on", "type", "threshold", "points"];
const SEQ_KEYS: [&str; 4] = ["bars", "bpm", "events", "automation"];
const NOTE_KEYS: [&str; 5] = ["tick", "pad", "vel", "dur", "slice"];
const AUTO_KEYS: [&str; 4] = ["tick", "pad", "param", "value"];

pub(super) fn num(v: &Value, fallback: f64, lo: f64, hi: f64) -> f64 {
    match v.as_f64() {
        Some(x) if x.is_finite() => x.max(lo).min(hi),
        _ => fallback,
    }
}

pub(super) fn int(v: &Value, fallback: f64, lo: f64, hi: f64) -> f64 {
    js_round(num(v, fallback, lo, hi))
}

fn flag(v: &Value, fallback: bool) -> bool {
    v.as_bool().unwrap_or(fallback)
}

fn extra_of(obj: &Map, known: &[&str]) -> Map {
    obj.iter()
        .filter(|(k, _)| !known.contains(&k.as_str()))
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect()
}

fn boxed_extra(obj: &Map, known: &[&str]) -> Option<Box<Map>> {
    let m = extra_of(obj, known);
    (!m.is_empty()).then(|| Box::new(m))
}

pub(super) fn project(raw: Value) -> Result<Project, ProjectError> {
    let Value::Object(obj) = raw else {
        return Err(ProjectError::NotAnObject);
    };
    if obj.get("version").and_then(Value::as_f64) != Some(3.0) {
        return Ok(migrate::v2(&obj));
    }
    Ok(v3(&obj))
}

pub(super) fn v3(obj: &Map) -> Project {
    let d = Project::new("Untitled");
    let get = |k: &str| obj.get(k).unwrap_or(&Value::Null);
    let ts = get("timeSig").as_array().cloned().unwrap_or_default();
    let ts1 = ts.get(1).and_then(Value::as_f64);
    let den = [2.0, 4.0, 8.0, 16.0]
        .into_iter()
        .find(|d| Some(*d) == ts1)
        .unwrap_or(4.0) as u32;
    let time_sig = [
        int(ts.first().unwrap_or(&Value::Null), 4.0, 1.0, 16.0) as u32,
        den,
    ];
    let library: Vec<LibraryEntry> = get("library")
        .as_array()
        .map(|list| list.iter().filter_map(library_entry).collect())
        .unwrap_or_default();
    let empty = Vec::new();
    let raw_pads = get("pads").as_array().unwrap_or(&empty);
    let mut pads: Vec<Pad> = (0..PAD_COUNT)
        .map(|i| pad(raw_pads.get(i).unwrap_or(&Value::Null)))
        .collect();
    for p in &mut pads {
        if p.sample
            .as_ref()
            .is_some_and(|s| !library.iter().any(|e| e.id() == s))
        {
            p.sample = None;
        }
    }
    let raw_seqs = get("sequences").as_array().unwrap_or(&empty);
    let sequences = (0..SEQUENCE_COUNT)
        .map(|i| sequence(raw_seqs.get(i).unwrap_or(&Value::Null), time_sig))
        .collect();
    let song = get("song")
        .as_array()
        .map(|list| {
            list.iter()
                .filter_map(Value::as_f64)
                .filter(|s| s.fract() == 0.0 && *s >= 0.0 && *s < SEQUENCE_COUNT as f64)
                .map(|s| s as usize)
                .collect()
        })
        .unwrap_or_default();
    let name = match get("name").as_str() {
        Some(s) => utf16_prefix(s, 64),
        None => d.name.clone(),
    };
    Project {
        name: if name.is_empty() {
            d.name.clone()
        } else {
            name
        },
        pads,
        sequences,
        song,
        bpm: num(get("bpm"), d.bpm, 30.0, 300.0),
        bpm_mode: match get("bpmMode").as_str() {
            Some("seq") => BpmMode::Seq,
            Some("gbl") => BpmMode::Gbl,
            _ => d.bpm_mode,
        },
        time_sig,
        q: get("q")
            .as_str()
            .and_then(Division::from_name)
            .unwrap_or(d.q),
        swing: num(get("swing"), d.swing, 50.0, 75.0),
        rt_swing: num(get("rtSwing"), d.rt_swing, 50.0, 75.0),
        rec_quantize: flag(get("recQuantize"), d.rec_quantize),
        metronome: match get("metronome").as_str() {
            Some("on") => Metronome::On,
            Some("record") => Metronome::Record,
            Some("off") => Metronome::Off,
            _ => d.metronome,
        },
        metro_volume: num(get("metroVolume"), d.metro_volume, 0.0, 1.0),
        count_in: flag(get("countIn"), d.count_in),
        kit_volume_db: volume(obj.get("kitVolumeDb"), d.kit_volume_db),
        main_volume: num(get("mainVolume"), d.main_volume, 0.0, 1.0),
        library,
        app: obj
            .get("app")
            .map(|a| a.as_object().cloned().unwrap_or_default()),
        rest: extra_of(obj, &TYPED),
        migrated: false,
    }
}

/// JavaScript `slice(0, n)` counts UTF-16 units; a pair it would split is dropped whole.
fn utf16_prefix(s: &str, n: usize) -> String {
    let mut used = 0;
    s.chars()
        .take_while(|c| {
            used += c.len_utf16();
            used <= n
        })
        .collect()
}

fn library_entry(v: &Value) -> Option<LibraryEntry> {
    LibraryEntry::from_raw(v.as_object()?)
}

pub(super) fn pad(v: &Value) -> Pad {
    let Some(obj) = v.as_object() else {
        return Pad::default();
    };
    Pad {
        sample: obj
            .get("sample")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .map(str::to_string),
        params: PadParams::from_json(v),
        chop: chop(obj.get("chop").unwrap_or(&Value::Null)),
        extra: extra_of(obj, &PAD_KEYS),
    }
}

fn chop(v: &Value) -> Chop {
    let d = Chop::default();
    let Some(obj) = v.as_object() else {
        return d;
    };
    let mut points = match obj.get("points").and_then(Value::as_array) {
        Some(list) => {
            let mut p: Vec<f64> = list
                .iter()
                .filter_map(Value::as_f64)
                .filter(|x| x.is_finite())
                .map(|x| x.clamp(0.0, 1.0))
                .collect();
            p.sort_by(f64::total_cmp);
            p.dedup_by(|b, a| *b <= *a);
            p.truncate(16);
            p
        }
        None => d.points.clone(),
    };
    if points.first() != Some(&0.0) {
        points.insert(0, 0.0);
    }
    points.truncate(16);
    Chop {
        on: flag(obj.get("on").unwrap_or(&Value::Null), d.on),
        kind: match obj.get("type").and_then(Value::as_str) {
            Some("threshold") => ChopType::Threshold,
            Some("regions4") => ChopType::Regions4,
            Some("regions8") => ChopType::Regions8,
            Some("regions16") => ChopType::Regions16,
            Some("manual") => ChopType::Manual,
            _ => d.kind,
        },
        threshold: num(
            obj.get("threshold").unwrap_or(&Value::Null),
            d.threshold,
            0.0,
            100.0,
        ),
        points,
        extra: extra_of(obj, &CHOP_KEYS),
    }
}

/// The last tick an event may sit on: a shortened sequence keeps later events up to 128 bars.
pub(super) fn max_tick(bars: u32, time_sig: [u32; 2]) -> u32 {
    bars.max(MAX_BARS) * ticks_per_bar(time_sig) - 1
}

pub(super) fn sequence(v: &Value, time_sig: [u32; 2]) -> Sequence {
    let d = Sequence::default();
    let Some(obj) = v.as_object() else {
        return d;
    };
    let null = Value::Null;
    let bars = int(
        obj.get("bars").unwrap_or(&null),
        d.bars as f64,
        1.0,
        MAX_SEQUENCE_BARS as f64,
    ) as u32;
    let max = max_tick(bars, time_sig);
    let mut events: Vec<NoteEvent> = obj
        .get("events")
        .and_then(Value::as_array)
        .map(|l| l.iter().filter_map(|e| note(e, max)).collect())
        .unwrap_or_default();
    events.sort_by_key(|e| e.tick);
    let mut automation: Vec<AutoEvent> = obj
        .get("automation")
        .and_then(Value::as_array)
        .map(|l| l.iter().filter_map(|e| auto(e, max)).collect())
        .unwrap_or_default();
    automation.sort_by_key(|e| e.tick);
    Sequence {
        bars,
        bpm: num(obj.get("bpm").unwrap_or(&null), d.bpm, 30.0, 300.0),
        events,
        automation,
        extra: extra_of(obj, &SEQ_KEYS),
    }
}

fn note(v: &Value, max: u32) -> Option<NoteEvent> {
    let obj = v.as_object()?;
    let tick = obj.get("tick")?.as_f64()?;
    obj.get("pad")?.as_f64()?;
    if tick > max as f64 {
        return None;
    }
    let null = Value::Null;
    let g = |k: &str| obj.get(k).unwrap_or(&null);
    let max = max as f64;
    Some(NoteEvent {
        tick: int(g("tick"), 0.0, 0.0, max) as u32,
        pad: int(g("pad"), 0.0, 0.0, (PAD_COUNT - 1) as f64) as u8,
        vel: int(g("vel"), 100.0, 1.0, 127.0) as u8,
        dur: int(g("dur"), (PPQ / 4) as f64, 1.0, max) as u32,
        slice: g("slice")
            .as_f64()
            .map(|_| int(g("slice"), 0.0, 0.0, 15.0) as u8),
        extra: boxed_extra(obj, &NOTE_KEYS),
    })
}

fn auto(v: &Value, max: u32) -> Option<AutoEvent> {
    let obj = v.as_object()?;
    let param = AutoParam::from_name(obj.get("param")?.as_str()?)?;
    obj.get("tick")?.as_f64()?;
    obj.get("pad")?.as_f64()?;
    let value = obj.get("value")?.as_f64().filter(|x| x.is_finite())?;
    let null = Value::Null;
    let g = |k: &str| obj.get(k).unwrap_or(&null);
    Some(AutoEvent {
        tick: int(g("tick"), 0.0, 0.0, max as f64) as u32,
        pad: int(g("pad"), 0.0, 0.0, (PAD_COUNT - 1) as f64) as u8,
        param,
        value,
        extra: boxed_extra(obj, &AUTO_KEYS),
    })
}
