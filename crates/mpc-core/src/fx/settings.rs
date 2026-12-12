//! Effect settings as term-mpc's project file holds them under `knobFx`, `padFx`, `flexBeat` and
//! `compressor`. Field names follow the file (`type` is `kind`, `inBoost` is `in_boost`).
//! Reading follows term-mpc's validation rule for rule; nothing here touches files.

use serde_json::{Map, Value, json};

use super::FxCommand;
use super::compressor::CompressorSettings;
use super::flex_beat::FlexMode;
use super::knob::{KNOB_PARAMS, knob_fx_defaults};
use super::pad_fx::PAD_FX_SLOTS;
use super::pad_specs::pad_fx_defaults;
use crate::kit::PAD_COUNT;

const KEYS: [&str; 4] = ["knobFx", "padFx", "flexBeat", "compressor"];

#[derive(Debug, Clone, PartialEq)]
pub struct KnobFxSettings {
    pub on: bool,
    pub bypass: bool,
    /// The effect name; the file's `type`. Kept as read even when unknown.
    pub kind: String,
    pub params: [f64; KNOB_PARAMS],
    /// Pads (0..127) whose voices feed the Knob FX bus.
    pub pads: [bool; PAD_COUNT],
}

#[derive(Debug, Clone, PartialEq)]
pub struct PadFxSettings {
    pub params: [[f64; 3]; PAD_FX_SLOTS],
    pub latch: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FlexBeatSettings {
    pub mode: FlexMode,
    pub quantize: bool,
    pub mix: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FxSettings {
    pub knob_fx: KnobFxSettings,
    pub pad_fx: PadFxSettings,
    pub flex_beat: FlexBeatSettings,
    pub compressor: CompressorSettings,
}

impl Default for FxSettings {
    /// A new project's effects.
    fn default() -> Self {
        Self {
            knob_fx: KnobFxSettings {
                on: false,
                bypass: false,
                kind: "Delay".into(),
                params: knob_fx_defaults("Delay").unwrap_or([0.5; KNOB_PARAMS]),
                pads: [false; PAD_COUNT],
            },
            pad_fx: PadFxSettings {
                params: pad_fx_defaults(),
                latch: false,
            },
            flex_beat: FlexBeatSettings {
                mode: FlexMode::OneShot,
                quantize: true,
                mix: 1.0,
            },
            compressor: CompressorSettings::default(),
        }
    }
}

fn num(v: &Value, fallback: f64, lo: f64, hi: f64) -> f64 {
    match v.as_f64() {
        Some(x) if x.is_finite() => hi.min(lo.max(x)),
        _ => fallback,
    }
}

fn boolean(v: &Value, fallback: bool) -> bool {
    v.as_bool().unwrap_or(fallback)
}

fn obj(v: &Value) -> Option<&Map<String, Value>> {
    v.as_object()
}

const NULL: Value = Value::Null;

fn field<'a>(o: Option<&'a Map<String, Value>>, key: &str) -> &'a Value {
    o.and_then(|o| o.get(key)).unwrap_or(&NULL)
}

fn item(v: &Value, i: usize) -> &Value {
    v.as_array().and_then(|a| a.get(i)).unwrap_or(&NULL)
}

impl FxSettings {
    /// Reads the four effect keys of a project object; anything missing or malformed takes its
    /// default, as term-mpc's `validProject` does.
    pub fn from_project(project: &Value) -> Self {
        let d = Self::default();
        let k = obj(&project["knobFx"]);
        let p = obj(&project["padFx"]);
        let f = obj(&project["flexBeat"]);
        let c = obj(&project["compressor"]);
        let kind = match field(k, "type").as_str() {
            Some(s) if !s.is_empty() => s.to_string(),
            _ => d.knob_fx.kind.clone(),
        };
        let kd = knob_fx_defaults(&kind).unwrap_or([0.5; KNOB_PARAMS]);
        let kp = field(k, "params");
        let kpads = field(k, "pads");
        let pp = field(p, "params");
        Self {
            knob_fx: KnobFxSettings {
                on: boolean(field(k, "on"), d.knob_fx.on),
                bypass: boolean(field(k, "bypass"), d.knob_fx.bypass),
                params: std::array::from_fn(|i| num(item(kp, i), kd[i], 0.0, 1.0)),
                pads: std::array::from_fn(|i| boolean(item(kpads, i), false)),
                kind,
            },
            pad_fx: PadFxSettings {
                params: std::array::from_fn(|pad| {
                    let row = item(pp, pad);
                    std::array::from_fn(|i| num(item(row, i), d.pad_fx.params[pad][i], 0.0, 1.0))
                }),
                latch: boolean(field(p, "latch"), d.pad_fx.latch),
            },
            flex_beat: FlexBeatSettings {
                mode: field(f, "mode")
                    .as_str()
                    .and_then(FlexMode::parse)
                    .unwrap_or(d.flex_beat.mode),
                quantize: boolean(field(f, "quantize"), d.flex_beat.quantize),
                mix: num(field(f, "mix"), d.flex_beat.mix, 0.0, 1.0),
            },
            compressor: CompressorSettings {
                bypass: boolean(field(c, "bypass"), d.compressor.bypass),
                color: boolean(field(c, "color"), d.compressor.color),
                attack: num(field(c, "attack"), d.compressor.attack, 0.0, 1.0),
                release: num(field(c, "release"), d.compressor.release, 0.0, 1.0),
                amount: num(field(c, "amount"), d.compressor.amount, 0.0, 1.0),
                in_boost: num(field(c, "inBoost"), d.compressor.in_boost, 0.0, 1.0),
            },
        }
    }

    /// A project's effect settings.
    pub fn of_project(p: &crate::project::Project) -> Self {
        let mut keys = Map::new();
        for k in KEYS {
            if let Some(v) = p.rest.get(k) {
                keys.insert(k.into(), v.clone());
            }
        }
        Self::from_project(&Value::Object(keys))
    }

    /// Writes the settings into a project, only if they differ from what it holds, so a file
    /// with values the effects do not take (an unknown type, extra keys) stays as it was.
    pub fn store_in(&self, p: &mut crate::project::Project) -> bool {
        if *self == Self::of_project(p) {
            return false;
        }
        for (k, v) in self.to_project() {
            p.rest.insert(k.into(), v);
        }
        true
    }

    /// Follows a command sent to the running effects, for the settings that are saved.
    pub fn apply(&mut self, cmd: &FxCommand) {
        let unit = super::params::unit01;
        match *cmd {
            FxCommand::PadFxParam { pad, index, value } => {
                if let (Some(row), Some(v)) = (self.pad_fx.params.get_mut(pad), unit(value))
                    && index < 3
                {
                    row[index] = v;
                }
            }
            FxCommand::PadFxLatch(on) => self.pad_fx.latch = on,
            FxCommand::KnobFxParam { index, value } => {
                if let (Some(p), Some(v)) = (self.knob_fx.params.get_mut(index), unit(value)) {
                    *p = v;
                }
            }
            FxCommand::KnobFxOn(on) => self.knob_fx.on = on,
            FxCommand::KnobFxBypass(b) => self.knob_fx.bypass = b,
            FxCommand::KnobFxPad { pad, on } => {
                if let Some(p) = self.knob_fx.pads.get_mut(pad) {
                    *p = on.unwrap_or(!*p);
                }
            }
            FxCommand::KnobFxAll(on) => self.knob_fx.pads = [on; PAD_COUNT],
            FxCommand::FlexMode(m) => self.flex_beat.mode = m,
            FxCommand::FlexQuantize(on) => self.flex_beat.quantize = on,
            FxCommand::FlexMix(v) => {
                if let Some(v) = unit(v) {
                    self.flex_beat.mix = v;
                }
            }
            FxCommand::Compressor(patch) => self.compressor.patch(patch),
            FxCommand::PadFxDown { .. }
            | FxCommand::PadFxPressure { .. }
            | FxCommand::PadFxUp { .. }
            | FxCommand::PadFxUnlatch { .. }
            | FxCommand::PadFxLatchPad { .. }
            | FxCommand::FlexPad(_) => {}
        }
    }

    /// A new Knob FX type with its default parameters, as loading it does.
    pub fn set_knob_type(&mut self, name: &str) -> bool {
        let Some(params) = knob_fx_defaults(name) else {
            return false;
        };
        self.knob_fx.kind = name.to_string();
        self.knob_fx.params = params;
        true
    }

    /// The four keys with their values in term-mpc's key order.
    pub fn to_project(&self) -> [(&'static str, Value); 4] {
        let k = &self.knob_fx;
        let c = &self.compressor;
        [
            (
                "knobFx",
                json!({
                    "on": k.on,
                    "bypass": k.bypass,
                    "type": k.kind,
                    "params": k.params,
                    "pads": k.pads.to_vec(),
                }),
            ),
            (
                "padFx",
                json!({ "params": self.pad_fx.params, "latch": self.pad_fx.latch }),
            ),
            (
                "flexBeat",
                json!({
                    "mode": self.flex_beat.mode.as_str(),
                    "quantize": self.flex_beat.quantize,
                    "mix": self.flex_beat.mix,
                }),
            ),
            (
                "compressor",
                json!({
                    "bypass": c.bypass,
                    "color": c.color,
                    "attack": c.attack,
                    "release": c.release,
                    "amount": c.amount,
                    "inBoost": c.in_boost,
                }),
            ),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn malformed_fields_take_defaults_and_values_clamp() {
        let raw = json!({
            "knobFx": { "on": true, "type": "Pumper", "params": [2, -1, "x", null, 0.25], "pads": [true, 1] },
            "padFx": { "params": [[0.1, 0.2, 0.3], "bad"], "latch": "yes" },
            "flexBeat": { "mode": "loop", "mix": 7 },
            "compressor": { "bypass": false, "inBoost": 0.5, "attack": "fast" },
        });
        let s = FxSettings::from_project(&raw);
        let d = FxSettings::default();
        let pumper = knob_fx_defaults("Pumper").unwrap();
        assert!(s.knob_fx.on && !s.knob_fx.bypass);
        assert_eq!(s.knob_fx.kind, "Pumper");
        assert_eq!(&s.knob_fx.params[..2], &[1.0, 0.0]);
        assert_eq!(s.knob_fx.params[2], pumper[2]);
        assert_eq!(s.knob_fx.params[4], 0.25);
        assert!(s.knob_fx.pads[0] && !s.knob_fx.pads[1]);
        assert_eq!(s.pad_fx.params[0], [0.1, 0.2, 0.3]);
        assert_eq!(s.pad_fx.params[1], d.pad_fx.params[1]);
        assert!(!s.pad_fx.latch);
        assert_eq!(s.flex_beat.mode, FlexMode::Loop);
        assert_eq!(s.flex_beat.mix, 1.0);
        assert!(!s.compressor.bypass);
        assert_eq!(s.compressor.in_boost, 0.5);
        assert_eq!(s.compressor.attack, 0.3);
        assert_eq!(FxSettings::from_project(&json!({})), d);
        let unknown = FxSettings::from_project(&json!({ "knobFx": { "type": "Nope" } }));
        assert_eq!(unknown.knob_fx.params, [0.5; KNOB_PARAMS]);
    }

    #[test]
    fn written_settings_read_back_equal() {
        let mut s = FxSettings::default();
        s.knob_fx.kind = "Reverb Large".into();
        s.knob_fx.pads[3] = true;
        s.pad_fx.params[15][1] = 0.9;
        s.flex_beat.quantize = false;
        s.compressor.color = true;
        let mut project = Map::new();
        for (k, v) in s.to_project() {
            project.insert(k.into(), v);
        }
        assert_eq!(FxSettings::from_project(&Value::Object(project)), s);
    }

    #[test]
    fn the_mirror_follows_the_running_effects() {
        use crate::fx::Fx;
        use crate::fx::compressor::CompressorPatch;
        use crate::fx::flex_beat::FlexMode;
        let cmds = [
            FxCommand::KnobFxOn(true),
            FxCommand::KnobFxParam {
                index: 2,
                value: 0.3,
            },
            FxCommand::KnobFxParam {
                index: 9,
                value: 0.3,
            },
            FxCommand::KnobFxParam {
                index: 0,
                value: f64::NAN,
            },
            FxCommand::KnobFxParam {
                index: 1,
                value: 4.0,
            },
            FxCommand::KnobFxBypass(true),
            FxCommand::KnobFxPad { pad: 7, on: None },
            FxCommand::KnobFxPad { pad: 7, on: None },
            FxCommand::KnobFxPad {
                pad: 9,
                on: Some(true),
            },
            FxCommand::KnobFxAll(true),
            FxCommand::KnobFxPad {
                pad: 3,
                on: Some(false),
            },
            FxCommand::PadFxParam {
                pad: 4,
                index: 1,
                value: -2.0,
            },
            FxCommand::PadFxParam {
                pad: 99,
                index: 1,
                value: 0.5,
            },
            FxCommand::PadFxLatch(true),
            FxCommand::FlexMode(FlexMode::Loop),
            FxCommand::FlexQuantize(false),
            FxCommand::FlexMix(0.4),
            FxCommand::FlexMix(f64::INFINITY),
            FxCommand::Compressor(CompressorPatch {
                bypass: Some(false),
                amount: Some(0.9),
                attack: Some(f64::NAN),
                ..CompressorPatch::default()
            }),
        ];
        let mut fx = Fx::new(44_100);
        let mut mirror = fx.settings();
        for c in cmds {
            fx.apply(c);
            mirror.apply(&c);
            assert_eq!(mirror, fx.settings(), "after {c:?}");
        }
        assert!(fx.load_knob_fx("Pumper") && mirror.set_knob_type("Pumper"));
        assert_eq!(mirror, fx.settings());
    }

    #[test]
    fn storing_unchanged_settings_leaves_the_file_alone() {
        let mut p = crate::project::Project::new("t");
        p.rest
            .insert("knobFx".into(), json!({ "type": "Nope", "extra": 1 }));
        let s = FxSettings::of_project(&p);
        assert!(!s.store_in(&mut p));
        assert_eq!(p.rest["knobFx"], json!({ "type": "Nope", "extra": 1 }));
        let mut on = s.clone();
        on.knob_fx.on = true;
        assert!(on.store_in(&mut p));
        assert_eq!(FxSettings::of_project(&p), on);
    }
}
