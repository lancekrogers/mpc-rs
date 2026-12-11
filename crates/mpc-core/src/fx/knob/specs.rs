//! Knob FX parameter tables. Slots follow KNOBS: K1, K2, K3, SHIFT+K1..K3.

use crate::fx::params::{EffectSpec, ParamSpec, choice, exp, lin, pct};

pub const DELAY_SYNC: [&str; 20] = [
    "1/32", "1/16T", "1/32D", "1/16", "1/8T", "1/16D", "1/8", "1/4T", "1/8D", "1/4", "2/4T",
    "1/4D", "2/4", "5/8", "3/4", "7/8", "4/4", "5/4", "6/4", "8/4",
];
pub const DIFF_SYNC: [&str; 17] = [
    "1/64", "1/32", "1/16T", "1/32D", "1/16", "1/8T", "1/16D", "1/8", "1/4T", "1/8D", "1/4",
    "1/2T", "1/4D", "2/4", "4/4T", "3/4", "4/4",
];
pub const TAPE_TIMES: [&str; 9] = [
    "1", "1/2", "1/2.", "1/4", "1/4.", "1/8", "1/8.", "1/16", "1/16.",
];
pub const PUMP_SPEEDS: [&str; 11] = [
    "Bar", "1/2", "1/2T", "1/4", "1/4T", "1/8", "1/8T", "1/16", "1/16T", "1/32", "1/32T",
];
pub const CABS: [&str; 11] = [
    "D.I.",
    "Brit",
    "1x8\"",
    "1x12\"",
    "2x10\"",
    "2x12",
    "4x10\"",
    "4x12\"",
    "1x15\" Bass",
    "4x10\" Bass",
    "Radio",
];
pub const CLIP_SHAPES: [&str; 3] = ["Tanh", "Sine", "Parabolic"];
pub const PHASER_MODELS: [&str; 4] = ["Vibe", "Stone", "Ninety", "Tron"];
/// Display names only; projects store the index. term-mpc names the machines these imitate.
pub const VINTAGE_TYPES: [&str; 4] = ["16-bit 44k", "12-bit 40k", "12-bit 26k", "12-bit 26k Ring"];
const OFF_ON: [&str; 2] = ["Off", "On"];

fn n100(label: &'static str, def: f64) -> ParamSpec {
    lin(label, 0.0, 100.0, "", 0, def / 100.0)
}

fn sync_index(list: &[&str], name: &str) -> f64 {
    list.iter()
        .position(|n| *n == name)
        .map_or(-1.0, |i| i as f64)
        / (list.len() - 1) as f64
}

fn effect(name: &'static str, params: [Option<ParamSpec>; 6]) -> EffectSpec {
    EffectSpec {
        name,
        params: params.into(),
    }
}

fn reverb(name: &'static str, seconds: f64) -> EffectSpec {
    effect(
        name,
        [
            Some(lin("Pre-Delay", 0.0, 250.0, "ms", 0, 0.04)),
            Some(
                exp("Time", 0.4, 71.5, "s", 1, 0.0)
                    .with_max_inf()
                    .at(seconds),
            ),
            Some(pct("Mix", 0.3)),
            Some(pct("ER/Tail Mix", 0.6)),
            Some(pct("Density", 0.6)),
            Some(exp("Low Cut", 1.0, 1000.0, "Hz", 0, 0.0).at(40.0)),
        ],
    )
}

/// The 28 Knob FX in FX SELECT order.
pub fn knob_fx_specs() -> Vec<EffectSpec> {
    vec![
        effect(
            "Delay",
            [
                Some(
                    exp("Time", 1.0, 2000.0, "ms", 0, sync_index(&DELAY_SYNC, "1/8"))
                        .synced(3, &DELAY_SYNC),
                ),
                Some(pct("Feedback", 0.35)),
                Some(pct("Mix", 0.3)),
                Some(choice("Sync", &OFF_ON, 1)),
                Some(exp("Damping", 1000.0, 20000.0, "Hz", 2, 0.0).at(8000.0)),
                Some(pct("Width", 1.0)),
            ],
        ),
        effect(
            "Diff Delay",
            [
                Some(
                    exp("Time", 1.0, 1000.0, "ms", 0, sync_index(&DIFF_SYNC, "1/8"))
                        .synced(3, &DIFF_SYNC),
                ),
                Some(pct("Feedback", 0.4)),
                Some(pct("Mix", 0.3)),
                Some(choice("Sync", &OFF_ON, 1)),
                Some(pct("Diffusion", 0.5)),
                Some(pct("High Damp", 0.3)),
            ],
        ),
        effect(
            "Tape Delay",
            [
                Some(choice("Time", &TAPE_TIMES, 5)),
                Some(n100("Feedback", 40.0)),
                Some(n100("Mix", 30.0)),
                Some(n100("Wow/Flut", 20.0)),
                Some(n100("Ramp", 30.0)),
                Some(n100("Spread", 30.0)),
            ],
        ),
        effect(
            "Sample Delay",
            [
                Some(lin("Left", 0.0, 250.0, "ms", 1, 0.0)),
                Some(lin("Right", 0.0, 250.0, "ms", 1, 0.04)),
                None,
                None,
                None,
                None,
            ],
        ),
        reverb("Reverb Small", 0.9),
        reverb("Reverb Medium", 2.0),
        reverb("Reverb Large", 4.5),
        effect(
            "Spring Reverb",
            [
                Some(lin("Pre-Delay", 0.0, 250.0, "ms", 0, 0.0)),
                Some(lin("Time", 1.0, 10.0, "s", 1, 1.0 / 9.0)),
                Some(pct("Mix", 0.3)),
                Some(pct("Width", 0.7)),
                Some(pct("Diffusion", 0.5)),
                Some(exp("Low Cut", 20.0, 1000.0, "Hz", 1, 0.0).at(150.0)),
            ],
        ),
        effect(
            "HP Filter",
            [
                Some(exp("Frequency", 10.0, 19999.0, "Hz", 0, 0.0).at(200.0)),
                Some(n100("Resonance", 0.0)),
                None,
                None,
                None,
                None,
            ],
        ),
        effect(
            "LP Filter",
            [
                Some(exp("Frequency", 22.0, 19999.0, "Hz", 0, 0.0).at(3000.0)),
                Some(n100("Resonance", 0.0)),
                None,
                None,
                None,
                None,
            ],
        ),
        effect(
            "BP Filter",
            [
                Some(exp("Frequency", 55.0, 20000.0, "Hz", 1, 0.0).at(1000.0)),
                Some(lin("Resonance", 0.7, 20.0, "", 1, 0.0).at(1.5)),
                None,
                None,
                None,
                None,
            ],
        ),
        effect(
            "Bus Compressor",
            [
                Some(n100("Attack", 30.0)),
                Some(n100("Release", 40.0)),
                Some(lin("Threshold", -50.0, 0.0, "dB", 0, 0.0).at(-18.0)),
                Some(lin("Ratio", 1.0, 20.0, "", 0, 0.0).at(4.0)),
                Some(lin("Output", -6.0, 24.0, "dB", 0, 0.0).at(0.0)),
                Some(n100("Mix", 100.0)),
            ],
        ),
        effect(
            "Limiter",
            [
                Some(lin("Gain", -12.0, 36.0, "dB", 1, 0.0).at(0.0)),
                Some(lin("Ceiling", -24.0, 0.0, "dB", 1, 0.0).at(-0.3)),
                Some(exp("Release", 10.0, 10000.0, "ms", 1, 0.0).at(100.0)),
                None,
                None,
                None,
            ],
        ),
        effect(
            "Pumper",
            [
                Some(choice("Speed", &PUMP_SPEEDS, 3)),
                Some(pct("Shape", 0.5)),
                Some(pct("Depth", 0.7)),
                Some(pct("Attack", 0.1)),
                Some(pct("Hold", 0.1)),
                Some(pct("Release", 0.5)),
            ],
        ),
        effect(
            "Transient",
            [
                Some(lin("Attack", -100.0, 100.0, "%", 0, 0.5)),
                Some(pct("Shape", 0.5)),
                Some(lin("Sustain", -100.0, 100.0, "%", 0, 0.5)),
                None,
                None,
                None,
            ],
        ),
        effect(
            "Noise Gate",
            [
                Some(lin("Threshold", -120.0, 0.0, "dB", 1, 0.0).at(-50.0)),
                Some(lin("Depth", 0.0, -120.0, "dB", 0, 0.0).at(-120.0)),
                None,
                Some(exp("Attack", 0.01, 1000.0, "ms", 2, 0.0).at(1.0)),
                Some(lin("Hold", 0.0, 1000.0, "ms", 0, 0.0).at(50.0)),
                Some(exp("Release", 1.0, 3000.0, "ms", 2, 0.0).at(100.0)),
            ],
        ),
        effect(
            "Amp Sim",
            [
                Some(choice("Cab Model", &CABS, 1)),
                Some(lin("Drive", 0.0, 11.0, "", 1, 0.0).at(4.0)),
                Some(pct("Soft Clip", 0.5)),
                Some(lin("Bass", -12.0, 12.0, "dB", 1, 0.5)),
                Some(lin("Mid", -12.0, 12.0, "dB", 1, 0.5)),
                Some(lin("Treble", -12.0, 12.0, "dB", 1, 0.5)),
            ],
        ),
        effect(
            "Tube Drive",
            [
                Some(pct("Drive", 0.3)),
                Some(lin("Headroom", -30.0, 0.0, "dB", 1, 0.0).at(-6.0)),
                Some(pct("Saturation", 0.3)),
                None,
                None,
                None,
            ],
        ),
        effect(
            "Soft Clipper",
            [
                Some(exp("Drive", 1.0, 10000.0, "%", 1, 0.0).at(100.0)),
                Some(choice("Shape", &CLIP_SHAPES, 0)),
                Some(pct("Mix", 1.0)),
                Some(choice("True Peak", &OFF_ON, 0)),
                Some(exp("Rel Time", 0.1, 100.0, "ms", 1, 0.0).at(10.0)),
                Some(lin("Post Lvl", -80.0, 0.0, "dB", 1, 1.0).with_min_inf()),
            ],
        ),
        effect(
            "Ensemble",
            [
                Some(exp("Rate", 0.1, 10.0, "Hz", 1, 0.0).at(0.8)),
                Some(lin("Depth", 0.0, 24.0, "ms", 2, 0.0).at(4.0)),
                Some(pct("Mix", 0.5)),
                Some(lin("Delay", 0.0, 24.0, "ms", 2, 0.0).at(8.0)),
                Some(pct("Shimmer", 0.3)),
                Some(pct("Width", 0.8)),
            ],
        ),
        effect(
            "Multi-Chorus",
            [
                Some(exp("Rate", 0.1, 10.0, "Hz", 1, 0.0).at(0.6)),
                Some(lin("Depth", 0.0, 24.0, "ms", 2, 0.0).at(3.0)),
                Some(pct("Mix", 0.5)),
                Some(choice("Voices", &["3", "4", "6"], 1)),
                Some(lin("Delay", 0.0, 24.0, "ms", 2, 0.0).at(10.0)),
                None,
            ],
        ),
        effect(
            "Phaser",
            [
                Some(exp("Rate", 0.1, 10.0, "Hz", 2, 0.0).at(0.5)),
                Some(pct("Depth", 0.7)),
                Some(pct("Mix", 0.5)),
                Some(choice("Model", &PHASER_MODELS, 0)),
                Some(pct("Feedback", 0.3)),
                None,
            ],
        ),
        effect(
            "Flanger",
            [
                Some(exp("Rate", 0.02, 10.0, "Hz", 2, 0.0).at(0.25)),
                Some(pct("Depth", 0.6)),
                Some(pct("Mix", 0.5)),
                Some(pct("Feedback", 0.5)),
                None,
                None,
            ],
        ),
        effect(
            "Auto-Wah",
            [
                Some(n100("Sens", 60.0)),
                Some(n100("Resonance", 50.0)),
                Some(pct("Mix", 1.0)),
                Some(n100("Center", 30.0)),
                Some(n100("Attack", 20.0)),
                Some(n100("Release", 40.0)),
            ],
        ),
        effect(
            "Auto-Pan",
            [
                Some(n100("Rate", 30.0)),
                None,
                Some(pct("Mix", 1.0)),
                None,
                None,
                None,
            ],
        ),
        effect(
            "Vintage Emulator",
            [
                Some(choice("Type", &VINTAGE_TYPES, 1)),
                None,
                None,
                None,
                None,
                None,
            ],
        ),
        effect(
            "Vinyl Emulator",
            [
                Some(n100("Tone", 60.0)),
                Some(pct("Crackle", 0.3)),
                Some(lin("Pitch", 10.0, 100.0, "%", 0, 0.2)),
                None,
                None,
                None,
            ],
        ),
        effect(
            "Tape Emulator",
            [
                Some(lin("Wow", 10.0, 100.0, "%", 0, 0.2)),
                Some(lin("Noise", 10.0, 100.0, "%", 0, 0.1)),
                Some(lin("Pitch", 20.0, 100.0, "%", 0, 0.1)),
                None,
                None,
                None,
            ],
        ),
    ]
}

/// Index of the parameter that is a dry/wet Mix. Mix 0 bypasses the effect exactly.
pub fn mix_index(spec: &EffectSpec) -> Option<usize> {
    spec.params
        .iter()
        .position(|p| p.as_ref().is_some_and(|p| p.label == "Mix"))
}
