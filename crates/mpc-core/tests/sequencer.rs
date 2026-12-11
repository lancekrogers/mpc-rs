//! Replays every case in fixtures/sessions and compares it with term-mpc: the audio within the
//! golden tolerance, recorded edits and transport state exactly.

use std::io::Cursor;
use std::path::{Path, PathBuf};

use mpc_core::player::render_sequence;
use mpc_core::project::{AutoParam, BpmMode, Metronome, Project, Sequence};
use mpc_core::seq::{Edit, Recorded, SeqData};
use mpc_core::timing::Division;
use mpc_core::{BLOCK, Kit, Player};
use serde_json::Value;

const MAX_ABS: f64 = 1e-6;
const MAX_RMS: f64 = 1e-7;
const RATE: u32 = 44_100;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn dir() -> PathBuf {
    root().join("fixtures/sessions")
}

/// Raw interleaved f32 as a float WAV, so the kit loads it like any sample.
fn f32_wav(bytes: &[u8]) -> Vec<u8> {
    let spec = hound::WavSpec {
        channels: 2,
        sample_rate: RATE,
        bits_per_sample: 32,
        sample_format: hound::SampleFormat::Float,
    };
    let mut out = Cursor::new(Vec::new());
    let mut w = hound::WavWriter::new(&mut out, spec).unwrap();
    for b in bytes.as_chunks::<4>().0 {
        w.write_sample(f32::from_le_bytes(*b)).unwrap();
    }
    w.finalize().unwrap();
    out.into_inner()
}

fn load(path: &str) -> std::io::Result<Vec<u8>> {
    let bytes = std::fs::read(root().join(path))?;
    Ok(if path.ends_with(".f32") {
        f32_wav(&bytes)
    } else {
        bytes
    })
}

/// Runs of silent frames are not stored: [zeros u32][n u32][n stereo f32 frames], repeated.
fn decode(bytes: &[u8], frames: usize) -> Vec<f32> {
    let mut out = Vec::with_capacity(frames * 2);
    let mut i = 0;
    let u32_at = |i: usize| u32::from_le_bytes(bytes[i..i + 4].try_into().unwrap()) as usize;
    while i < bytes.len() {
        let (zeros, n) = (u32_at(i), u32_at(i + 4));
        out.resize(out.len() + zeros * 2, 0.0);
        for k in 0..n * 2 {
            let at = i + 8 + k * 4;
            out.push(f32::from_le_bytes(bytes[at..at + 4].try_into().unwrap()));
        }
        i += 8 + n * 8;
    }
    out.resize(frames * 2, 0.0);
    out
}

fn config_with(player: &Player, c: &Value) -> mpc_core::seq::SeqConfig {
    let mut cfg = player.seq().config().clone();
    cfg.count_in_always_clicks = true;
    let f = |k: &str| c.get(k);
    if let Some(v) = f("bpm").and_then(Value::as_f64) {
        cfg.bpm = v;
    }
    if let Some(v) = f("bpmMode").and_then(Value::as_str) {
        cfg.bpm_mode = if v == "seq" {
            BpmMode::Seq
        } else {
            BpmMode::Gbl
        };
    }
    if let Some(v) = f("q").and_then(Value::as_str) {
        cfg.q = Division::from_name(v).unwrap();
    }
    if let Some(v) = f("rtSwing").and_then(Value::as_f64) {
        cfg.rt_swing = v;
    }
    if let Some(v) = f("swing").and_then(Value::as_f64) {
        cfg.swing = v;
    }
    if let Some(v) = f("recQuantize").and_then(Value::as_bool) {
        cfg.rec_quantize = v;
    }
    if let Some(v) = f("countIn").and_then(Value::as_bool) {
        cfg.count_in = v;
    }
    if let Some(v) = f("metroVolume").and_then(Value::as_f64) {
        cfg.metro_volume = v;
    }
    if let Some(v) = f("recOffset").and_then(Value::as_f64) {
        cfg.rec_offset = v;
    }
    if let Some(v) = f("metronome").and_then(Value::as_str) {
        cfg.metronome = match v {
            "on" => Metronome::On,
            "record" => Metronome::Record,
            _ => Metronome::Off,
        };
    }
    cfg
}

fn apply(player: &mut Player, project: &Project, cmd: &Value) {
    let pad = || cmd["pad"].as_u64().unwrap() as usize;
    match cmd["type"].as_str().unwrap() {
        "play" => player.play(
            cmd["sequence"].as_u64().map(|s| s as usize),
            cmd["continue"].as_bool() == Some(true),
            cmd["once"].as_bool() == Some(true),
        ),
        "stop" => player.stop(),
        "record" => player.record(cmd["on"].as_bool()),
        "padDown" => player.hit(pad(), cmd["vel"].as_u64().unwrap() as u8),
        "padUp" => player.release(pad()),
        "selectSequence" => player.select(cmd["index"].as_u64().unwrap() as usize),
        "seqRecall" => player.recall(),
        "eraseHold" => player.erase_hold(pad(), cmd["on"].as_bool() == Some(true)),
        "bpm" => player.set_bpm(cmd["bpm"].as_f64().unwrap()),
        "locate" => player.locate(cmd["tick"].as_f64(), cmd["delta"].as_f64()),
        "noteRepeat" => player.note_repeat(
            cmd["on"].as_bool() == Some(true),
            cmd["division"].as_str().and_then(Division::from_name),
        ),
        "automate" => player.automate(
            pad(),
            AutoParam::from_name(cmd["param"].as_str().unwrap()).unwrap(),
            cmd["value"].as_f64().unwrap(),
        ),
        "seqConfig" => {
            let cfg = config_with(player, cmd);
            player.configure(cfg);
        }
        "setSequence" => {
            let s = Sequence::from_json(&cmd["sequence"], player.seq().config().time_sig);
            let index = cmd["index"].as_u64().unwrap() as usize;
            let old = player.set_sequence(
                index,
                Box::new(SeqData::from_sequence(&s)),
                cmd["seen"].as_u64(),
            );
            drop(old);
        }
        other => panic!("unknown command {other}"),
    }
    let _ = project;
}

fn term_event(e: &Value) -> String {
    let b = e["block"].as_u64().unwrap();
    let n = e["n"].as_u64().unwrap();
    let seq = e["seq"].as_u64().unwrap();
    match e["type"].as_str().unwrap() {
        "note" => format!(
            "b{b} n{n} note s{seq} t{} p{} v{} d{} sl{}",
            e["tick"], e["pad"], e["vel"], e["dur"], e["slice"]
        ),
        "auto" => format!(
            "b{b} n{n} auto s{seq} t{} p{} {} {}",
            e["tick"],
            e["pad"],
            e["param"].as_str().unwrap(),
            e["value"].as_f64().unwrap()
        ),
        "erase" => format!("b{b} n{n} erase s{seq} p{} t{}", e["pad"], e["ticks"]),
        t => panic!("event {t}"),
    }
}

fn our_events(block: usize, got: &[Recorded], out: &mut Vec<String>) {
    let mut i = 0;
    while i < got.len() {
        let r = got[i];
        let (b, n, seq) = (block, r.n, r.seq);
        match r.edit {
            Edit::Note(x) => {
                let slice = x.slice.map_or("null".to_string(), |s| s.to_string());
                out.push(format!(
                    "b{b} n{n} note s{seq} t{} p{} v{} d{} sl{slice}",
                    x.tick, x.pad, x.vel, x.dur
                ));
            }
            Edit::Auto(a) => out.push(format!(
                "b{b} n{n} auto s{seq} t{} p{} {} {}",
                a.tick,
                a.pad,
                a.param.name(),
                a.value
            )),
            Edit::Erase { pad, .. } => {
                let mut ticks = Vec::new();
                while i < got.len()
                    && let Edit::Erase { pad: p, tick } = got[i].edit
                    && p == pad
                    && got[i].n == n
                {
                    ticks.push(tick.to_string());
                    i += 1;
                }
                out.push(format!(
                    "b{b} n{n} erase s{seq} p{pad} t[{}]",
                    ticks.join(",")
                ));
                continue;
            }
        }
        i += 1;
    }
}

struct Outcome {
    name: String,
    max_abs: f64,
    rms: f64,
    first: Option<(usize, usize, f32, f32)>,
    events: Result<usize, String>,
    states: Result<(), String>,
}

fn run(name: &str) -> Outcome {
    let doc: Value =
        serde_json::from_str(&std::fs::read_to_string(dir().join(format!("{name}.json"))).unwrap())
            .unwrap();
    let json = std::fs::read_to_string(dir().join(format!("{name}.project.json"))).unwrap();
    let project = Project::from_json(&json).unwrap();
    let kit = Kit::from_project(&project, load);
    assert!(kit.missing.is_empty(), "{name}: {:?}", kit.missing);
    let frames = doc["frames"].as_u64().unwrap() as usize;
    let want = decode(
        &std::fs::read(dir().join(format!("{name}.audio"))).unwrap(),
        frames,
    );

    let (l, r, events, states) = if let Some(index) = doc["offline"].as_u64() {
        let (l, r) = render_sequence(kit, &project, index as usize, RATE);
        (l, r, Ok(0), Ok(()))
    } else {
        run_session(&doc, kit, &project, frames)
    };
    assert_eq!(l.len(), frames, "{name}: length");
    let mut out = Outcome {
        name: name.to_string(),
        max_abs: 0.0,
        rms: 0.0,
        first: None,
        events,
        states,
    };
    let mut sum = 0.0;
    for i in 0..frames {
        for (ch, got) in [(0, l[i]), (1, r[i])] {
            let e = (got as f64 - want[i * 2 + ch] as f64).abs();
            if e > MAX_ABS && out.first.is_none() {
                out.first = Some((i, ch, got, want[i * 2 + ch]));
            }
            out.max_abs = out.max_abs.max(e);
            sum += e * e;
        }
    }
    out.rms = (sum / (frames * 2).max(1) as f64).sqrt();
    out
}

type SessionResult = (
    Vec<f32>,
    Vec<f32>,
    Result<usize, String>,
    Result<(), String>,
);

fn run_session(doc: &Value, kit: Kit, project: &Project, frames: usize) -> SessionResult {
    let mut player = Player::new(kit, project, RATE);
    player.install_fx(project);
    let cfg = mpc_core::seq::SeqConfig {
        count_in_always_clicks: true,
        ..player.seq().config().clone()
    };
    player.configure(cfg);
    let steps = doc["steps"].as_array().unwrap();
    let mut tempos = player.mixer().tempos().to_vec();
    for s in steps {
        if let Some(b) = s["cmd"]["bpm"].as_f64() {
            tempos.push(b.clamp(1.0, 300.0));
        }
    }
    player.mixer_mut().prepare_tempos(&tempos);
    let (mut l, mut r) = (vec![0.0; frames], vec![0.0; frames]);
    let mut got = Vec::new();
    let mut states = Ok(());
    let want_states = doc["states"].as_array().unwrap();
    for (k, w) in want_states.iter().enumerate().take(frames / BLOCK) {
        for s in steps.iter().filter(|s| s["at"].as_u64() == Some(k as u64)) {
            apply(&mut player, project, &s["cmd"]);
        }
        let span = k * BLOCK..(k + 1) * BLOCK;
        player.render(&mut l[span.clone()], &mut r[span]);
        let mut rec = Vec::new();
        player.drain(|e| rec.push(e));
        our_events(k, &rec, &mut got);
        let st = player.state();
        let ours = [
            st.tick,
            st.playing as u8 as f64,
            st.recording as u8 as f64,
            st.count_in as u8 as f64,
            st.armed as u8 as f64,
            st.sequence as f64,
            st.queued.map_or(-1.0, |q| q as f64),
            st.bpm,
        ];
        let theirs: Vec<f64> = w
            .as_array()
            .unwrap()
            .iter()
            .map(|v| {
                v.as_f64()
                    .unwrap_or_else(|| v.as_bool().unwrap() as u8 as f64)
            })
            .collect();
        if states.is_ok() && ours[..] != theirs[..] {
            states = Err(format!("block {k}: {ours:?} vs term-mpc {theirs:?}"));
        }
    }
    let want: Vec<String> = doc["events"]
        .as_array()
        .unwrap()
        .iter()
        .map(term_event)
        .collect();
    let events = if got == want {
        Ok(got.len())
    } else {
        let first = got
            .iter()
            .zip(&want)
            .position(|(a, b)| a != b)
            .unwrap_or(got.len().min(want.len()));
        Err(format!(
            "{} vs {} events; first difference at {first}: {:?} vs term-mpc {:?}",
            got.len(),
            want.len(),
            got.get(first),
            want.get(first)
        ))
    };
    (l, r, events, states)
}

#[test]
fn sequencer_matches_term_mpc() {
    let index: Value =
        serde_json::from_str(&std::fs::read_to_string(dir().join("index.json")).unwrap()).unwrap();
    assert_eq!(index["block"].as_u64(), Some(BLOCK as u64));
    let mut failures = Vec::new();
    for c in index["cases"].as_array().unwrap() {
        let o = run(c["name"].as_str().unwrap());
        println!(
            "{:<36} max {:.3e}  rms {:.3e}  events {:?}",
            o.name, o.max_abs, o.rms, o.events
        );
        if o.max_abs > MAX_ABS || o.rms > MAX_RMS {
            failures.push(format!(
                "{}: max {:.3e} rms {:.3e}, first over at {:?}",
                o.name, o.max_abs, o.rms, o.first
            ));
        }
        if let Err(e) = &o.events {
            failures.push(format!("{}: events {e}", o.name));
        }
        if let Err(e) = &o.states {
            failures.push(format!("{}: transport {e}", o.name));
        }
    }
    assert!(failures.is_empty(), "\n{}", failures.join("\n"));
}
