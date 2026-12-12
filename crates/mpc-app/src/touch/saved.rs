//! Calibrations kept in the app settings, one per touchscreen and window geometry, so a
//! relaunch in the same geometry starts calibrated. Only the device's kernel name is kept.

use serde_json::{Map, Value, json};

use super::fit::Affine;

pub const KEY: &str = "touch";
const LIST: &str = "calibrations";
/// Geometries remembered; the oldest is forgotten first.
const KEEP: usize = 8;

/// What a calibration is only good for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Geometry {
    pub device: String,
    /// Window size in points, rounded.
    pub size: [u32; 2],
    /// Pixels per point, in hundredths.
    pub ppp: u32,
    pub fullscreen: bool,
    /// Window position on screen in points, where the platform reports it.
    pub origin: Option<[i32; 2]>,
}

impl Geometry {
    pub fn new(device: &str, size: egui::Vec2, ppp: f32, fullscreen: bool) -> Geometry {
        Geometry {
            device: device.to_string(),
            size: [
                size.x.round().max(0.0) as u32,
                size.y.round().max(0.0) as u32,
            ],
            ppp: (ppp * 100.0).round().max(0.0) as u32,
            fullscreen,
            origin: None,
        }
    }

    pub fn at(mut self, origin: Option<egui::Pos2>) -> Geometry {
        self.origin = origin.map(|p| [p.x.round() as i32, p.y.round() as i32]);
        self
    }

    /// A fit kept with a window position is only for that position; one kept without (the
    /// platform did not say) is for any.
    fn same_place(&self, v: &Value) -> bool {
        let kept = v["x"].as_i64().zip(v["y"].as_i64());
        match (self.origin, kept) {
            (Some([x, y]), Some((kx, ky))) => i64::from(x) == kx && i64::from(y) == ky,
            _ => true,
        }
    }

    fn matches(&self, v: &Value) -> bool {
        v["device"].as_str() == Some(self.device.as_str())
            && v["width"].as_u64() == Some(u64::from(self.size[0]))
            && v["height"].as_u64() == Some(u64::from(self.size[1]))
            && v["ppp"]
                .as_f64()
                .is_some_and(|p| (p * 100.0).round() as u32 == self.ppp)
            && v["fullscreen"].as_bool() == Some(self.fullscreen)
            && self.same_place(v)
    }
}

fn list(setting: Option<&Value>) -> Vec<Value> {
    setting
        .and_then(|t| t[LIST].as_array())
        .cloned()
        .unwrap_or_default()
}

fn with_list(setting: Option<Value>, items: Vec<Value>) -> Value {
    let mut obj = match setting {
        Some(Value::Object(o)) => o,
        _ => Map::new(),
    };
    obj.insert(LIST.into(), Value::Array(items));
    Value::Object(obj)
}

/// The fit kept for `g` in the `touch` setting, and its error in points.
pub fn find(setting: Option<&Value>, g: &Geometry) -> Option<(Affine, f64)> {
    let entry = list(setting).into_iter().find(|v| g.matches(v))?;
    let m: Vec<f64> = entry["map"]
        .as_array()?
        .iter()
        .filter_map(Value::as_f64)
        .collect();
    if m.len() != 6 || m.iter().any(|x| !x.is_finite()) {
        return None;
    }
    let map = Affine {
        row_x: [m[0], m[1], m[2]],
        row_y: [m[3], m[4], m[5]],
    };
    Some((map, entry["rms"].as_f64().unwrap_or(0.0)))
}

/// The `touch` setting with `g`'s fit replaced by this one.
pub fn put(setting: Option<Value>, g: &Geometry, map: &Affine, rms: f64) -> Value {
    let mut items: Vec<Value> = list(setting.as_ref())
        .into_iter()
        .filter(|v| !g.matches(v))
        .collect();
    let [a, b, c] = map.row_x;
    let [d, e, f] = map.row_y;
    let mut entry = json!({
        "device": g.device,
        "width": g.size[0],
        "height": g.size[1],
        "ppp": f64::from(g.ppp) / 100.0,
        "fullscreen": g.fullscreen,
        "map": [a, b, c, d, e, f],
        "rms": (rms * 1000.0).round() / 1000.0,
    });
    if let Some([x, y]) = g.origin {
        entry["x"] = x.into();
        entry["y"] = y.into();
    }
    items.push(entry);
    let drop = items.len().saturating_sub(KEEP);
    items.drain(..drop);
    with_list(setting, items)
}

/// The `touch` setting without `g`'s fit; None when nothing was kept for it.
pub fn forget(setting: Option<Value>, g: &Geometry) -> Option<Value> {
    let items = list(setting.as_ref());
    let kept: Vec<Value> = items.iter().filter(|v| !g.matches(v)).cloned().collect();
    (kept.len() != items.len()).then(|| with_list(setting, kept))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn g(w: f32) -> Geometry {
        Geometry::new("ELAN touch", egui::vec2(w, 800.0), 1.5, true)
    }

    fn map(k: f64) -> Affine {
        Affine {
            row_x: [0.0, 1280.0, k],
            row_y: [-800.0, 0.0, 790.0],
        }
    }

    #[test]
    fn kept_per_geometry_replaced_in_place_and_forgotten() {
        let s = put(None, &g(1280.0), &map(-20.0), 0.4);
        let s = put(Some(s), &g(1000.0), &map(5.0), 0.2);
        let s = put(Some(s), &g(1280.0), &map(-21.0), 0.3);
        assert_eq!(s[LIST].as_array().unwrap().len(), 2);
        assert_eq!(find(Some(&s), &g(1280.0)).unwrap().0, map(-21.0));
        assert_eq!(find(Some(&s), &g(1000.0)).unwrap().0, map(5.0));
        assert!(find(Some(&s), &g(1100.0)).is_none());
        let other = Geometry::new("ELAN touch", egui::vec2(1280.0, 800.0), 1.5, false);
        assert!(
            find(Some(&s), &other).is_none(),
            "fullscreen is part of the key"
        );
        let s = forget(Some(s), &g(1280.0)).unwrap();
        assert!(find(Some(&s), &g(1280.0)).is_none());
        assert!(forget(Some(s), &g(1280.0)).is_none());
    }

    #[test]
    fn only_the_newest_few_are_kept_and_other_keys_survive() {
        let mut s = json!({"later": 1});
        for i in 0..12 {
            s = put(Some(s), &g(900.0 + i as f32), &map(0.0), 0.0);
        }
        assert_eq!(s[LIST].as_array().unwrap().len(), KEEP);
        assert!(find(Some(&s), &g(900.0)).is_none());
        assert!(find(Some(&s), &g(911.0)).is_some());
        assert_eq!(s["later"], 1);
        let text = s.to_string();
        assert!(!text.contains("/dev/"), "{text}");
    }

    #[test]
    fn a_fit_kept_at_one_window_position_is_not_used_at_another() {
        let here = g(1280.0).at(Some(egui::pos2(10.0, 20.0)));
        let s = put(None, &here, &map(-20.0), 0.4);
        assert!(find(Some(&s), &here).is_some());
        let moved = g(1280.0).at(Some(egui::pos2(300.0, 20.0)));
        assert!(find(Some(&s), &moved).is_none(), "same size, moved");
        assert!(
            find(Some(&s), &g(1280.0)).is_some(),
            "a platform that cannot say where the window is"
        );
        let s = put(Some(s), &moved, &map(5.0), 0.2);
        assert_eq!(find(Some(&s), &moved).unwrap().0, map(5.0));
        assert_eq!(find(Some(&s), &here).unwrap().0, map(-20.0));
    }

    #[test]
    fn a_broken_entry_is_not_used() {
        let s = json!({LIST: [{"device": "ELAN touch", "width": 1280, "height": 800,
            "ppp": 1.5, "fullscreen": true, "map": [1, 2, 3]}]});
        assert!(find(Some(&s), &g(1280.0)).is_none());
    }
}
