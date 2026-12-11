//! Replays every case in fixtures/golden-song and compares it with term-mpc: song sessions
//! (audio within the golden tolerance, transport state and recorded edits exactly), offline
//! song and sequence renders, exported WAV files byte for byte, and song edits.

use std::io::Cursor;
use std::path::{Path, PathBuf};

use mpc_core::export::{self, RenderOptions, Source};
use mpc_core::player::render_sequence;
use mpc_core::project::{Project, Sequence};
use mpc_core::seq::{Edit, Recorded};
use mpc_core::song;
use mpc_core::{BLOCK, Kit, Player};
use serde_json::Value;

const MAX_ABS: f64 = 1e-6;
const MAX_RMS: f64 = 1e-7;
const RATE: u32 = 44_100;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn dir() -> PathBuf {
    root().join("fixtures/golden-song")
}

fn json(name: &str) -> Value {
    serde_json::from_str(&std::fs::read_to_string(dir().join(name)).unwrap()).unwrap()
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

fn apply(player: &mut Player, cmd: &Value) {
    let pad = || cmd["pad"].as_u64().unwrap() as usize;
    match cmd["type"].as_str().unwrap() {
        "play" => player.play(
            cmd["sequence"].as_u64().map(|s| s as usize),
            cmd["continue"].as_bool() == Some(true),
            cmd["once"].as_bool() == Some(true),
        ),
        "playSong" => player.play_song(
            cmd["from"].as_u64().unwrap_or(0) as usize,
            cmd["once"].as_bool() == Some(true),
        ),
        "stop" => player.stop(),
        "record" => player.record(cmd["on"].as_bool()),
        "padDown" => player.hit(pad(), cmd["vel"].as_u64().unwrap() as u8),
        "padUp" => player.release(pad()),
        "selectSequence" => player.select(cmd["index"].as_u64().unwrap() as usize),
        "bpm" => player.set_bpm(cmd["bpm"].as_f64().unwrap()),
        "seqConfig" => {
            let s = cmd["song"]
                .as_array()
                .expect("only song edits are scripted");
            let list = s.iter().map(|v| v.as_u64().unwrap() as usize).collect();
            drop(player.set_song(list));
        }
        other => panic!("unknown command {other}"),
    }
}

fn notes(block: usize, got: &[Recorded], out: &mut Vec<String>) {
    for r in got {
        match r.edit {
            Edit::Note(x) => out.push(format!(
                "b{block} n{} note s{} t{} p{} v{} d{}",
                r.n, r.seq, x.tick, x.pad, x.vel, x.dur
            )),
            e => out.push(format!("b{block} {e:?}")),
        }
    }
}

fn term_note(e: &Value) -> String {
    assert_eq!(e["type"], "note");
    format!(
        "b{} n{} note s{} t{} p{} v{} d{}",
        e["block"], e["n"], e["seq"], e["tick"], e["pad"], e["vel"], e["dur"]
    )
}

struct Run {
    l: Vec<f32>,
    r: Vec<f32>,
    problems: Vec<String>,
}

fn session(doc: &Value, kit: Kit, project: &Project, frames: usize) -> Run {
    let mut player = Player::new(kit, project, RATE);
    player.install_fx(project);
    let cfg = mpc_core::seq::SeqConfig {
        count_in_always_clicks: true,
        ..player.seq().config().clone()
    };
    player.configure(cfg);
    let steps = doc["steps"].as_array().unwrap();
    let mut tempos = player.mixer().tempos().to_vec();
    tempos.extend(steps.iter().filter_map(|s| s["cmd"]["bpm"].as_f64()));
    player.mixer_mut().prepare_tempos(&tempos);
    let (mut l, mut r) = (vec![0.0; frames], vec![0.0; frames]);
    let mut got = Vec::new();
    let mut problems = Vec::new();
    for (k, want) in doc["states"].as_array().unwrap().iter().enumerate() {
        for s in steps.iter().filter(|s| s["at"].as_u64() == Some(k as u64)) {
            apply(&mut player, &s["cmd"]);
        }
        let span = k * BLOCK..(k + 1) * BLOCK;
        player.render(&mut l[span.clone()], &mut r[span]);
        let mut rec = Vec::new();
        player.drain(|e| rec.push(e));
        notes(k, &rec, &mut got);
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
            player.seq().song_pos().map_or(-1.0, |p| p as f64),
        ];
        let theirs: Vec<f64> = want
            .as_array()
            .unwrap()
            .iter()
            .map(|v| {
                v.as_f64()
                    .unwrap_or_else(|| v.as_bool().unwrap() as u8 as f64)
            })
            .collect();
        if problems.is_empty() && ours[..] != theirs[..] {
            problems.push(format!("block {k}: {ours:?} vs term-mpc {theirs:?}"));
        }
    }
    let want: Vec<String> = doc["events"]
        .as_array()
        .unwrap()
        .iter()
        .map(term_note)
        .collect();
    if got != want {
        problems.push(format!("recorded {got:?} vs term-mpc {want:?}"));
    }
    Run { l, r, problems }
}

fn render_opts(doc: &Value) -> RenderOptions {
    let o = &doc["render"];
    let source = if o["song"].as_bool() == Some(true) {
        Source::Song {
            from: o["from"].as_u64().unwrap_or(0) as usize,
        }
    } else {
        Source::Sequence(o["sequence"].as_u64().unwrap_or(0) as usize)
    };
    RenderOptions {
        source,
        tail_seconds: o["tailSeconds"].as_f64().unwrap_or(0.0),
    }
}

fn scratch(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("mpc-core-song-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// Exports the case's song as term-mpc did and compares the file name and every byte.
fn exported(doc: &Value, kit: Kit, project: &Project) -> Vec<String> {
    let name = doc["name"].as_str().unwrap();
    let out = scratch(name);
    for f in doc["existing"].as_array().unwrap() {
        std::fs::write(out.join(f.as_str().unwrap()), "x").unwrap();
    }
    let path = export::export_song(
        kit,
        project,
        doc["export"].as_str().unwrap(),
        &out,
        RATE,
        None,
    )
    .unwrap();
    let mut problems = Vec::new();
    let file = path.file_name().unwrap().to_str().unwrap();
    if file != doc["file"].as_str().unwrap() {
        problems.push(format!("named {file}, term-mpc {}", doc["file"]));
    }
    let ours = std::fs::read(&path).unwrap();
    let theirs = std::fs::read(dir().join(format!("{name}.wav"))).unwrap();
    if ours != theirs {
        let at = ours.iter().zip(&theirs).position(|(a, b)| a != b);
        problems.push(format!(
            "{} vs {} bytes, first difference at {at:?}",
            ours.len(),
            theirs.len()
        ));
    }
    for f in doc["existing"].as_array().unwrap() {
        std::fs::remove_file(out.join(f.as_str().unwrap())).unwrap();
    }
    std::fs::remove_file(&path).unwrap();
    std::fs::remove_dir(out).unwrap();
    problems
}

#[test]
fn songs_and_exports_match_term_mpc() {
    let index = json("index.json");
    assert_eq!(index["block"].as_u64(), Some(BLOCK as u64));
    let mut failures = Vec::new();
    let mut kinds = [0; 3];
    for c in index["cases"].as_array().unwrap() {
        let name = c["name"].as_str().unwrap();
        let doc = json(&format!("{name}.json"));
        let text = std::fs::read_to_string(dir().join(format!("{name}.project.json"))).unwrap();
        let project = Project::from_json(&text).unwrap();
        let kit = Kit::from_project(&project, load);
        assert!(kit.missing.is_empty(), "{name}: {:?}", kit.missing);
        let frames = doc["frames"].as_u64().unwrap() as usize;
        let mut problems = Vec::new();
        let (l, r) = match doc["kind"].as_str().unwrap() {
            "export" => {
                kinds[2] += 1;
                let p = exported(&doc, kit, &project);
                println!(
                    "{name:<34} export {}",
                    if p.is_empty() { "identical" } else { "DIFFERS" }
                );
                failures.extend(p.into_iter().map(|p| format!("{name}: {p}")));
                continue;
            }
            "render" => {
                kinds[1] += 1;
                let out = export::render(kit, &project, render_opts(&doc), RATE, None);
                if Some(out.musical_frames as u64) != doc["musical"].as_u64() {
                    problems.push(format!("musical frames {}", out.musical_frames));
                }
                (out.l, out.r)
            }
            _ => {
                kinds[0] += 1;
                let run = session(&doc, kit, &project, frames);
                problems = run.problems;
                (run.l, run.r)
            }
        };
        if l.len() != frames {
            failures.push(format!("{name}: {} frames, term-mpc {frames}", l.len()));
            continue;
        }
        let want = decode(
            &std::fs::read(dir().join(format!("{name}.audio"))).unwrap(),
            frames,
        );
        let (mut max, mut sum) = (0f64, 0f64);
        for i in 0..frames {
            for (ch, got) in [(0, l[i]), (1, r[i])] {
                let e = (got as f64 - want[i * 2 + ch] as f64).abs();
                max = max.max(e);
                sum += e * e;
            }
        }
        let rms = (sum / (frames * 2).max(1) as f64).sqrt();
        println!("{name:<34} max {max:.3e}  rms {rms:.3e}  {frames} frames");
        if max > MAX_ABS || rms > MAX_RMS {
            problems.push(format!("max {max:.3e} rms {rms:.3e}"));
        }
        failures.extend(problems.into_iter().map(|p| format!("{name}: {p}")));
    }
    assert!(
        kinds.iter().all(|&k| k > 0),
        "every kind of case ran: {kinds:?}"
    );
    assert!(failures.is_empty(), "\n{}", failures.join("\n"));
}

/// Every number as f64, as JavaScript has them.
fn num(v: Value) -> Value {
    match v {
        Value::Number(n) => n.as_f64().unwrap().into(),
        Value::Array(a) => a.into_iter().map(num).collect(),
        Value::Object(o) => o.into_iter().map(|(k, v)| (k, num(v))).collect(),
        v => v,
    }
}

/// A sequence as term-mpc's objects hold it, unvalidated (events past the end stay).
fn raw(s: &Sequence) -> Value {
    let events: Vec<Value> = s
        .events
        .iter()
        .map(|e| {
            let mut v =
                serde_json::json!({"tick": e.tick, "pad": e.pad, "vel": e.vel, "dur": e.dur});
            if let Some(x) = e.slice {
                v["slice"] = x.into();
            }
            v
        })
        .collect();
    let automation: Vec<Value> = s
        .automation
        .iter()
        .map(|a| serde_json::json!({"tick": a.tick, "pad": a.pad, "param": a.param.name(), "value": a.value}))
        .collect();
    serde_json::json!({"bars": s.bars, "bpm": s.bpm, "events": events, "automation": automation})
}

#[test]
fn song_edits_match_term_mpc() {
    let e = json("edits.json");
    let list = |v: &Value| -> Vec<usize> {
        v.as_array()
            .unwrap()
            .iter()
            .map(|x| x.as_u64().unwrap() as usize)
            .collect()
    };
    let blank = scratch("names");
    for c in e["names"].as_array().unwrap() {
        let path = export::export_path(&blank, c["name"].as_str().unwrap(), "song");
        assert_eq!(
            path.file_name().unwrap().to_str(),
            c["file"].as_str(),
            "{c}"
        );
    }
    std::fs::remove_dir(blank).unwrap();
    for c in e["insert"].as_array().unwrap() {
        let (s, at) = song::song_insert(
            &list(&c["song"]),
            c["cursor"].as_u64().unwrap() as usize,
            c["seq"].as_u64().unwrap() as usize,
        );
        assert_eq!(
            (s, at as u64),
            (
                list(&c["out"]["song"]),
                c["out"]["cursor"].as_u64().unwrap()
            ),
            "{c}"
        );
    }
    for c in e["remove"].as_array().unwrap() {
        let (s, at) = song::song_remove(&list(&c["song"]), c["cursor"].as_u64().unwrap() as usize);
        assert_eq!(
            (s, at as u64),
            (
                list(&c["out"]["song"]),
                c["out"]["cursor"].as_u64().unwrap()
            ),
            "{c}"
        );
    }
    let joins = e["join"].as_array().unwrap();
    assert_eq!(joins.len(), 3);
    for (j, free) in joins.iter().zip(e["free"].as_array().unwrap()) {
        let text = std::fs::read_to_string(dir().join(j["project"].as_str().unwrap())).unwrap();
        let p = Project::from_json(&text).unwrap();
        let want_free = free.as_i64().unwrap();
        let got_free = song::next_free_sequence(&p, None, &p.song).map_or(-1, |i| i as i64);
        assert_eq!(got_free, want_free, "{}", j["name"]);
        let got = song::song_to_sequence(&p);
        match j["index"].as_u64() {
            None => assert!(got.is_none(), "{}", j["name"]),
            Some(index) => {
                let (q, at) = got.unwrap();
                assert_eq!(at as u64, index, "{}", j["name"]);
                assert_eq!(
                    num(raw(&q.sequences[at])),
                    num(j["sequence"].clone()),
                    "{}",
                    j["name"]
                );
            }
        }
    }
}

#[test]
fn a_render_of_one_sequence_is_the_existing_sequence_render() {
    let text = std::fs::read_to_string(dir().join("off_resample.project.json")).unwrap();
    let p = Project::from_json(&text).unwrap();
    let kit = || Kit::from_project(&p, load);
    let a = export::resample(kit(), &p, 1, RATE);
    let (l, r) = render_sequence(kit(), &p, 1, RATE);
    assert_eq!((a.l, a.r), (l, r));
    assert_eq!(export::resample_name(1), "resample-seq2");
}

#[test]
fn progress_reaches_the_end() {
    let text = std::fs::read_to_string(dir().join("off_song_tail.project.json")).unwrap();
    let p = Project::from_json(&text).unwrap();
    let mut seen = Vec::new();
    let out = export::render(
        Kit::from_project(&p, load),
        &p,
        RenderOptions::song(),
        RATE,
        Some(&mut |d, t| seen.push((d, t))),
    );
    let total = out.musical_frames + 4 * RATE as usize;
    assert!(seen.len() > 3, "{seen:?}");
    assert_eq!(seen.last(), Some(&(total, total)));
    assert!(seen.windows(2).all(|w| w[0].0 < w[1].0));
    assert!(out.frames() < total, "the tail is trimmed at silence");
}
