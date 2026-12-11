//! The Pad FX parameter table, pads 1..16 in order, three parameters each (K1-K3).

use super::params::{EffectSpec, choice, default_params, exp, lin, pct};

pub const SPEEDS: [&str; 11] = [
    "2 bars", "1 bar", "1/2", "1/4", "1/4t", "1/8", "1/8t", "1/16", "1/16t", "1/32", "1/64",
];
pub const REPEAT_DIVS: [&str; 8] = [
    "1/4", "1/4t", "1/8", "1/8t", "1/16", "1/16t", "1/32", "1/64",
];
pub const DELAY_DIVS: [&str; 17] = [
    "1/1", "1/2", "1/4d", "1/4", "1/4t", "1/8d", "1/8", "1/8t", "1/16d", "1/16", "1/16t", "1/32d",
    "1/32", "1/32t", "1/64d", "1/64", "1/64t",
];
pub const COLOR_MODES: [&str; 6] = [
    "Cassette",
    "Flutter",
    "Tube Amp",
    "Vinyl",
    "Saturation",
    "Radio",
];

fn filter(name: &'static str) -> EffectSpec {
    EffectSpec {
        name,
        params: vec![
            Some(pct("Resonance", 0.4)),
            Some(choice("Speed", &SPEEDS, 1)),
            Some(pct("Range", 0.3)),
        ],
    }
}

fn spec(name: &'static str, params: [Option<super::params::ParamSpec>; 3]) -> EffectSpec {
    EffectSpec {
        name,
        params: params.into(),
    }
}

/// The 16 Pad FX.
pub fn pad_fx_specs() -> Vec<EffectSpec> {
    vec![
        spec(
            "Half Speed",
            [
                Some(choice("Speed", &["x1.5", "x2", "x4"], 1)),
                Some(pct("Mix", 1.0)),
                None,
            ],
        ),
        spec(
            "Chorus",
            [
                Some(lin("Rate", 0.4, 3.2, "Hz", 2, 0.25)),
                Some(pct("Depth", 0.5)),
                Some(pct("Feedback", 0.2)),
            ],
        ),
        spec(
            "Flanger",
            [
                Some(exp("Rate", 0.02, 10.0, "Hz", 2, 0.5)),
                Some(pct("Depth", 0.6)),
                Some(pct("Feedback", 0.5)),
            ],
        ),
        spec(
            "Phaser",
            [
                Some(pct("Feedback", 0.5)),
                Some(choice("Speed", &SPEEDS, 3)),
                Some(pct("Range", 0.7)),
            ],
        ),
        spec(
            "Comb Filter",
            [Some(choice("Speed", &SPEEDS, 3)), None, None],
        ),
        filter("LP Filter"),
        filter("HP Filter"),
        filter("BP Filter"),
        spec(
            "Ring Mod",
            [Some(lin("Max Freq", 40.0, 400.0, "Hz", 2, 0.5)), None, None],
        ),
        spec(
            "LoFi",
            [
                Some(lin("Bitcrush", 24.0, 2.0, "", 2, 0.75)),
                Some(pct("Decimator", 0.4)),
                None,
            ],
        ),
        spec("Color", [Some(choice("Mode", &COLOR_MODES, 0)), None, None]),
        spec(
            "Granulator",
            [
                Some(exp("Density", 1.0, 300.0, "/s", 1, 0.6)),
                Some(pct("Feedback", 0.2)),
                Some(exp("Grain Len", 10.0, 200.0, "ms", 1, 0.5)),
            ],
        ),
        spec(
            "Beat Repeat",
            [
                Some(choice("Division", &REPEAT_DIVS, 4)),
                Some(choice("Reverse", &["Off", "On"], 0)),
                Some(pct("Resonance", 0.0)),
            ],
        ),
        spec(
            "Rev Stepper",
            [
                Some(choice("Delay Time", &REPEAT_DIVS, 2)),
                Some(lin("Repeats", 2.0, 8.0, "", 0, 1.0 / 3.0)),
                None,
            ],
        ),
        spec(
            "Delay",
            [
                Some(choice("Time", &DELAY_DIVS, 6)),
                Some(pct("Feedback", 0.4)),
                Some(choice("Range", &["Normal", "X-Feedback", "Ping-Pong"], 0)),
            ],
        ),
        spec(
            "Reverb",
            [
                Some(lin("Pre-Delay", 0.0, 250.0, "ms", 0, 0.08)),
                Some(pct("Decay", 0.5)),
                Some(pct("Diffusion", 0.7)),
            ],
        ),
    ]
}

/// Normalised defaults of every Pad FX, as a new project holds them.
pub fn pad_fx_defaults() -> [[f64; 3]; 16] {
    let specs = pad_fx_specs();
    std::array::from_fn(|i| {
        let d = default_params(&specs[i], 3);
        [d[0], d[1], d[2]]
    })
}
