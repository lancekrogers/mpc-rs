//! The coach line: the next step in plain words, worked out from the state alone, so it is
//! never stale. A tap on it undoes what it names, when it names something undoable.

use mpc_core::record::{RecState, THRESHOLD_MIN_DB};

use super::EngineModel;
use super::record;
use super::screen::{self, ScreenId};

/// What ERASE does with a pad on this screen now.
pub fn erase_what(m: &EngineModel) -> &'static str {
    let t = m.t();
    match m.screen {
        ScreenId::Chop => "tap a pad to remove its slice",
        ScreenId::StepEdit => "tap a pad to erase its events",
        ScreenId::Seq if !super::seq::pads_play(m) => "tap a pad to erase that sequence",
        _ if t.playing => "hold pads to erase their events as the playhead passes",
        _ if t.armed => "tap a pad to erase its events (asks first)",
        _ => "tap a pad to erase its sample",
    }
}

fn pad(m: &EngineModel, p: usize) -> String {
    m.pad_label(p)
}

/// The line for the current state; None when the coach is off.
pub fn line(m: &EngineModel) -> Option<String> {
    if m.ui.coach_off {
        return None;
    }
    Some(text(m))
}

fn text(m: &EngineModel) -> String {
    let t = m.t();
    let seq = super::seq::current(m) + 1;
    if let Some(p) = m.ui.erased {
        return format!("Pad {} erased - tap here or SHIFT + - to undo", pad(m, p));
    }
    if let Some(p) = m.ui.erase_events {
        return format!(
            "Erase all events for pad {}? B3 Do It, B1 Cancel",
            pad(m, p as usize)
        );
    }
    if m.ui.erase_auto.is_some() {
        return "Erase this automation? B3 Do It, B1 Cancel".into();
    }
    if m.copy.is_some() {
        return format!(
            "COPY {}: tap the pads to copy it to, then let go of SHIFT and ERASE",
            pad(m, m.sel)
        );
    }
    if m.holds.is_down("erase") {
        return if m.shift() {
            "SHIFT + ERASE is COPY: keep holding and tap the destination pads".into()
        } else {
            format!("ERASE: {}", erase_what(m))
        };
    }
    match record::state(m) {
        RecState::Recording => {
            let s = record::take_seconds(m);
            let to = m.ui.record.target.map_or(String::new(), |p| pad(m, p));
            return format!(
                "Recording take {}:{:02} to pad {to} - tap the pad, STOP or SAMPLE RECORD to finish",
                s / 60,
                s % 60
            );
        }
        RecState::Armed => {
            return format!(
                "Sample Record: waiting for sound above the threshold ({:.0} dB) - STOP cancels",
                m.ui.record.threshold_db
            );
        }
        _ => {}
    }
    if t.count_in {
        let (beat, of) = m.count_in_beat();
        return format!("Count-in {beat}/{of}... recording starts at bar 1");
    }
    if t.recording {
        return format!(
            "Recording SEQ {seq} - tap pads; SEQ RECORD stops recording, STOP stops everything"
        );
    }
    if t.armed {
        let count = if m.session.project.count_in {
            " (one bar of count-in first)"
        } else {
            ""
        };
        return format!("SEQ REC armed - press PLAY to start recording{count}");
    }
    if m.holds.shift_latch {
        return "SHIFT latched - the next pad or button does its red name; tap SHIFT to release"
            .into();
    }
    if m.shift() {
        return "SHIFT held - tap a pad to open the page named under it, or a button for its red name".into();
    }
    screen_text(m, seq)
}

fn screen_text(m: &EngineModel, seq: usize) -> String {
    let t = m.t();
    match m.screen {
        ScreenId::Sample if t.playing => {
            format!("Playing SEQ {seq} - tap pads to play along; SEQ RECORD records; STOP stops")
        }
        ScreenId::Sample => format!(
            "Tap pads to play. PLAY plays SEQ {seq}; SAMPLE SELECT changes pad {}'s sample; MENU lists every page",
            pad(m, m.sel)
        ),
        ScreenId::Seq => {
            let next = t.queued.filter(|&q| q != t.sequence);
            match next {
                Some(q) if t.playing => format!(
                    "SEQ {} queued - it starts when SEQ {} ends",
                    q + 1,
                    t.sequence + 1
                ),
                _ if t.playing => {
                    "Tap a pad to queue the next sequence; SEQ RECORD records; STOP stops".into()
                }
                _ => format!(
                    "SEQ {seq}: PLAY plays it; tap a pad to pick another (dim = empty); SEQ RECORD then PLAY records"
                ),
            }
        }
        ScreenId::Record => {
            let done = m.ui.record.target.filter(|&p| m.kit.pads[p].sample.is_some());
            match done {
                Some(p) => format!(
                    "Take is on pad {} - press SAMPLE and tap it to hear it, or tap a pad to record again",
                    pad(m, p)
                ),
                None if m.ui.record.threshold_db > THRESHOLD_MIN_DB => {
                    "Sample Record: tap a pad to arm it; recording starts when sound passes the threshold".into()
                }
                None => "Sample Record: tap the pad to record onto; K1 picks the source".into(),
            }
        }
        ScreenId::Browser => format!(
            "Sample Select: turn the encoder or tap a row; tap it again (or push) to load onto pad {}; B1 goes back",
            pad(m, m.sel)
        ),
        ScreenId::Resample => format!("Resample: tap the pad to put SEQ {seq} on; B1 cancels"),
        ScreenId::Menu => {
            "Menu: tap a row twice (or turn and push) to go there; the buttons beside it do the same on the device".into()
        }
        ScreenId::ResamplePads => super::resample_pads::coach(m).into(),
        ScreenId::Name => {
            "Name: turn the encoder for a letter, push for the next; B3 Do It, B1 Cancel".into()
        }
        s => {
            let back = if s.is_menu() {
                "ESC or BACK closes it"
            } else {
                "SAMPLE or ESC goes back to Sample Mode"
            };
            format!("{}: {back}; MENU lists every page", screen::get(s).title(m))
        }
    }
}

/// The coach line tapped: undoes the erase it names; otherwise just repeats it.
pub fn tap(m: &mut EngineModel) {
    if m.ui.erased.is_some() {
        m.transport(crate::transport::Control::Undo);
        m.say("erase undone");
    }
}
