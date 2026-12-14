//! The model and this computer's settings file: what comes back at launch and what is kept.

use serde_json::Value;

use super::EngineModel;
use super::record::Monitor;
use crate::machine::{BIG_LISTS, COACH, LAST_PROJECT, MONITOR, PREVIEW, THRESHOLD, TOUCH_VELOCITY};

/// Seconds between looks for changed settings.
pub const EVERY: f64 = 0.5;

fn monitor_key(m: Monitor) -> &'static str {
    match m {
        Monitor::Off => "off",
        Monitor::Auto => "auto",
        Monitor::On => "on",
    }
}

/// The settings kept outside the project come back: monitor, threshold, the coach line, big
/// lists, sample preview and touch velocity.
pub fn restore(m: &mut EngineModel) {
    let mon = match m.machine.str(MONITOR) {
        Some("auto") => Some(Monitor::Auto),
        Some("on") => Some(Monitor::On),
        Some("off") => Some(Monitor::Off),
        _ => None,
    };
    if let Some(mon) = mon {
        m.ui.record.monitor = mon;
    }
    if let Some(db) = m.machine.get(THRESHOLD).and_then(Value::as_f64) {
        m.ui.record.threshold_db = db.clamp(mpc_core::record::THRESHOLD_MIN_DB, 0.0);
    }
    if let Some(on) = m.machine.get(COACH).and_then(Value::as_bool) {
        m.ui.coach_off = !on;
    }
    m.ui.big.setting = m.machine.get(BIG_LISTS).and_then(Value::as_bool);
    m.ui.preview.setting = m.machine.get(PREVIEW).and_then(Value::as_bool);
    if let Some(t) = m
        .machine
        .str(TOUCH_VELOCITY)
        .and_then(mpc_core::expression::TouchVelocity::parse)
    {
        m.ui.touch_velocity = t;
    }
}

/// Takes the settings as they are now and writes the file when one changed.
pub fn sync(m: &mut EngineModel) {
    if !m.machine.writes() {
        return;
    }
    super::learn::keep(m);
    if super::learn::active(m) {
        if let Err(e) = m.machine.sync() {
            m.say(format!("settings not saved: {e}"));
        }
        return;
    }
    m.machine.adopt(&m.session.project);
    m.machine
        .set(MONITOR, Some(monitor_key(m.ui.record.monitor).into()));
    m.machine
        .set(THRESHOLD, Some(m.ui.record.threshold_db.into()));
    m.machine.set(COACH, Some((!m.ui.coach_off).into()));
    m.machine.set(BIG_LISTS, m.ui.big.setting.map(Value::from));
    m.machine
        .set(PREVIEW, m.ui.preview.setting.map(Value::from));
    m.machine
        .set(TOUCH_VELOCITY, Some(m.ui.touch_velocity.key().into()));
    if m.machine.tracks_project
        && let Some(dir) = &m.session.dir
    {
        let dir = dir.to_string_lossy().into_owned();
        m.machine.set(LAST_PROJECT, Some(dir.into()));
    }
    if let Err(e) = m.machine.sync() {
        m.say(format!("settings not saved: {e}"));
    }
}
