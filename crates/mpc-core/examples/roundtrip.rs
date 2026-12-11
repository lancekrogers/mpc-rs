//! Saves every project fixture twice: as read, and with a set of edits made through the typed
//! model. `scripts/golden/roundtrip.mts` then checks that term-mpc reads them as expected.
//! usage: roundtrip <fixtures/projects> <out-dir>

use std::path::Path;

use mpc_core::project::{self, NoteEvent, Project};

fn edit(p: &mut Project) {
    p.name = "Edited in mpc-rs".into();
    p.bpm = 97.25;
    p.kit_volume_db = f64::NEG_INFINITY;
    p.pads[5].params.volume_db = f64::NEG_INFINITY;
    p.sequences[100].insert(NoteEvent::new(480, 17, 90, 120));
    p.sequences[2].bars = 3;
    p.song = vec![3, 1, 4];
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [fixtures, out] = args.as_slice() else {
        return Err("usage: roundtrip <fixtures/projects> <out-dir>".into());
    };
    let mut names: Vec<_> = std::fs::read_dir(fixtures)?
        .flatten()
        .filter(|e| e.path().join(project::PROJECT_FILE).is_file())
        .map(|e| e.file_name())
        .collect();
    names.sort();
    for name in names {
        let mut p = project::load(&Path::new(fixtures).join(&name))?;
        let dir = Path::new(out).join(&name);
        project::save(&dir.join("plain"), &p)?;
        edit(&mut p);
        project::save(&dir.join("edited"), &p)?;
        println!("saved {}", name.to_string_lossy());
    }
    Ok(())
}
