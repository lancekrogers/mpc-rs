//! Sampling sources: the guide's eight and what each is on a computer, and which channels of
//! an input device make the stereo pair or the single channel a take records.

/// Device channels (0-based) feeding a take's left and right.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputChannels {
    /// Two channels as left and right. On a one-channel device the first pair is that
    /// channel on both sides.
    Stereo(u16, u16),
    /// One channel on both sides.
    Mono(u16),
}

impl Default for InputChannels {
    fn default() -> Self {
        InputChannels::Stereo(0, 1)
    }
}

impl InputChannels {
    /// The device channels to read for left and right, or why `device_channels` cannot
    /// give them.
    pub fn pick(self, device_channels: usize) -> Result<[usize; 2], String> {
        let n = device_channels.max(1);
        match self {
            InputChannels::Stereo(0, 1) if n == 1 => Ok([0, 0]),
            InputChannels::Stereo(a, b) if (a as usize) < n && (b as usize) < n => {
                Ok([a as usize, b as usize])
            }
            InputChannels::Mono(c) if (c as usize) < n => Ok([c as usize; 2]),
            _ => Err(format!(
                "the device has {n} channel{}; {} was chosen",
                if n == 1 { "" } else { "s" },
                self.key()
            )),
        }
    }

    /// 1-based, as a setting: "1+2", "3+4", "1", "2".
    pub fn key(self) -> String {
        match self {
            InputChannels::Stereo(a, b) => format!("{}+{}", a + 1, b + 1),
            InputChannels::Mono(c) => format!("{}", c + 1),
        }
    }

    pub fn from_key(key: &str) -> Option<InputChannels> {
        let ch = |s: &str| {
            s.trim()
                .parse::<u16>()
                .ok()
                .filter(|&c| c >= 1)
                .map(|c| c - 1)
        };
        match key.split_once('+') {
            Some((a, b)) => Some(InputChannels::Stereo(ch(a)?, ch(b)?)),
            None => Some(InputChannels::Mono(ch(key)?)),
        }
    }
}

/// The guide's Source list, in its order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuideSource {
    Mic,
    Rear,
    RearL,
    RearR,
    Resample,
    Usb,
    UsbL,
    UsbR,
}

/// What a source is on a computer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OnComputer {
    /// The system's default input (the built-in microphone on a laptop).
    DefaultInput(InputChannels),
    /// The input device the user chose.
    ChosenInput(InputChannels),
    /// The engine's own output.
    Resample,
    /// Audio sent to the device by a USB host: the app would have to be an audio device
    /// for another computer.
    NeedsHardware,
}

impl GuideSource {
    pub const ALL: [GuideSource; 8] = [
        GuideSource::Mic,
        GuideSource::Rear,
        GuideSource::RearL,
        GuideSource::RearR,
        GuideSource::Resample,
        GuideSource::Usb,
        GuideSource::UsbL,
        GuideSource::UsbR,
    ];

    pub fn label(self) -> &'static str {
        match self {
            GuideSource::Mic => "Mic",
            GuideSource::Rear => "Rear",
            GuideSource::RearL => "Rear L",
            GuideSource::RearR => "Rear R",
            GuideSource::Resample => "Resample",
            GuideSource::Usb => "USB",
            GuideSource::UsbL => "USB L",
            GuideSource::UsbR => "USB R",
        }
    }

    pub fn on_computer(self) -> OnComputer {
        match self {
            GuideSource::Mic => OnComputer::DefaultInput(InputChannels::Stereo(0, 1)),
            GuideSource::Rear => OnComputer::ChosenInput(InputChannels::Stereo(0, 1)),
            GuideSource::RearL => OnComputer::ChosenInput(InputChannels::Mono(0)),
            GuideSource::RearR => OnComputer::ChosenInput(InputChannels::Mono(1)),
            GuideSource::Resample => OnComputer::Resample,
            GuideSource::Usb | GuideSource::UsbL | GuideSource::UsbR => OnComputer::NeedsHardware,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn channels_pick_pairs_singles_and_refuse_what_the_device_lacks() {
        assert_eq!(InputChannels::default().pick(2), Ok([0, 1]));
        assert_eq!(InputChannels::default().pick(1), Ok([0, 0]));
        assert_eq!(InputChannels::Stereo(2, 3).pick(4), Ok([2, 3]));
        assert_eq!(InputChannels::Mono(1).pick(2), Ok([1, 1]));
        assert!(
            InputChannels::Mono(1)
                .pick(1)
                .unwrap_err()
                .contains("1 channel; 2")
        );
        assert!(InputChannels::Stereo(2, 3).pick(2).is_err());
        for c in [
            InputChannels::Stereo(0, 1),
            InputChannels::Stereo(2, 3),
            InputChannels::Mono(4),
        ] {
            assert_eq!(InputChannels::from_key(&c.key()), Some(c));
        }
        assert_eq!(InputChannels::from_key("0"), None);
        assert_eq!(InputChannels::from_key("x+1"), None);
    }

    #[test]
    fn every_guide_source_has_a_place() {
        let names: Vec<_> = GuideSource::ALL.iter().map(|s| s.label()).collect();
        assert_eq!(
            names,
            [
                "Mic", "Rear", "Rear L", "Rear R", "Resample", "USB", "USB L", "USB R"
            ]
        );
        assert_eq!(
            GuideSource::RearR.on_computer(),
            OnComputer::ChosenInput(InputChannels::Mono(1))
        );
        let hardware = GuideSource::ALL
            .iter()
            .filter(|s| s.on_computer() == OnComputer::NeedsHardware)
            .count();
        assert_eq!(hardware, 3);
    }
}
