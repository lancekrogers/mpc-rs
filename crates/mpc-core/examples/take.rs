//! Records a synthetic take through the recorder and a resample of it, stores both on pads
//! of a new project and saves it. `scripts/capture/take.mts` then reads them with term-mpc.
//! usage: take <out-dir>

use std::f64::consts::TAU;
use std::path::Path;
use std::sync::Arc;

use mpc_core::Event;
use mpc_core::kit::Kit;
use mpc_core::project::{self, Project};
use mpc_core::record::{Finished, RecConfig, Recorder};
use mpc_core::take::{resample_offline, store_take};

const RATE: u32 = 48_000;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [out] = args.as_slice() else {
        return Err("usage: take <out-dir>".into());
    };
    let dir = Path::new(out).join("project");
    if dir.exists() {
        std::fs::remove_dir_all(&dir)?;
    }
    let mut input: Vec<f32> = (0..14_400)
        .map(|i| if i % 2 == 0 { 1e-4 } else { -1e-4 })
        .collect();
    input.extend(
        (0..RATE as usize).map(|n| (0.5 * (TAU * 1000.0 * n as f64 / RATE as f64).sin()) as f32),
    );
    let mut rec = Recorder::new(
        RATE,
        RecConfig {
            threshold_db: -30.0,
            ..RecConfig::default()
        },
    );
    rec.arm();
    for block in input.chunks(480) {
        rec.push(block, block);
    }
    rec.stop();
    let Some(Finished::Take(take)) = rec.take_finished() else {
        return Err("no take".into());
    };

    let mut p = Project::new("Capture Check");
    let a1 = store_take(&dir, &mut p, 0, &take, "rec")?;
    let mut kit = Kit::default();
    kit.samples.push(Arc::new(a1.sample.clone()));
    kit.sample_names.push(a1.id.clone());
    kit.pads[0].sample = Some(0);
    let hit = Event::Hit {
        frame: 0,
        pad: 0,
        velocity: 127,
    };
    let resampled = resample_offline(kit, &[hit], 22_050);
    let b2 = store_take(&dir, &mut p, 17, &resampled, "rec")?;
    project::save(&dir, &p)?;

    let expect = serde_json::json!({
        "pads": [
            { "pad": 0, "path": a1.library_path, "frames": a1.sample.frames(), "preRoll": take.pre_roll, "hz": 1000 },
            { "pad": 17, "path": b2.library_path, "frames": b2.sample.frames() },
        ]
    });
    std::fs::write(Path::new(out).join("expect.json"), expect.to_string())?;
    println!("{}", dir.display());
    Ok(())
}
