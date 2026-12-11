//! Time Correct and ERASE + pad against term-mpc's results on the project fixtures.

use std::path::Path;

use mpc_core::project;
use mpc_core::seqedit::{erase_pad, time_correct};
use mpc_core::timing::Division;
use serde_json::Value;

#[test]
fn sequence_edits_match_term_mpc() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures");
    let doc: Value =
        serde_json::from_str(&std::fs::read_to_string(root.join("seqedit.json")).unwrap()).unwrap();
    let cases = doc["cases"].as_array().unwrap();
    assert!(cases.len() > 50);
    for c in cases {
        let name = c["project"].as_str().unwrap();
        let p = project::load(&root.join("projects").join(name)).unwrap();
        let seq = &p.sequences[c["seq"].as_u64().unwrap() as usize];
        let op = &c["op"];
        let got = match op["erasePad"].as_u64() {
            Some(pad) => erase_pad(seq, pad as u8),
            None => {
                let pads: Option<Vec<u8>> = op["pads"]
                    .as_array()
                    .map(|a| a.iter().map(|v| v.as_u64().unwrap() as u8).collect());
                time_correct(
                    seq,
                    pads.as_deref(),
                    Division::from_name(op["q"].as_str().unwrap()).unwrap(),
                    op["shift"].as_f64().unwrap(),
                    op["swing"].as_f64().unwrap(),
                    p.time_sig,
                )
            }
        };
        let got: Vec<[u64; 4]> = got
            .events
            .iter()
            .map(|e| [e.tick as u64, e.pad as u64, e.vel as u64, e.dur as u64])
            .collect();
        let want: Vec<[u64; 4]> = c["events"]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| std::array::from_fn(|i| e[i].as_u64().unwrap()))
            .collect();
        assert_eq!(got, want, "{name} seq {} {op}", c["seq"]);
    }
}
