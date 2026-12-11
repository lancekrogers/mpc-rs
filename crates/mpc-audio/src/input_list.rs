//! Which inputs to offer and how to tell them apart: each device has a stable id from the
//! audio host and a label for people. On Linux the ALSA listing is mostly plugins that
//! cannot capture (or capture silence); it is cut down to the system default and one entry
//! per hardware capture device.

/// An input as listed: `id` picks it again on the next run, `label` is what is shown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputDevice {
    pub id: String,
    pub label: String,
}

impl InputDevice {
    /// A device whose id is its label (fakes and hosts without ids).
    pub fn named(name: &str) -> InputDevice {
        InputDevice {
            id: name.to_string(),
            label: name.to_string(),
        }
    }
}

/// The label of the one entry standing for PipeWire, PulseAudio and ALSA's `default`.
pub const SYSTEM_DEFAULT: &str = "System default (PipeWire/Pulse)";

/// Preference among the PCMs of one hardware device: the first that is listed wins.
const ALSA_HARDWARE: [&str; 5] = ["plughw", "hw", "sysdefault", "front", "dsnoop"];

fn plugin(pcm: &str) -> &str {
    pcm.split(':').next().unwrap_or(pcm)
}

fn alsa_dev(pcm: &str) -> u32 {
    pcm.split([':', ','])
        .find_map(|p| p.strip_prefix("DEV="))
        .and_then(|d| d.parse().ok())
        .unwrap_or(0)
}

/// The ALSA listing (`pcm` names with their first description line, in listing order)
/// cut to what can capture. `prefix` is put before each pcm to make the id (`alsa:`).
/// `jack_running` keeps the `jack` PCM.
pub fn alsa_inputs(raw: &[(String, String)], prefix: &str, jack_running: bool) -> Vec<InputDevice> {
    let mut out: Vec<InputDevice> = Vec::new();
    let has = |name: &str| raw.iter().any(|(p, _)| p == name);
    let system = ["default", "pipewire", "pulse"]
        .into_iter()
        .find(|n| has(n));
    if let Some(pcm) = system {
        let server = has("pipewire") || has("pulse");
        out.push(InputDevice {
            id: format!("{prefix}{pcm}"),
            label: if server {
                SYSTEM_DEFAULT.into()
            } else {
                "System default".into()
            },
        });
    }
    if jack_running && has("jack") {
        out.push(InputDevice {
            id: format!("{prefix}jack"),
            label: "JACK".into(),
        });
    }
    let mut groups: Vec<(String, u32, usize, String)> = Vec::new();
    for (pcm, desc) in raw {
        let kind = plugin(pcm);
        let Some(rank) = ALSA_HARDWARE.iter().position(|h| *h == kind) else {
            continue;
        };
        if !pcm.contains(':') {
            continue;
        }
        let label = desc.lines().next().unwrap_or(pcm).trim().to_string();
        let dev = alsa_dev(pcm);
        match groups.iter_mut().find(|g| g.0 == label && g.1 == dev) {
            Some(g) if rank < g.2 => {
                g.2 = rank;
                g.3 = pcm.clone();
            }
            Some(_) => {}
            None => groups.push((label, dev, rank, pcm.clone())),
        }
    }
    for (label, dev, _, pcm) in groups {
        out.push(InputDevice {
            id: format!("{prefix}{pcm}"),
            label: if dev > 0 {
                format!("{label}, device {dev}")
            } else {
                label
            },
        });
    }
    out
}

/// Equal labels get their id after them, so every entry reads differently.
pub fn disambiguate(devices: &mut [InputDevice]) {
    let labels: Vec<String> = devices.iter().map(|d| d.label.clone()).collect();
    for d in devices.iter_mut() {
        if labels.iter().filter(|l| **l == d.label).count() > 1 {
            d.label = format!("{} [{}]", d.label, d.id);
        }
    }
}

/// Whether a JACK server seems to be running (its shared-memory files exist).
pub fn jack_running() -> bool {
    std::fs::read_dir("/dev/shm").is_ok_and(|d| {
        d.flatten()
            .any(|e| e.file_name().to_string_lossy().starts_with("jack"))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_laptop_listing_is_the_system_default_and_the_codec() {
        let raw = crate::fake::alsa_laptop_listing();
        assert_eq!(raw.len(), 18);
        let got = alsa_inputs(&raw, "alsa:", false);
        assert_eq!(
            got,
            vec![
                InputDevice {
                    id: "alsa:default".into(),
                    label: SYSTEM_DEFAULT.into()
                },
                InputDevice {
                    id: "alsa:plughw:CARD=1,DEV=0".into(),
                    label: "HD-Audio Generic, ALC245 Analog".into()
                },
            ]
        );
        assert!(got.iter().all(|d| !d.id.ends_with(":null")));
        let with_jack = alsa_inputs(&raw, "alsa:", true);
        assert_eq!(with_jack[1].label, "JACK");
    }

    #[test]
    fn equal_labels_show_their_ids() {
        let mut d = vec![
            InputDevice {
                id: "a1".into(),
                label: "USB Mic".into(),
            },
            InputDevice {
                id: "a2".into(),
                label: "USB Mic".into(),
            },
            InputDevice::named("Line"),
        ];
        disambiguate(&mut d);
        assert_eq!(d[0].label, "USB Mic [a1]");
        assert_eq!(d[1].label, "USB Mic [a2]");
        assert_eq!(d[2].label, "Line");
    }
}
