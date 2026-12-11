//! 16 Levels and Full Level, as term-mpc stores them in the project (`sixteenLevels`,
//! `fullLevel`).

use serde_json::Value;

use crate::kit::PAD_COUNT;
use crate::project::Project;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SixteenType {
    #[default]
    Velocity,
    Filter,
    Tune,
}

impl SixteenType {
    pub const ALL: [SixteenType; 3] = [
        SixteenType::Velocity,
        SixteenType::Filter,
        SixteenType::Tune,
    ];

    pub fn name(self) -> &'static str {
        match self {
            SixteenType::Velocity => "velocity",
            SixteenType::Filter => "filter",
            SixteenType::Tune => "tune",
        }
    }

    pub fn from_name(s: &str) -> Option<SixteenType> {
        SixteenType::ALL.into_iter().find(|t| t.name() == s)
    }

    /// SHIFT+16 LEVELS: the next type (`dir` -1 for the previous one).
    pub fn cycle(self, dir: i32) -> SixteenType {
        let at = SixteenType::ALL
            .iter()
            .position(|t| *t == self)
            .unwrap_or(0) as i32;
        SixteenType::ALL[(at + dir).rem_euclid(3) as usize]
    }
}

/// 16 Levels: every pad of a bank plays `pad`'s sound with a ramp of `kind` across the pads.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SixteenLevels {
    pub on: bool,
    pub kind: SixteenType,
    /// The source pad, 0..128.
    pub pad: usize,
}

impl SixteenLevels {
    /// Reads `sixteenLevels` as term-mpc validates it: wrong or missing fields take the defaults.
    pub fn from_json(v: &Value) -> SixteenLevels {
        let d = SixteenLevels::default();
        let Some(o) = v.as_object() else {
            return d;
        };
        let pad = o
            .get("pad")
            .and_then(Value::as_f64)
            .filter(|p| p.is_finite())
            .map_or(d.pad, |p| {
                crate::params::js_round(p.clamp(0.0, (PAD_COUNT - 1) as f64)) as usize
            });
        SixteenLevels {
            on: o.get("on").and_then(Value::as_bool).unwrap_or(d.on),
            kind: o
                .get("type")
                .and_then(Value::as_str)
                .and_then(SixteenType::from_name)
                .unwrap_or(d.kind),
            pad,
        }
    }
}

/// Full Level and 16 Levels from a project, where the project model keeps them as read.
pub fn from_project(p: &Project) -> (bool, SixteenLevels) {
    let full = p
        .rest
        .get("fullLevel")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let six = p
        .rest
        .get("sixteenLevels")
        .map_or_else(SixteenLevels::default, SixteenLevels::from_json);
    (full, six)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn reads_like_term_mpc() {
        let s = SixteenLevels::from_json(&json!({"on": true, "type": "tune", "pad": 200.4}));
        assert_eq!((s.on, s.kind, s.pad), (true, SixteenType::Tune, 127));
        let s = SixteenLevels::from_json(&json!({"on": 1, "type": "x", "pad": 3.5}));
        assert_eq!((s.on, s.kind, s.pad), (false, SixteenType::Velocity, 4));
        assert_eq!(
            SixteenLevels::from_json(&json!(null)),
            SixteenLevels::default()
        );
        assert_eq!(SixteenType::Velocity.cycle(-1), SixteenType::Tune);
    }

    #[test]
    fn a_project_file_carries_both() {
        let p = Project::from_json(
            r#"{"version": 3, "fullLevel": true, "sixteenLevels": {"on": true, "type": "tune", "pad": 17}}"#,
        )
        .unwrap();
        let (full, six) = from_project(&p);
        assert!(full);
        assert_eq!((six.on, six.kind, six.pad), (true, SixteenType::Tune, 17));
        let (full, six) = from_project(&Project::from_json(r#"{"version": 3}"#).unwrap());
        assert!(!full);
        assert_eq!(six, SixteenLevels::default());
    }

    #[test]
    fn a_project_carries_both() {
        let mut p = Project::new("t");
        p.rest.insert("fullLevel".into(), json!(true));
        p.rest.insert(
            "sixteenLevels".into(),
            json!({"on": true, "type": "filter", "pad": 5}),
        );
        let (full, six) = from_project(&p);
        assert!(full);
        assert_eq!((six.kind, six.pad), (SixteenType::Filter, 5));
    }
}
