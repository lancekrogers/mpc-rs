use serde_json::Value;

use super::{
    AutoEvent, BpmMode, Chop, ChopType, Map, Metronome, NoteEvent, Pad, Project, Sequence,
};
use crate::pad::{DecayFrom, PadParams, Warp, WarpMode};

/// The order term-mpc writes a project's keys in; `app` always goes last.
const ORDER: [&str; 28] = [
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
    "fullLevel",
    "kitVolumeDb",
    "mainVolume",
    "fader",
    "faderOn",
    "sixteenLevels",
    "knobFx",
    "padFx",
    "flexBeat",
    "compressor",
    "record",
    "takeover",
    "library",
];

/// A number as JavaScript's `JSON.stringify` writes it.
pub fn js_number(x: f64) -> String {
    if x == 0.0 {
        return "0".into();
    }
    let a = x.abs();
    if (1e-6..1e21).contains(&a) {
        return format!("{x}");
    }
    let s = format!("{x:e}");
    match s.split_once('e') {
        Some((m, e)) if !e.starts_with('-') => format!("{m}e+{e}"),
        _ => s,
    }
}

/// Compact JSON as `JSON.stringify` writes it.
pub(super) fn emit(v: &Value, out: &mut String) {
    match v {
        Value::Null => out.push_str("null"),
        Value::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        Value::Number(n) => match (n.as_i64(), n.as_u64()) {
            (Some(i), _) => out.push_str(&i.to_string()),
            (_, Some(u)) => out.push_str(&u.to_string()),
            _ => out.push_str(&js_number(n.as_f64().unwrap_or(0.0))),
        },
        Value::String(s) => string(s, out),
        Value::Array(items) => {
            out.push('[');
            for (i, x) in items.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                emit(x, out);
            }
            out.push(']');
        }
        Value::Object(m) => {
            out.push('{');
            for (i, (k, x)) in m.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                string(k, out);
                out.push(':');
                emit(x, out);
            }
            out.push('}');
        }
    }
}

fn string(s: &str, out: &mut String) {
    out.push_str(&Value::from(s).to_string());
}

/// A finite number as JSON; integers are written without a fraction.
pub(super) fn num(x: f64) -> Value {
    if x.fract() == 0.0 && x.abs() < 9.007_199_254_740_992e15 {
        Value::from(x as i64)
    } else {
        serde_json::Number::from_f64(x).map_or(Value::Null, Value::Number)
    }
}

/// JSON has no -Infinity; term-mpc writes "-inf".
fn db(x: f64) -> Value {
    if x == f64::NEG_INFINITY {
        "-inf".into()
    } else {
        num(x)
    }
}

pub(super) fn project(p: &Project) -> String {
    let mut out = String::new();
    emit(&Value::Object(project_map(p)), &mut out);
    out
}

pub(super) fn project_map(p: &Project) -> Map {
    let mut typed = Map::new();
    typed.insert("version".into(), 3.into());
    typed.insert("name".into(), p.name.clone().into());
    typed.insert(
        "pads".into(),
        p.pads.iter().map(|x| Value::Object(pad(x))).collect(),
    );
    typed.insert(
        "sequences".into(),
        p.sequences
            .iter()
            .map(|s| Value::Object(sequence(s)))
            .collect(),
    );
    typed.insert(
        "song".into(),
        p.song.iter().map(|&s| Value::from(s)).collect(),
    );
    typed.insert("bpm".into(), num(p.bpm));
    let mode = match p.bpm_mode {
        BpmMode::Seq => "seq",
        BpmMode::Gbl => "gbl",
    };
    typed.insert("bpmMode".into(), mode.into());
    typed.insert("timeSig".into(), Value::from(p.time_sig.to_vec()));
    typed.insert("q".into(), p.q.name().into());
    typed.insert("swing".into(), num(p.swing));
    typed.insert("rtSwing".into(), num(p.rt_swing));
    typed.insert("recQuantize".into(), p.rec_quantize.into());
    let metro = match p.metronome {
        Metronome::Off => "off",
        Metronome::On => "on",
        Metronome::Record => "record",
    };
    typed.insert("metronome".into(), metro.into());
    typed.insert("metroVolume".into(), num(p.metro_volume));
    typed.insert("countIn".into(), p.count_in.into());
    typed.insert("kitVolumeDb".into(), db(p.kit_volume_db));
    typed.insert("mainVolume".into(), num(p.main_volume));
    let library = p.library.iter().map(|e| Value::Object(e.raw().clone()));
    typed.insert("library".into(), library.collect());

    let mut out = Map::new();
    for key in ORDER {
        if let Some(v) = typed.remove(key).or_else(|| p.rest.get(key).cloned()) {
            out.insert(key.into(), v);
        }
    }
    for (k, v) in &p.rest {
        if !out.contains_key(k) && k != "app" {
            out.insert(k.clone(), v.clone());
        }
    }
    if let Some(app) = &p.app {
        out.insert("app".into(), Value::Object(app.clone()));
    }
    out
}

fn from(d: DecayFrom) -> &'static str {
    match d {
        DecayFrom::Start => "start",
        DecayFrom::End => "end",
    }
}

pub(super) fn pad_params(m: &mut Map, p: &PadParams) {
    let mut put = |k: &str, v: Value| {
        m.insert(k.into(), v);
    };
    put("start", num(p.start));
    put("end", num(p.end));
    put("loopPoint", num(p.loop_point));
    put("loop", p.looping.into());
    put("loopLock", p.loop_lock.into());
    put("reverse", p.reverse.into());
    put("noteOn", p.note_on.into());
    put("mute", p.mute.into());
    put("volumeDb", db(p.volume_db));
    put("pan", num(p.pan));
    put("ampAttack", num(p.amp_attack));
    put("ampDecay", num(p.amp_decay));
    put("ampDecayFrom", from(p.amp_decay_from).into());
    put("velSens", num(p.vel_sens));
    put("semi", num(p.semi));
    put("fine", num(p.fine));
    let warp = match p.warp {
        Warp::Off => "off".into(),
        Warp::Seq => "seq".into(),
        Warp::Percent(x) => num(x),
    };
    put("warp", warp);
    let mode = match p.warp_mode {
        WarpMode::Stretch => "stretch",
        WarpMode::Pitch => "pitch",
    };
    put("warpMode", mode.into());
    put("beats", num(p.beats));
    put("poly", if p.mono { "mono" } else { "poly" }.into());
    put("muteGroup", p.mute_group.into());
    put("padLink", p.pad_link.into());
    put("offset", num(p.offset));
    put("cutoff", num(p.cutoff));
    put("reso", num(p.reso));
    put("filterType", p.filter_type.name().into());
    put("fenvAttack", num(p.fenv_attack));
    put("fenvDecay", num(p.fenv_decay));
    put("fenvDecayFrom", from(p.fenv_decay_from).into());
    put("fenvDepth", num(p.fenv_depth));
}

fn pad(p: &Pad) -> Map {
    let mut m = Map::new();
    m.insert(
        "sample".into(),
        p.sample.clone().map_or(Value::Null, Value::from),
    );
    pad_params(&mut m, &p.params);
    m.insert("chop".into(), Value::Object(chop(&p.chop)));
    extend(&mut m, &p.extra);
    m
}

fn chop(c: &Chop) -> Map {
    let kind = match c.kind {
        ChopType::Threshold => "threshold",
        ChopType::Regions4 => "regions4",
        ChopType::Regions8 => "regions8",
        ChopType::Regions16 => "regions16",
        ChopType::Manual => "manual",
    };
    let mut m = Map::new();
    m.insert("on".into(), c.on.into());
    m.insert("type".into(), kind.into());
    m.insert("threshold".into(), num(c.threshold));
    m.insert("points".into(), c.points.iter().map(|&x| num(x)).collect());
    extend(&mut m, &c.extra);
    m
}

fn sequence(s: &Sequence) -> Map {
    let mut m = Map::new();
    m.insert("bars".into(), s.bars.into());
    m.insert("bpm".into(), num(s.bpm));
    m.insert("events".into(), s.events.iter().map(note).collect());
    m.insert("automation".into(), s.automation.iter().map(auto).collect());
    extend(&mut m, &s.extra);
    m
}

fn note(e: &NoteEvent) -> Value {
    let mut m = Map::new();
    m.insert("tick".into(), e.tick.into());
    m.insert("pad".into(), e.pad.into());
    m.insert("vel".into(), e.vel.into());
    m.insert("dur".into(), e.dur.into());
    if let Some(s) = e.slice {
        m.insert("slice".into(), s.into());
    }
    if let Some(x) = &e.extra {
        extend(&mut m, x);
    }
    Value::Object(m)
}

fn auto(e: &AutoEvent) -> Value {
    let mut m = Map::new();
    m.insert("tick".into(), e.tick.into());
    m.insert("pad".into(), e.pad.into());
    m.insert("param".into(), e.param.name().into());
    m.insert("value".into(), num(e.value));
    if let Some(x) = &e.extra {
        extend(&mut m, x);
    }
    Value::Object(m)
}

fn extend(m: &mut Map, extra: &Map) {
    for (k, v) in extra {
        if !m.contains_key(k) {
            m.insert(k.clone(), v.clone());
        }
    }
}
