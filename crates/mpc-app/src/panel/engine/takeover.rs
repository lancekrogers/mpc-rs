//! K1-K3 and the fader as absolute controls: a drawn knob dragged to a position, or a MIDI
//! CC knob, meets its parameter by the project's takeover modes. Turning by steps (keys,
//! wheel, encoder-style MIDI) moves the parameter directly.

use mpc_core::control::{Arrow, Control, TakeoverModes, Takeovers, fader_led};

use super::EngineModel;
use super::params::P;
use super::screen;

#[derive(Debug)]
pub struct TakeoverUi {
    pub panel: Takeovers,
    pub midi: Takeovers,
    knobs: Option<String>,
    fader: Option<(usize, usize)>,
}

impl Default for TakeoverUi {
    fn default() -> Self {
        Self::new(TakeoverModes::default())
    }
}

impl TakeoverUi {
    pub fn new(modes: TakeoverModes) -> Self {
        Self {
            panel: Takeovers::drawn(modes),
            midi: Takeovers::hardware(modes),
            knobs: None,
            fader: None,
        }
    }
}

const KNOBS: [Control; 3] = [Control::K1, Control::K2, Control::K3];

/// Where the panel or a MIDI controller's moves come from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum From {
    Panel,
    Midi,
}

fn takeovers(m: &mut EngineModel, from: From) -> &mut Takeovers {
    match from {
        From::Panel => &mut m.ui.takeover.panel,
        From::Midi => &mut m.ui.takeover.midi,
    }
}

/// What K1-K3 edit now, for noticing that their parameters changed.
fn knob_targets(m: &EngineModel) -> String {
    let shift = m.shift();
    let mut s = format!("{:?}|{}|{}|", m.screen, m.sel, super::fx::knob_fx_on(m));
    for k in 0..3 {
        if let Some(knob) = screen::knob_for(m, k, shift) {
            s.push_str(&knob.label);
        }
        s.push('|');
    }
    s
}

/// After every action and tick: a new page, mode, pad or Knob FX state retargets the knobs,
/// a new fader target or pad retargets the fader.
pub fn follow(m: &mut EngineModel) {
    let knobs = knob_targets(m);
    if m.ui.takeover.knobs.as_ref() != Some(&knobs) {
        if m.ui.takeover.knobs.is_some() {
            m.ui.takeover.panel.retarget_knobs();
            m.ui.takeover.midi.retarget_knobs();
        }
        m.ui.takeover.knobs = Some(knobs);
    }
    let fader = (m.ui.menus.fader_target, m.sel);
    if m.ui.takeover.fader != Some(fader) {
        if m.ui.takeover.fader.is_some() {
            m.ui.takeover.panel.retarget(Control::Fader);
            m.ui.takeover.midi.retarget(Control::Fader);
        }
        m.ui.takeover.fader = Some(fader);
    }
}

/// The project's takeover modes changed or a project was opened.
pub fn reset(m: &mut EngineModel) {
    let modes = TakeoverModes::from_project(&m.session.project);
    m.ui.takeover = TakeoverUi::new(modes);
    follow(m);
}

pub fn set_modes(m: &mut EngineModel, modes: TakeoverModes) {
    modes.store(&mut m.session.project);
    m.session.dirty = true;
    m.ui.takeover.panel.modes = modes;
    m.ui.takeover.midi.modes = modes;
}

fn knob_value(m: &EngineModel, k: usize, shift: bool) -> Option<f64> {
    screen::knob_for(m, k, shift).map(|knob| knob.meter as f64)
}

/// Puts K`k` at `v`: directly where the parameter is continuous, by its steps where not.
fn put_knob(m: &mut EngineModel, k: usize, v: f64, shift: bool) -> f64 {
    let done = if super::fx::knob_fx_on(m) {
        super::fx::knob_fx_set(m, k, v, shift)
    } else {
        screen::get(m.screen).set_knob(m, k, v, shift)
    };
    if !done {
        for _ in 0..256 {
            let Some(now) = knob_value(m, k, shift) else {
                break;
            };
            let gap = v - now;
            if gap.abs() < 1e-6 {
                break;
            }
            let dir = if gap > 0.0 { 1 } else { -1 };
            screen::turn_knob(m, k, dir, shift);
            let after = knob_value(m, k, shift).unwrap_or(now);
            if (after - now).abs() < 1e-9 {
                break;
            }
            if (v - after).abs() >= gap.abs() || (v - after).signum() != gap.signum() {
                if (v - after).abs() > gap.abs() {
                    screen::turn_knob(m, k, -dir, shift);
                }
                break;
            }
        }
    }
    knob_value(m, k, shift).unwrap_or(v)
}

/// K`k` moved to position `to` (0..1). False when the knob edits nothing here.
pub fn move_knob(m: &mut EngineModel, from: From, k: usize, to: f64) -> bool {
    let shift = m.shift();
    let Some(param) = knob_value(m, k, shift) else {
        return false;
    };
    let fx = super::fx::knob_fx_on(m);
    let mut t = takeovers(m, from).clone();
    let applied = t.move_to(KNOBS[k], to, param, fx, |v| put_knob(m, k, v, shift));
    *takeovers(m, from) = t;
    if !applied && let Some(arrow) = takeovers(m, from).arrow(KNOBS[k], param, fx) {
        m.say(format!(
            "K{}: turn {} to reach the value",
            k + 1,
            if arrow == Arrow::Up { "up" } else { "down" }
        ));
    }
    true
}

pub(super) fn fader_target(m: &EngineModel) -> P {
    super::menus::FADER_TARGETS[m
        .ui
        .menus
        .fader_target
        .min(super::menus::FADER_TARGETS.len() - 1)]
}

fn fader_value(m: &EngineModel) -> f64 {
    fader_target(m).knob(m).meter as f64
}

/// The fader moved to `to` (0..1).
pub fn move_fader(m: &mut EngineModel, from: From, to: f64) {
    if !m.ui.menus.fader_on {
        super::menus::fader_set(m, to);
        return;
    }
    let param = fader_value(m);
    let mut t = takeovers(m, from).clone();
    t.move_to(Control::Fader, to, param, false, |v| {
        super::menus::fader_set(m, v);
        fader_value(m)
    });
    *takeovers(m, from) = t;
}

/// The arrow drawn by K`k`'s name while the panel knob has not met its parameter.
pub fn arrow(m: &EngineModel, k: usize, param: f64) -> Option<Arrow> {
    m.ui.takeover
        .panel
        .arrow(KNOBS[k], param, super::fx::knob_fx_on(m))
}

/// Where the drawn knob `k` points: its own position once it has lost its parameter.
pub fn knob_position(m: &EngineModel, k: usize, param: f32) -> f32 {
    let t = m.ui.takeover.panel.get(KNOBS[k]);
    match t.position() {
        Some(p) if t.lost(param as f64) => p as f32,
        _ => param,
    }
}

pub fn fader_position(m: &EngineModel, param: f32) -> f32 {
    let t = m.ui.takeover.panel.get(Control::Fader);
    match t.position() {
        Some(p) if t.lost(param as f64) => p as f32,
        _ => param,
    }
}

/// The fader LED: from the parameter, brightest at the centre for Pan and Tune.
pub fn fader_light(m: &EngineModel) -> f32 {
    let centred = matches!(fader_target(m), P::Pan | P::Semi);
    fader_led(fader_value(m), centred) as f32
}
