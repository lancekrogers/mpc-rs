//! Effect parameter metadata. Projects store each parameter normalised to 0..1; a spec maps
//! that to display units, so a screen can draw any effect page from the table alone.

use crate::params::js_round;

pub const KNOBS: [&str; 6] = ["K1", "K2", "K3", "SHIFT+K1", "SHIFT+K2", "SHIFT+K3"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Curve {
    Linear,
    Exp,
    Choice,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParamSpec {
    pub label: &'static str,
    /// Display-unit range; for choices this is 0..choices.len()-1.
    pub min: f64,
    pub max: f64,
    /// Normalised 0..1.
    pub default: f64,
    pub unit: &'static str,
    pub curve: Curve,
    pub decimals: usize,
    pub choices: Option<&'static [&'static str]>,
    /// Normalised 0 means -Infinity.
    pub min_inf: bool,
    /// Normalised 1 means +Infinity.
    pub max_inf: bool,
    /// While parameter `.0` of the same effect is on (>= 0.5), this one picks from `.1`.
    pub sync: Option<(usize, &'static [&'static str])>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EffectSpec {
    pub name: &'static str,
    /// Indexed like KNOBS; None where there is no parameter.
    pub params: Vec<Option<ParamSpec>>,
}

pub fn lin(
    label: &'static str,
    min: f64,
    max: f64,
    unit: &'static str,
    decimals: usize,
    def: f64,
) -> ParamSpec {
    ParamSpec {
        label,
        min,
        max,
        default: def,
        unit,
        curve: Curve::Linear,
        decimals,
        choices: None,
        min_inf: false,
        max_inf: false,
        sync: None,
    }
}

pub fn exp(
    label: &'static str,
    min: f64,
    max: f64,
    unit: &'static str,
    decimals: usize,
    def: f64,
) -> ParamSpec {
    ParamSpec {
        curve: Curve::Exp,
        ..lin(label, min, max, unit, decimals, def)
    }
}

pub fn pct(label: &'static str, def: f64) -> ParamSpec {
    lin(label, 0.0, 100.0, "%", 0, def)
}

pub fn choice(
    label: &'static str,
    choices: &'static [&'static str],
    def_index: usize,
) -> ParamSpec {
    let n = choices.len();
    ParamSpec {
        curve: Curve::Choice,
        choices: Some(choices),
        default: if n > 1 {
            def_index as f64 / (n - 1) as f64
        } else {
            0.0
        },
        ..lin(label, 0.0, (n - 1) as f64, "", 0, 0.0)
    }
}

impl ParamSpec {
    /// The same parameter with its default at display value `value`.
    pub fn at(self, value: f64) -> Self {
        let default = param_norm(&self, value);
        Self { default, ..self }
    }

    pub fn synced(self, param: usize, choices: &'static [&'static str]) -> Self {
        Self {
            sync: Some((param, choices)),
            ..self
        }
    }

    pub fn with_max_inf(self) -> Self {
        Self {
            max_inf: true,
            ..self
        }
    }

    pub fn with_min_inf(self) -> Self {
        Self {
            min_inf: true,
            ..self
        }
    }

    fn choice_count(&self) -> usize {
        self.choices.map_or(1, <[_]>::len)
    }
}

pub fn choice_index(norm: f64, count: usize) -> usize {
    if norm.is_nan() || norm <= 0.0 || count <= 1 {
        return 0;
    }
    (count - 1).min(js_round(norm * (count - 1) as f64) as usize)
}

pub fn clamp01(v: f64) -> f64 {
    if v > 0.0 {
        if v < 1.0 { v } else { 1.0 }
    } else {
        0.0
    }
}

/// Display value (or choice index) of a normalised parameter.
pub fn param_value(spec: &ParamSpec, norm: f64) -> f64 {
    let n = clamp01(norm);
    if spec.curve == Curve::Choice {
        return choice_index(n, spec.choice_count()) as f64;
    }
    if spec.min_inf && n <= 0.0 {
        return f64::NEG_INFINITY;
    }
    if spec.max_inf && n >= 1.0 {
        return f64::INFINITY;
    }
    if spec.curve == Curve::Exp {
        return spec.min * (spec.max / spec.min).powf(n);
    }
    spec.min + (spec.max - spec.min) * n
}

/// Inverse of `param_value`.
pub fn param_norm(spec: &ParamSpec, value: f64) -> f64 {
    if value == f64::NEG_INFINITY {
        return 0.0;
    }
    if value == f64::INFINITY {
        return 1.0;
    }
    match spec.curve {
        Curve::Choice => {
            let n = spec.choice_count();
            if n > 1 {
                clamp01(js_round(value) / (n - 1) as f64)
            } else {
                0.0
            }
        }
        Curve::Exp => clamp01((value / spec.min).ln() / (spec.max / spec.min).ln()),
        Curve::Linear => clamp01((value - spec.min) / (spec.max - spec.min)),
    }
}

fn fixed(v: f64, decimals: usize) -> String {
    format!("{v:.decimals$}")
}

/// Text for a parameter, e.g. "1/8T", "250 ms", "+inf s". `all` is the effect's normalised
/// parameters, for synced ranges.
pub fn format_param(spec: &ParamSpec, norm: f64, all: Option<&[f64]>) -> String {
    if let (Some((param, choices)), Some(all)) = (spec.sync, all)
        && all.get(param).copied().unwrap_or(0.0) >= 0.5
    {
        return choices[choice_index(norm, choices.len())].to_string();
    }
    if let Some(choices) = spec.choices {
        return choices[choice_index(norm, choices.len())].to_string();
    }
    let v = param_value(spec, norm);
    if v == f64::NEG_INFINITY {
        return "-Inf".into();
    }
    if v == f64::INFINITY {
        return if spec.unit.is_empty() {
            "+inf".into()
        } else {
            format!("+inf {}", spec.unit)
        };
    }
    if spec.unit == "ms" && v >= 1000.0 {
        return format!("{} s", fixed(v / 1000.0, 2));
    }
    if spec.unit == "Hz" && v >= 1000.0 {
        return format!("{} kHz", fixed(v / 1000.0, 2));
    }
    let text = fixed(v, spec.decimals);
    if spec.unit.is_empty() {
        text
    } else if spec.unit == "%" || spec.unit.starts_with('/') {
        format!("{text}{}", spec.unit)
    } else {
        format!("{text} {}", spec.unit)
    }
}

/// Normalised defaults of an effect (missing parameters default to 0).
pub fn default_params(spec: &EffectSpec, count: usize) -> Vec<f64> {
    (0..count)
        .map(|i| {
            spec.params
                .get(i)
                .and_then(Option::as_ref)
                .map_or(0.0, |p| p.default)
        })
        .collect()
}

/// Display values of an effect's parameters into `out`; synced choices yield the choice index.
pub fn resolve(spec: &EffectSpec, norm: &[f64], out: &mut [f64]) {
    for (i, p) in spec.params.iter().enumerate() {
        let Some(p) = p else {
            out[i] = 0.0;
            continue;
        };
        let n = norm.get(i).copied().unwrap_or(p.default);
        out[i] = match p.sync {
            Some((param, choices)) if norm.get(param).copied().unwrap_or(0.0) >= 0.5 => {
                choice_index(n, choices.len()) as f64
            }
            _ => param_value(p, n),
        };
    }
}

/// A finite number clamped to 0..1, or None.
pub fn unit01(v: f64) -> Option<f64> {
    v.is_finite().then(|| clamp01(v))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn curves_round_trip() {
        let e = exp("Time", 1.0, 2000.0, "ms", 0, 0.0);
        assert!((param_value(&e, param_norm(&e, 250.0)) - 250.0).abs() < 1e-9);
        let c = choice("Mode", &["a", "b", "c"], 1);
        assert_eq!(c.default, 0.5);
        assert_eq!(param_value(&c, 0.74), 1.0);
        assert_eq!(param_value(&c, 0.75), 2.0);
        let inf = lin("Post", -80.0, 0.0, "dB", 1, 1.0).with_min_inf();
        assert_eq!(param_value(&inf, 0.0), f64::NEG_INFINITY);
        assert_eq!(format_param(&inf, 0.0, None), "-Inf");
        assert_eq!(format_param(&e, 1.0, None), "2.00 s");
        assert_eq!(format_param(&pct("Mix", 0.3), 0.3, None), "30%");
    }
}
