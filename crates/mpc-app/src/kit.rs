use std::io;

pub const BUNDLED_PROJECT: &str = include_str!("../../../kits/basic/project.json");

const FILES: [(&str, &[u8]); 5] = [
    (
        "samples/kick.wav",
        include_bytes!("../../../kits/basic/samples/kick.wav"),
    ),
    (
        "samples/snare.wav",
        include_bytes!("../../../kits/basic/samples/snare.wav"),
    ),
    (
        "samples/hihat.wav",
        include_bytes!("../../../kits/basic/samples/hihat.wav"),
    ),
    (
        "samples/clap.wav",
        include_bytes!("../../../kits/basic/samples/clap.wav"),
    ),
    (
        "samples/tick.wav",
        include_bytes!("../../../kits/basic/samples/tick.wav"),
    ),
];

/// One of the bundled kit's samples by its library path. term-mpc ships the same files under
/// the same paths, so this also stands in for them when a project names them.
pub fn bundled_file(path: &str) -> io::Result<Vec<u8>> {
    bundled_bytes(path).map(<[u8]>::to_vec)
}

pub fn bundled_bytes(path: &str) -> io::Result<&'static [u8]> {
    FILES
        .iter()
        .find(|(name, _)| *name == path)
        .map(|(_, bytes)| *bytes)
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, path.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use mpc_core::{Kit, KitError};

    fn bundled() -> Result<Kit, KitError> {
        Kit::from_project_json(BUNDLED_PROJECT, bundled_file)
    }
    use mpc_core::{Event, Mixer, render_offline};
    use serde_json::Value;
    use std::path::Path;

    #[test]
    fn the_bundled_kit_fills_all_sixteen_pads() {
        let kit = bundled().unwrap();
        assert_eq!(kit.samples.len(), 5);
        assert!(kit.pads[..16].iter().all(|p| p.sample.is_some()));
        let names: Vec<_> = (0..4).map(|i| kit.sample_name(i).unwrap()).collect();
        assert_eq!(names, ["kick", "snare", "hihat", "clap"]);
        assert!(kit.pads[7].reverse);
        assert_eq!(kit.pads[4].semi, -5.0);
        assert_eq!(kit.pads[9].pan, -30.0);
        assert!(
            kit.samples
                .iter()
                .all(|s| s.rate == 44_100 && s.frames() > 1000)
        );
    }

    #[test]
    fn the_kit_folder_on_disk_matches_the_embedded_kit() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../kits/basic");
        let disk = Kit::load_dir(&dir).unwrap();
        let embedded = bundled().unwrap();
        assert_eq!(disk.pads, embedded.pads);
        assert_eq!(disk.sample_names, embedded.sample_names);
    }

    /// The embedded kit, loaded the way the app loads it, renders term-mpc's Basic Kit hits:
    /// tuned, reversed, shortened and panned pads included.
    #[test]
    fn the_bundled_kit_renders_as_term_mpc_does() {
        let golden = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/golden/cases");
        for name in ["kit_bank_a_first_eight", "kit_bank_a_last_eight"] {
            let json = std::fs::read_to_string(golden.join(format!("{name}.json"))).unwrap();
            let doc: Value = serde_json::from_str(&json).unwrap();
            let events: Vec<Event> = doc["events"]
                .as_array()
                .unwrap()
                .iter()
                .map(|e| Event::Hit {
                    frame: e["frame"].as_u64().unwrap() as usize,
                    pad: e["pad"].as_u64().unwrap() as usize,
                    velocity: e["vel"].as_u64().unwrap() as u8,
                })
                .collect();
            let frames = doc["frames"].as_u64().unwrap() as usize;
            let want: Vec<f32> = std::fs::read(golden.join(format!("{name}.f32")))
                .unwrap()
                .as_chunks::<4>()
                .0
                .iter()
                .map(|b| f32::from_le_bytes(*b))
                .collect();
            let mut m = Mixer::new(bundled().unwrap(), 44_100);
            let (l, r) = render_offline(&mut m, &events, frames);
            let max = l
                .iter()
                .zip(&r)
                .zip(want.as_chunks::<2>().0)
                .map(|((&l, &r), w)| (l - w[0]).abs().max((r - w[1]).abs()))
                .fold(0.0f32, f32::max);
            assert!(max <= 1e-6, "{name}: max difference {max}");
            assert!(l.iter().any(|x| x.abs() > 0.1), "{name} is not silent");
        }
    }
}
