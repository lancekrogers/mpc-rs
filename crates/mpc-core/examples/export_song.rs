//! Exports a project's song as a 24-bit WAV, as term-mpc's song export does, and prints the
//! path. `scripts/golden/song-demo.mts` exports the same project in term-mpc to compare.
//! usage: export_song <project-dir> <out-dir>

use std::path::Path;

use mpc_core::{Kit, export, project};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [dir, out] = args.as_slice() else {
        return Err("usage: export_song <project-dir> <out-dir>".into());
    };
    let dir = Path::new(dir);
    let p = project::load(dir)?;
    let kit = Kit::from_project(&p, |f| mpc_core::kit::read_library_file(dir, f));
    if !kit.missing.is_empty() {
        return Err(format!("missing samples: {:?}", kit.missing).into());
    }
    if p.song.is_empty() {
        return Err("the project has no song".into());
    }
    let path = export::export_song(kit, &p, &p.name, Path::new(out), 44_100, None)?;
    println!("{}", path.display());
    Ok(())
}
