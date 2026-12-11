use std::io;

use mpc_core::{Kit, KitError};

const PROJECT: &str = include_str!("../../../kits/basic/project.json");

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

/// The bundled kit, embedded in the binary.
pub fn bundled() -> Result<Kit, KitError> {
    Kit::from_project_json(PROJECT, |path| {
        FILES
            .iter()
            .find(|(name, _)| *name == path)
            .map(|(_, bytes)| bytes.to_vec())
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, path.to_string()))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn the_bundled_kit_fills_all_sixteen_pads() {
        let kit = bundled().unwrap();
        assert_eq!(kit.samples.len(), 5);
        assert!(kit.pads.iter().all(|p| p.sample.is_some()));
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
}
