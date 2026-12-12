//! Why a pad that was hit cannot sound: no audio device, an output that stopped pulling
//! audio, an empty or muted pad, or MAIN VOLUME all the way down. Each cause is said once on
//! the status line, not again until a hit sounds or the cause changes.

use super::EngineModel;

/// Seconds without the output pulling audio before it counts as stopped.
pub const STALLED_AFTER: f64 = 1.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Silent {
    NoDevice,
    Stalled,
    Empty,
    Muted,
    MainVolume,
    KitVolume,
}

#[derive(Debug, Default)]
pub struct SilentUi {
    /// The output's frame count when last seen, and when it last moved.
    frames: Option<(u64, f64)>,
    /// The cause said last.
    said: Option<Silent>,
}

/// Once a tick: notes whether the output is still pulling audio.
pub fn watch(m: &mut EngineModel) {
    let Some(frames) = m.controller().map(|c| c.status().frames()) else {
        m.ui.silent.frames = None;
        return;
    };
    match m.ui.silent.frames {
        Some((f, _)) if f == frames => {}
        _ => m.ui.silent.frames = Some((frames, m.now)),
    }
}

fn stalled(m: &EngineModel) -> bool {
    m.ui.silent
        .frames
        .is_some_and(|(_, at)| m.now - at > STALLED_AFTER)
}

/// What keeps a hit of `pad` (whose sound comes from `source`) from being heard.
pub fn cause(m: &EngineModel, source: usize) -> Option<Silent> {
    let p = &m.session.project;
    if m.controller().is_none() {
        Some(Silent::NoDevice)
    } else if stalled(m) {
        Some(Silent::Stalled)
    } else if m.sample_name(source).is_none() {
        Some(Silent::Empty)
    } else if m.pad(source).mute {
        Some(Silent::Muted)
    } else if p.main_volume <= 0.0 {
        Some(Silent::MainVolume)
    } else if !p.kit_volume_db.is_finite() || p.kit_volume_db <= -200.0 {
        Some(Silent::KitVolume)
    } else {
        None
    }
}

fn text(why: Silent, label: &str) -> String {
    match why {
        Silent::NoDevice => "no audio device: pads make no sound".into(),
        Silent::Stalled => {
            "the audio output stopped: pads make no sound until it runs again (restart the app or check the output)"
                .into()
        }
        Silent::Empty => {
            format!("pad {label} is empty: SAMPLE REC or SAMPLE SELECT puts a sound on it")
        }
        Silent::Muted => format!("pad {label} is muted (MUTE, then the pad, unmutes it)"),
        Silent::MainVolume => {
            "MAIN VOLUME is all the way down: turn it up to hear the pads".into()
        }
        Silent::KitVolume => "KIT VOLUME is off: raise it to hear the pads".into(),
    }
}

/// After a hit: says why it is silent, once per cause. True when it said or kept something.
pub fn report(m: &mut EngineModel, source: usize, label: &str) -> bool {
    match cause(m, source) {
        None => {
            m.ui.silent.said = None;
            false
        }
        Some(why) if m.ui.silent.said == Some(why) => true,
        Some(why) => {
            m.ui.silent.said = Some(why);
            let t = text(why, label);
            m.say(t);
            true
        }
    }
}
