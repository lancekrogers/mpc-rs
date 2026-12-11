//! Absolute controls meeting a parameter they do not point at: K1-K3, the fader, and MIDI CC
//! knobs standing in for them. Positions and values are 0..1.

use serde_json::Value;

use crate::project::{Map, Project};

/// How close a control and its parameter must be to count as together.
pub const NEAR: f64 = 0.02;
const SAME: f64 = 1e-9;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TakeoverMode {
    /// The parameter waits until the control reaches it.
    Pickup,
    /// The parameter moves the way the control moves, at a rate that makes them meet.
    Scaled,
    /// The parameter jumps to the control.
    Instant,
}

impl TakeoverMode {
    pub const ALL: [TakeoverMode; 3] = [
        TakeoverMode::Pickup,
        TakeoverMode::Scaled,
        TakeoverMode::Instant,
    ];

    /// The project file's spelling.
    pub fn name(self) -> &'static str {
        match self {
            TakeoverMode::Pickup => "pickup",
            TakeoverMode::Scaled => "scaled",
            TakeoverMode::Instant => "instant",
        }
    }

    pub fn from_name(s: &str) -> Option<TakeoverMode> {
        TakeoverMode::ALL.into_iter().find(|m| m.name() == s)
    }

    pub fn label(self) -> &'static str {
        match self {
            TakeoverMode::Pickup => "Pickup",
            TakeoverMode::Scaled => "Scaled",
            TakeoverMode::Instant => "Instant",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Control {
    K1,
    K2,
    K3,
    Fader,
}

impl Control {
    pub const ALL: [Control; 4] = [Control::K1, Control::K2, Control::K3, Control::Fader];

    /// The panel's control id.
    pub fn id(self) -> &'static str {
        match self {
            Control::K1 => "k1",
            Control::K2 => "k2",
            Control::K3 => "k3",
            Control::Fader => "fader",
        }
    }

    pub fn from_id(id: &str) -> Option<Control> {
        Control::ALL.into_iter().find(|c| c.id() == id)
    }

    fn index(self) -> usize {
        self as usize
    }
}

/// The three takeover settings of MIDI Configuration, stored under the project's `takeover`
/// key as `{ fader, params, knobFx }`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TakeoverModes {
    /// Parameter Takeover: K1-K3 on every page but Knob FX.
    pub params: TakeoverMode,
    /// Knob FX Takeover: K1-K3 while Knob FX is engaged.
    pub knob_fx: TakeoverMode,
    /// Fader Takeover.
    pub fader: TakeoverMode,
}

impl Default for TakeoverModes {
    fn default() -> Self {
        TakeoverModes {
            params: TakeoverMode::Scaled,
            knob_fx: TakeoverMode::Scaled,
            fader: TakeoverMode::Pickup,
        }
    }
}

impl TakeoverModes {
    pub fn for_control(&self, c: Control, knob_fx_on: bool) -> TakeoverMode {
        match c {
            Control::Fader => self.fader,
            _ if knob_fx_on => self.knob_fx,
            _ => self.params,
        }
    }

    /// As term-mpc reads them: a missing or unknown value falls back to its default.
    pub fn from_project(p: &Project) -> TakeoverModes {
        let d = TakeoverModes::default();
        let obj = p.rest.get("takeover").and_then(Value::as_object);
        let pick = |key: &str, fallback: TakeoverMode| {
            obj.and_then(|o| o.get(key))
                .and_then(Value::as_str)
                .and_then(TakeoverMode::from_name)
                .unwrap_or(fallback)
        };
        TakeoverModes {
            params: pick("params", d.params),
            knob_fx: pick("knobFx", d.knob_fx),
            fader: pick("fader", d.fader),
        }
    }

    pub fn store(&self, p: &mut Project) {
        let mut m = Map::new();
        m.insert("fader".into(), self.fader.name().into());
        m.insert("params".into(), self.params.name().into());
        m.insert("knobFx".into(), self.knob_fx.name().into());
        p.rest.insert("takeover".into(), Value::Object(m));
    }
}

/// Which way to move a control to reach its parameter: up is clockwise for a knob.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Arrow {
    Up,
    Down,
}

/// One physical control's takeover state.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Takeover {
    /// Where the control was last seen; None until it first moves when it starts unknown.
    pos: Option<f64>,
    /// The value last stored through this control and the unsnapped value behind it.
    last: Option<(f64, f64)>,
    /// The control and the parameter moved together on the last move.
    synced: bool,
    /// Never moved, and treated as already holding the parameter.
    fresh: bool,
}

impl Takeover {
    /// A drawn control: until it first moves it holds whatever value the parameter has.
    pub fn holding() -> Takeover {
        Takeover {
            pos: None,
            last: None,
            synced: false,
            fresh: true,
        }
    }

    /// A hardware control whose position is not known until its first message (MIDI CC).
    pub fn unknown() -> Takeover {
        Takeover {
            fresh: false,
            ..Takeover::holding()
        }
    }

    pub fn position(&self) -> Option<f64> {
        self.pos
    }

    /// The parameter under the control changed (page, mode, pad or Knob FX switch): the
    /// control keeps its position and has to meet the new value.
    pub fn retarget(&mut self) {
        self.last = None;
        self.synced = false;
    }

    /// Whether the control has lost the parameter at `param`.
    pub fn lost(&self, param: f64) -> bool {
        if self.fresh {
            return false;
        }
        if self.synced
            && let Some((stored, _)) = self.last
            && (param - stored).abs() < SAME
        {
            return false;
        }
        match self.pos {
            Some(pos) => (param - pos).abs() > NEAR,
            None => true,
        }
    }

    /// The control moved to `to` while its parameter is at `param`. Calls `apply` with the
    /// new value, which returns the value as stored (a stepped parameter snaps), or does not
    /// call it while the control has not taken the parameter over. True when it applied.
    pub fn move_to(
        &mut self,
        mode: TakeoverMode,
        to: f64,
        param: f64,
        apply: impl FnOnce(f64) -> f64,
    ) -> bool {
        let to = to.clamp(0.0, 1.0);
        let prev = self.pos;
        let v = if mode == TakeoverMode::Instant || !self.lost(param) {
            Some(to)
        } else {
            match (mode, prev) {
                (_, None) => ((to - param).abs() <= NEAR).then_some(to),
                (TakeoverMode::Pickup, Some(p)) => {
                    let lo = p.min(to) - NEAR;
                    let hi = p.max(to) + NEAR;
                    (param >= lo && param <= hi).then_some(to)
                }
                (_, Some(p)) => Some(self.scaled(p, to, param)),
            }
        };
        self.pos = Some(to);
        self.fresh = false;
        let Some(v) = v else {
            return false;
        };
        let v = v.clamp(0.0, 1.0);
        let stored = apply(v);
        self.last = Some((stored, v));
        self.synced = (v - to).abs() <= NEAR;
        true
    }

    /// Maps the control's travel left in the direction it moved onto the parameter's.
    fn scaled(&self, from: f64, to: f64, param: f64) -> f64 {
        let base = match self.last {
            Some((stored, virt)) if (param - stored).abs() < SAME => virt,
            _ => param,
        };
        if to > from {
            base + (to - from) * (1.0 - base) / (1.0 - from).max(SAME)
        } else if to < from {
            base - (from - to) * base / from.max(SAME)
        } else {
            base
        }
    }

    /// The knob arrow: which way to turn to reach the parameter, while it has not been
    /// taken over. Never in Instant, and never before the control's position is known.
    pub fn arrow(&self, mode: TakeoverMode, param: f64) -> Option<Arrow> {
        if mode == TakeoverMode::Instant || !self.lost(param) {
            return None;
        }
        let pos = self.pos?;
        Some(if param > pos { Arrow::Up } else { Arrow::Down })
    }
}

/// The fader LED: brightness 0..1 from the parameter's value. Brighter is higher; for a
/// centred parameter (Pad Pan, Pad Tune) brightest at the centre and dim at both ends.
pub fn fader_led(param: f64, centred: bool) -> f64 {
    let v = param.clamp(0.0, 1.0);
    if centred {
        1.0 - (2.0 * v - 1.0).abs()
    } else {
        v
    }
}

/// K1-K3 and the fader for one source of moves (the panel, or a MIDI controller).
#[derive(Debug, Clone, PartialEq)]
pub struct Takeovers {
    pub modes: TakeoverModes,
    controls: [Takeover; 4],
}

impl Takeovers {
    /// Controls drawn on screen, holding their parameters until first moved.
    pub fn drawn(modes: TakeoverModes) -> Takeovers {
        Takeovers {
            modes,
            controls: [Takeover::holding(); 4],
        }
    }

    /// Hardware controls whose positions are unknown until they first send.
    pub fn hardware(modes: TakeoverModes) -> Takeovers {
        Takeovers {
            modes,
            controls: [Takeover::unknown(); 4],
        }
    }

    pub fn get(&self, c: Control) -> &Takeover {
        &self.controls[c.index()]
    }

    pub fn move_to(
        &mut self,
        c: Control,
        to: f64,
        param: f64,
        knob_fx_on: bool,
        apply: impl FnOnce(f64) -> f64,
    ) -> bool {
        let mode = self.modes.for_control(c, knob_fx_on);
        self.controls[c.index()].move_to(mode, to, param, apply)
    }

    pub fn retarget(&mut self, c: Control) {
        self.controls[c.index()].retarget();
    }

    /// The page, mode, selected pad or Knob FX changed: every knob has a new parameter.
    pub fn retarget_knobs(&mut self) {
        for c in [Control::K1, Control::K2, Control::K3] {
            self.retarget(c);
        }
    }

    pub fn arrow(&self, c: Control, param: f64, knob_fx_on: bool) -> Option<Arrow> {
        if c == Control::Fader {
            return None;
        }
        let mode = self.modes.for_control(c, knob_fx_on);
        self.controls[c.index()].arrow(mode, param)
    }
}

#[cfg(test)]
#[path = "takeover_tests.rs"]
mod tests;
