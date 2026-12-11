use serde_json::Value;

use crate::params::{clamp_volume_db, js_round};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FilterType {
    #[default]
    Off,
    Classic,
    Lpf2,
    Lpf4,
    Hpf2,
    Hpf4,
    Bpf2,
    Bpf4,
}

impl FilterType {
    pub const ALL: [FilterType; 8] = [
        FilterType::Off,
        FilterType::Classic,
        FilterType::Lpf2,
        FilterType::Lpf4,
        FilterType::Hpf2,
        FilterType::Hpf4,
        FilterType::Bpf2,
        FilterType::Bpf4,
    ];

    pub fn name(self) -> &'static str {
        match self {
            FilterType::Off => "off",
            FilterType::Classic => "classic",
            FilterType::Lpf2 => "lpf2",
            FilterType::Lpf4 => "lpf4",
            FilterType::Hpf2 => "hpf2",
            FilterType::Hpf4 => "hpf4",
            FilterType::Bpf2 => "bpf2",
            FilterType::Bpf4 => "bpf4",
        }
    }
}

/// Where a decay stage is measured from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DecayFrom {
    Start,
    #[default]
    End,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum Warp {
    #[default]
    Off,
    /// The Start..End window lasts `beats` at the current tempo.
    Seq,
    /// 50..200 % of the original length.
    Percent(f64),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WarpMode {
    #[default]
    Stretch,
    Pitch,
}

/// One pad's Sample Mode parameters, with term-mpc's ranges and defaults.
#[derive(Debug, Clone, PartialEq)]
pub struct PadParams {
    pub sample: Option<usize>,
    pub start: f64,
    pub end: f64,
    pub loop_point: f64,
    pub looping: bool,
    pub loop_lock: bool,
    pub reverse: bool,
    pub note_on: bool,
    pub mute: bool,
    /// dB, -inf for silence.
    pub volume_db: f64,
    /// -50 (left) to 50 (right).
    pub pan: f64,
    pub amp_attack: f64,
    pub amp_decay: f64,
    pub amp_decay_from: DecayFrom,
    pub vel_sens: f64,
    pub semi: f64,
    /// Cents.
    pub fine: f64,
    pub warp: Warp,
    pub warp_mode: WarpMode,
    pub beats: f64,
    pub mono: bool,
    /// 0 = none, 1..16.
    pub mute_group: u8,
    /// 0 = none, else the pad (1..16) in the same bank that plays along.
    pub pad_link: u8,
    /// Start delay as a fraction of one beat.
    pub offset: f64,
    pub cutoff: f64,
    pub reso: f64,
    pub filter_type: FilterType,
    pub fenv_attack: f64,
    pub fenv_decay: f64,
    pub fenv_decay_from: DecayFrom,
    pub fenv_depth: f64,
}

impl Default for PadParams {
    fn default() -> Self {
        Self {
            sample: None,
            start: 0.0,
            end: 1.0,
            loop_point: 0.0,
            looping: false,
            loop_lock: true,
            reverse: false,
            note_on: false,
            mute: false,
            volume_db: 0.0,
            pan: 0.0,
            amp_attack: 0.0,
            amp_decay: 0.0,
            amp_decay_from: DecayFrom::End,
            vel_sens: 127.0,
            semi: 0.0,
            fine: 0.0,
            warp: Warp::Off,
            warp_mode: WarpMode::Stretch,
            beats: 4.0,
            mono: false,
            mute_group: 0,
            pad_link: 0,
            offset: 0.0,
            cutoff: 127.0,
            reso: 0.0,
            filter_type: FilterType::Off,
            fenv_attack: 0.0,
            fenv_decay: 0.0,
            fenv_decay_from: DecayFrom::End,
            fenv_depth: 0.0,
        }
    }
}

impl PadParams {
    /// Reads a term-mpc pad object, clamping every field as term-mpc does; the sample id is left to the caller.
    pub fn from_json(v: &Value) -> PadParams {
        let d = PadParams::default();
        if !v.is_object() {
            return d;
        }
        let num = |k: &str, def: f64, lo: f64, hi: f64| {
            v[k].as_f64()
                .filter(|x| x.is_finite())
                .map_or(def, |x| x.max(lo).min(hi))
        };
        let int = |k: &str, def: f64, lo: f64, hi: f64| js_round(num(k, def, lo, hi));
        let flag = |k: &str, def: bool| v[k].as_bool().unwrap_or(def);
        let from = |k: &str, def: DecayFrom| match v[k].as_str() {
            Some("start") => DecayFrom::Start,
            Some("end") => DecayFrom::End,
            _ => def,
        };
        let start = num("start", d.start, 0.0, 1.0);
        let end = num("end", d.end, 0.0, 1.0);
        let warp = match &v["warp"] {
            Value::String(s) if s == "off" => Warp::Off,
            Value::String(s) if s == "seq" => Warp::Seq,
            Value::Number(_) => Warp::Percent(int("warp", 100.0, 50.0, 200.0)),
            _ => d.warp,
        };
        PadParams {
            sample: None,
            start: start.min(end),
            end: start.max(end),
            loop_point: num("loopPoint", d.loop_point, 0.0, 1.0),
            looping: flag("loop", d.looping),
            loop_lock: flag("loopLock", d.loop_lock),
            reverse: flag("reverse", d.reverse),
            note_on: flag("noteOn", d.note_on),
            mute: flag("mute", d.mute),
            volume_db: volume(v.get("volumeDb"), d.volume_db),
            pan: int("pan", d.pan, -50.0, 50.0),
            amp_attack: int("ampAttack", d.amp_attack, 0.0, 127.0),
            amp_decay: int("ampDecay", d.amp_decay, 0.0, 127.0),
            amp_decay_from: from("ampDecayFrom", d.amp_decay_from),
            vel_sens: int("velSens", d.vel_sens, 0.0, 127.0),
            semi: int("semi", d.semi, -24.0, 24.0),
            fine: int("fine", d.fine, -90.0, 90.0),
            warp,
            warp_mode: match v["warpMode"].as_str() {
                Some("pitch") => WarpMode::Pitch,
                Some("stretch") => WarpMode::Stretch,
                _ => d.warp_mode,
            },
            beats: num("beats", d.beats, 0.25, 128.0),
            mono: v["poly"].as_str() == Some("mono"),
            mute_group: int("muteGroup", 0.0, 0.0, 16.0) as u8,
            pad_link: int("padLink", 0.0, 0.0, 16.0) as u8,
            offset: num("offset", d.offset, 0.0, 1.0),
            cutoff: int("cutoff", d.cutoff, 0.0, 127.0),
            reso: int("reso", d.reso, 0.0, 127.0),
            filter_type: v["filterType"]
                .as_str()
                .and_then(|s| FilterType::ALL.into_iter().find(|t| t.name() == s))
                .unwrap_or(d.filter_type),
            fenv_attack: int("fenvAttack", d.fenv_attack, 0.0, 127.0),
            fenv_decay: int("fenvDecay", d.fenv_decay, 0.0, 127.0),
            fenv_decay_from: from("fenvDecayFrom", d.fenv_decay_from),
            fenv_depth: int("fenvDepth", d.fenv_depth, 0.0, 127.0),
        }
    }
}

/// JSON has no -Infinity; term-mpc writes "-inf" (or null) for a silent volume.
pub(crate) fn volume(v: Option<&Value>, fallback: f64) -> f64 {
    match v {
        None => fallback,
        Some(Value::String(s)) if s == "-inf" => f64::NEG_INFINITY,
        Some(Value::Null) => f64::NEG_INFINITY,
        Some(other) => other
            .as_f64()
            .filter(|x| x.is_finite())
            .map_or(fallback, clamp_volume_db),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn missing_fields_take_defaults() {
        assert_eq!(PadParams::from_json(&json!({})), PadParams::default());
        assert_eq!(PadParams::from_json(&json!(3)), PadParams::default());
    }

    #[test]
    fn values_are_clamped_and_rounded_as_term_mpc() {
        let p = PadParams::from_json(&json!({
            "start": 0.8, "end": 0.2, "pan": -70, "semi": 2.5, "fine": -2.5,
            "volumeDb": 12, "warp": 300, "muteGroup": 40, "filterType": "bpf4",
            "poly": "mono", "fenvDecayFrom": "start", "beats": 0, "cutoff": "x"
        }));
        assert_eq!((p.start, p.end), (0.2, 0.8));
        assert_eq!((p.pan, p.semi, p.fine), (-50.0, 3.0, -2.0));
        assert_eq!(p.volume_db, 6.0);
        assert_eq!(p.warp, Warp::Percent(200.0));
        assert_eq!(p.mute_group, 16);
        assert_eq!(p.filter_type, FilterType::Bpf4);
        assert!(p.mono);
        assert_eq!(p.fenv_decay_from, DecayFrom::Start);
        assert_eq!(p.beats, 0.25);
        assert_eq!(p.cutoff, 127.0);
        let silent = PadParams::from_json(&json!({"volumeDb": "-inf"}));
        assert_eq!(silent.volume_db, f64::NEG_INFINITY);
        assert_eq!(
            PadParams::from_json(&json!({"volumeDb": -80})).volume_db,
            f64::NEG_INFINITY
        );
        assert_eq!(
            PadParams::from_json(&json!({"warp": "seq"})).warp,
            Warp::Seq
        );
    }
}
