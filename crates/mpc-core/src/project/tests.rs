use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use super::read::{PAD_KEYS, TYPED};
use super::*;

const FIXTURES: [&str; 6] = [
    "starter-beat",
    "dusty-kit",
    "full",
    "messy",
    "v2-state",
    "v1-state",
];

fn fixture(name: &str, file: &str) -> String {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/projects");
    std::fs::read_to_string(dir.join(name).join(file)).unwrap()
}

fn parse(text: &str) -> Value {
    serde_json::from_str(text).unwrap()
}

fn keep(v: &mut Value, keys: &[&str]) {
    if let Value::Object(m) = v {
        m.retain(|k, _| keys.contains(&k.as_str()));
    }
}

/// Drops the keys term-mpc does not keep, so the rest can be compared with its read.
fn known_only(doc: &mut Value) {
    for pad in doc["pads"].as_array_mut().unwrap() {
        keep(pad, &PAD_KEYS);
        keep(&mut pad["chop"], &["on", "type", "threshold", "points"]);
    }
    for seq in doc["sequences"].as_array_mut().unwrap() {
        keep(seq, &["bars", "bpm", "events", "automation"]);
        for e in seq["events"].as_array_mut().unwrap() {
            keep(e, &["tick", "pad", "vel", "dur", "slice"]);
        }
        for a in seq["automation"].as_array_mut().unwrap() {
            keep(a, &["tick", "pad", "param", "value"]);
        }
    }
}

#[test]
fn every_fixture_reads_as_term_mpc_reads_it() {
    for name in FIXTURES {
        let p = Project::from_json(&fixture(name, "project.json")).unwrap();
        let mut mine = parse(&p.to_json());
        known_only(&mut mine);
        let theirs = parse(&fixture(name, "term-mpc.json"));
        for key in TYPED.iter().filter(|k| **k != "app") {
            assert_eq!(mine[key], theirs[key], "{name}: {key}");
        }
        let app = p.app.clone().unwrap_or_default();
        assert_eq!(Value::Object(app), theirs["app"], "{name}: app");
        assert_eq!(p.migrated, name.ends_with("-state"), "{name}");
    }
}

#[test]
fn files_term_mpc_wrote_come_back_byte_for_byte() {
    for name in FIXTURES {
        let text = fixture(name, "term-mpc.json");
        assert_eq!(Project::from_json(&text).unwrap().to_json(), text, "{name}");
    }
    let text = fixture("full", "project.json");
    assert_eq!(Project::from_json(&text).unwrap().to_json(), text);
}

#[test]
fn read_write_read_is_identical() {
    for name in FIXTURES {
        let a = Project::from_json(&fixture(name, "project.json")).unwrap();
        let mut b = Project::from_json(&a.to_json()).unwrap();
        b.migrated = a.migrated;
        assert_eq!(a, b, "{name}");
    }
}

#[test]
fn unknown_fields_survive_at_every_level() {
    let p = Project::from_json(&fixture("messy", "project.json")).unwrap();
    let out = parse(&p.to_json());
    assert_eq!(out["zzz"], json!([1, "x", {"deep": null}]));
    assert_eq!(out["futureFeature"]["b"], json!([true, false]));
    assert_eq!(
        out["knobFx"],
        json!({"on": "x", "params": [2, -1], "type": "Nope"})
    );
    assert_eq!(out["fader"], "nonsense");
    assert_eq!(out["pads"][0]["mystery"], "keep me");
    assert_eq!(out["pads"][0]["chop"]["extraChop"], true);
    assert_eq!(out["sequences"][0]["seqNote"], "keep");
    let events = out["sequences"][0]["events"].as_array().unwrap();
    assert!(events.iter().any(|e| e["color"] == "red"), "{events:?}");
    let auto = out["sequences"][0]["automation"].as_array().unwrap();
    assert!(auto.iter().any(|a| a["why"] == "x"), "{auto:?}");
    assert_eq!(
        out["library"][0]["note"],
        "an unknown key in a library entry"
    );
    assert_eq!(out["library"][1]["hash"], 123);
    assert_eq!(out["app"]["nested"], json!({"keep": [1, 2.5]}));
    let keys: Vec<&String> = out.as_object().unwrap().keys().collect();
    assert_eq!(keys.last().map(|k| k.as_str()), Some("app"));
}

#[test]
fn typed_edits_are_written_and_reread() {
    let mut p = Project::from_json(&fixture("starter-beat", "project.json")).unwrap();
    p.bpm = 97.25;
    p.pads[5].params.volume_db = f64::NEG_INFINITY;
    p.sequences[100].insert(NoteEvent::new(480, 17, 90, 120));
    p.song = vec![3, 1, 4];
    let text = p.to_json();
    assert!(text.contains(r#""volumeDb":"-inf""#));
    let q = Project::from_json(&text).unwrap();
    assert_eq!(q.bpm, 97.25);
    assert_eq!(q.pads[5].params.volume_db, f64::NEG_INFINITY);
    assert_eq!(
        q.sequences[100].events,
        vec![NoteEvent::new(480, 17, 90, 120)]
    );
    assert_eq!(q.song, vec![3, 1, 4]);
}

#[test]
fn malformed_values_fall_back_and_only_non_objects_are_refused() {
    let p = Project::from_json(r#"{"version":3,"bpm":"x","pads":7,"app":"no"}"#).unwrap();
    assert_eq!(p.bpm, 120.0);
    assert_eq!(p.pads.len(), 128);
    assert_eq!(p.sequences.len(), 128);
    assert_eq!(p.app, Some(Map::new()));
    assert!(matches!(
        Project::from_json("[]"),
        Err(ProjectError::NotAnObject)
    ));
    assert!(matches!(
        Project::from_json("{nope"),
        Err(ProjectError::Json(_))
    ));
    let migrated = Project::from_json("{}").unwrap();
    assert!(migrated.migrated, "no version is an old state file");
}

#[test]
fn numbers_are_written_as_javascript_writes_them() {
    let cases = [
        (0.0, "0"),
        (-0.0, "0"),
        (120.0, "120"),
        (0.1 + 0.2, "0.30000000000000004"),
        (1e-6, "0.000001"),
        (1e-7, "1e-7"),
        (-1.5e-7, "-1.5e-7"),
        (1e20, "100000000000000000000"),
        (1e21, "1e+21"),
        (1.25e22, "1.25e+22"),
        (93.5, "93.5"),
    ];
    for (x, want) in cases {
        assert_eq!(js_number(x), want, "{x}");
    }
}

fn temp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("mpc-rs-test-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn save_is_atomic_and_leaves_no_temp_file() {
    let dir = temp("save");
    let mut p = Project::new("A");
    save(&dir, &p).unwrap();
    p.bpm = 99.0;
    save(&dir, &p).unwrap();
    assert_eq!(load(&dir).unwrap().bpm, 99.0);
    let names = |d: &Path| -> Vec<String> {
        let mut v: Vec<String> = std::fs::read_dir(d)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        v.sort();
        v
    };
    assert_eq!(names(&dir), vec![PROJECT_FILE]);

    let blocked = temp("blocked");
    std::fs::create_dir(blocked.join(PROJECT_FILE)).unwrap();
    std::fs::write(blocked.join(PROJECT_FILE).join("keep"), "x").unwrap();
    assert!(matches!(save(&blocked, &p), Err(ProjectError::Io(..))));
    assert_eq!(
        names(&blocked),
        vec![PROJECT_FILE],
        "no temp file left behind"
    );
    assert!(blocked.join(PROJECT_FILE).join("keep").is_file());
    std::fs::remove_dir_all(&dir).unwrap();
    std::fs::remove_dir_all(&blocked).unwrap();
}

#[test]
fn a_project_term_mpc_holds_is_not_saved() {
    let dir = temp("locked");
    save(&dir, &Project::new("A")).unwrap();
    std::fs::write(dir.join(LOCK_FILE), r#"{"pid":4242,"host":"box"}"#).unwrap();
    let before = std::fs::read(dir.join(PROJECT_FILE)).unwrap();
    let err = save(&dir, &Project::new("B")).unwrap_err();
    assert!(err.to_string().contains("pid 4242"), "{err}");
    assert_eq!(std::fs::read(dir.join(PROJECT_FILE)).unwrap(), before);
    std::fs::write(dir.join(LOCK_FILE), "not json").unwrap();
    save(&dir, &Project::new("B")).unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn library_paths_resolve_as_term_mpc_does() {
    let dir = Path::new("/p/projects/Beat");
    let c = library_candidates(dir, "./samples/a.wav");
    assert_eq!(c[0], dir.join("samples/a.wav"));
    let c = library_candidates(dir, "samples/kick.wav");
    assert_eq!(c[0], dir.join("samples/kick.wav"));
    assert!(c.contains(&PathBuf::from("/p/samples/kick.wav")), "{c:?}");
    let c = library_candidates(dir, "/elsewhere/x.wav");
    assert_eq!(c[0], PathBuf::from("/elsewhere/x.wav"));
    assert!(c.contains(&dir.join("samples/x.wav")));
}
