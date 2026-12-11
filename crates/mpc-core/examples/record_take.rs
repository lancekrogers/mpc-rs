//! Records a take through the player as the app would (armed, then play, an overdub on the
//! second pass), saves the project with its samples, and writes mpc-rs's render of the
//! sequence. `scripts/golden/crossrender.mts` renders the saved project in term-mpc to compare.
//! usage: record_take <kit-dir> <out-dir>

use std::path::Path;

use mpc_core::project::{self, Metronome};
use mpc_core::{Kit, Player, player};

const RATE: u32 = 44_100;
const SEQ: usize = 3;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [kit_dir, out] = args.as_slice() else {
        return Err("usage: record_take <kit-dir> <out-dir>".into());
    };
    let (kit_dir, out) = (Path::new(kit_dir), Path::new(out));
    let mut p = project::load(kit_dir)?;
    p.metronome = Metronome::On;
    p.swing = 58.0;
    p.sequences[SEQ].bars = 1;
    p.sequences[SEQ].bpm = 107.0;
    p.bpm = 107.0;
    std::fs::create_dir_all(out.join("samples"))?;
    for name in ["kick", "snare", "hihat", "clap", "tick"] {
        let file = format!("samples/{name}.wav");
        std::fs::copy(kit_dir.join(&file), out.join(&file))?;
    }
    let kit = Kit::from_project(&p, |f| mpc_core::kit::read_library_file(out, f));
    if !kit.missing.is_empty() {
        return Err(format!("missing samples: {:?}", kit.missing).into());
    }

    let mut pl = Player::new(kit.clone(), &p, RATE);
    pl.set_rec_offset(300.0);
    pl.select(SEQ);
    pl.record(Some(true));
    pl.play(None, false, false);
    let beat = 60.0 * RATE as f64 / 107.0;
    let hits: [(f64, usize, u8); 9] = [
        (0.02, 0, 120),
        (0.49, 2, 70),
        (1.03, 1, 110),
        (1.52, 2, 64),
        (2.0, 0, 100),
        (2.77, 3, 90),
        (3.4, 1, 127),
        (4.26, 2, 50),
        (5.74, 3, 101),
    ];
    let (mut l, mut r) = (vec![0.0; 333], vec![0.0; 333]);
    for (at, pad, vel) in hits {
        let frame = (at * beat) as u64;
        while pl.frame() + 333 <= frame {
            pl.render(&mut l, &mut r);
        }
        let n = (frame - pl.frame()) as usize;
        pl.render(&mut l[..n], &mut r[..n]);
        pl.hit(pad, vel);
    }
    while pl.frame() < (8.0 * beat) as u64 {
        pl.render(&mut l, &mut r);
    }
    pl.stop();
    let mut n = 0;
    pl.drain(|rec| {
        rec.apply_to(&mut p.sequences);
        n += 1;
    });
    project::save(out, &p)?;
    let (rl, rr) = player::render_sequence(kit, &p, SEQ, RATE);
    let bytes: Vec<u8> = rl
        .iter()
        .zip(&rr)
        .flat_map(|(a, b)| [a.to_le_bytes(), b.to_le_bytes()])
        .flatten()
        .collect();
    std::fs::write(out.join("mpc-rs.f32"), bytes)?;
    println!(
        "recorded {n} edits, {} notes in sequence {}; rendered {} frames",
        p.sequences[SEQ].events.len(),
        SEQ + 1,
        rl.len()
    );
    Ok(())
}
