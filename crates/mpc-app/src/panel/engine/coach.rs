//! The coach line: the next step in plain words, worked out from the state alone, so it is
//! never stale. Short enough for a portrait window. A tap on it undoes the erase it names.

use mpc_core::record::{RecState, THRESHOLD_MIN_DB};

use super::EngineModel;
use super::record;
use super::screen::ScreenId;

/// What ERASE removes with a pad on this screen now: the pop-up's word.
pub fn erase_target(m: &EngineModel) -> &'static str {
    let t = m.t();
    match m.screen {
        ScreenId::Chop => "Slice",
        ScreenId::StepEdit => "Events",
        ScreenId::Seq if !super::seq::pads_play(m) => "Sequence",
        _ if t.playing || t.armed => "Events",
        _ => "Sample",
    }
}

pub fn erase_what(m: &EngineModel) -> &'static str {
    match (erase_target(m), m.t().playing) {
        ("Slice", _) => "tap a pad to remove its slice",
        ("Sequence", _) => "tap a pad to erase that sequence (for one pad's notes, SEQ REC first)",
        ("Events", true) if m.screen != ScreenId::StepEdit => {
            "hold pads to erase notes as the playhead passes"
        }
        ("Events", _) if m.screen != ScreenId::StepEdit => "tap a pad to erase its events (asks)",
        ("Events", _) => "tap a pad to erase its events",
        _ => "tap a pad to erase its sample",
    }
}

/// A page's short name for the coach line.
fn name(s: ScreenId) -> &'static str {
    match s {
        ScreenId::Sample => "Sample",
        ScreenId::Chop => "Chop",
        ScreenId::Seq => "Sequence",
        ScreenId::StepEdit => "Step Edit",
        ScreenId::TimeCorrect => "Time Correct",
        ScreenId::PadFx => "Pad FX",
        ScreenId::FlexBeat => "Flex Beat",
        ScreenId::FxSelect => "FX Select",
        ScreenId::Compressor => "Compressor",
        ScreenId::Song => "Song",
        ScreenId::Project => "Project",
        ScreenId::Record => "Sample Record",
        ScreenId::Resample => "Resample",
        ScreenId::Fader => "Fader",
        ScreenId::MidiConfig => "MIDI Config",
        ScreenId::InputConfig => "Input Config",
        ScreenId::Browser => "Sample Select",
        ScreenId::Name => "Name",
        ScreenId::Settings => "Settings",
        ScreenId::Menu => "Menu",
        ScreenId::Lessons => "Learn",
        ScreenId::ResamplePads => "Resample pads",
    }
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
    let pad = |p: usize| m.pad_label(p);
    if let Some(p) = m.ui.erased {
        return format!("Pad {} erased - tap here (or SHIFT + -) to undo", pad(p));
    }
    if let Some(s) = m.ui.erased_seq {
        return format!("SEQ {} erased - tap here (or SHIFT + -) to undo", s + 1);
    }
    if let Some(p) = m.ui.erase_events {
        return format!(
            "Erase pad {}'s events? B3 Do It, B1 Cancel",
            pad(p as usize)
        );
    }
    if let Some((_, param)) = m.ui.erase_auto {
        if param == mpc_core::project::AutoParam::Mute {
            return "Erase the recorded mutes? B3 Do It, B1 Cancel".into();
        }
        return "Erase this automation? B3 Do It, B1 Cancel".into();
    }
    if let Some(line) = super::latch::coach(m) {
        return line;
    }
    if let Some(c) = &m.copy {
        if c.seq {
            return format!("COPY {}: tap the pads to copy to, then let go", pad(m.sel));
        }
        return format!(
            "COPY {}, {}: tap the pads to copy to, then let go",
            pad(c.from),
            super::copy_with::hint(m)
        );
    }
    if m.holds.is_down("erase") {
        return format!("ERASE: {}", erase_what(m));
    }
    if let Some(p) = super::rec_length::waiting(m) {
        return format!(
            "Waiting for the loop's end to record {} - tap it or STOP to cancel",
            pad(p)
        );
    }
    match record::state(m) {
        RecState::Recording => {
            let s = record::take_seconds(m);
            let to = m.ui.record.target.map_or(String::new(), pad);
            return format!(
                "Recording {}:{:02} to {to} - tap it, STOP or SAMPLE REC to end",
                s / 60,
                s % 60
            );
        }
        RecState::Armed => {
            return format!(
                "Armed: recording starts above {:.0} dB - STOP cancels",
                m.ui.record.threshold_db
            );
        }
        _ => {}
    }
    if t.count_in {
        let (beat, of) = m.count_in_beat();
        return format!("Count-in {beat}/{of} - recording starts at bar 1");
    }
    if t.recording {
        return format!("Recording SEQ {seq} - tap pads; SEQ REC stops recording");
    }
    if t.armed {
        let first = if m.session.project.count_in {
            " (count-in first)"
        } else {
            ""
        };
        return format!("SEQ REC armed - press PLAY to record{first}");
    }
    if m.holds.shift_latch {
        return "SHIFT latched - next pad or button does its red name".into();
    }
    if m.shift() {
        return "SHIFT held - tap a pad or button for its red name".into();
    }
    screen_text(m, seq)
}

/// The chosen pad holds the last take, not yet trimmed.
fn fresh_take(m: &EngineModel) -> bool {
    let p = &m.kit.pads[m.sel];
    m.ui.record.target == Some(m.sel) && p.sample.is_some() && p.start == 0.0 && p.end >= 1.0
}

/// No pad on the shown bank has a sound.
fn bank_empty(m: &EngineModel) -> bool {
    let first = m.bank * mpc_core::PADS;
    m.kit.pads[first..first + mpc_core::PADS]
        .iter()
        .all(|p| p.sample.is_none())
}

fn screen_text(m: &EngineModel, seq: usize) -> String {
    if let Some(big) = super::big::coach(m) {
        return big;
    }
    let t = m.t();
    let pad = |p: usize| m.pad_label(p);
    match m.screen {
        ScreenId::Sample if t.playing => {
            format!("Playing SEQ {seq} - tap pads along; STOP stops")
        }
        ScreenId::Sample if fresh_take(m) => format!(
            "Your take is on {}: tap it to hear; K1 START and K2 END trim it",
            pad(m.sel)
        ),
        ScreenId::Sample if bank_empty(m) => format!(
            "No sounds on bank {} yet: SAMPLE REC records one, SAMPLE SEL loads one",
            (b'A' + m.bank as u8) as char
        ),
        ScreenId::Sample => format!("Tap pads to play; PLAY plays SEQ {seq}; MENU lists all"),
        ScreenId::Seq => match t.queued.filter(|&q| q != t.sequence) {
            Some(q) if t.playing => {
                format!(
                    "SEQ {} queued - starts when SEQ {} ends",
                    q + 1,
                    t.sequence + 1
                )
            }
            _ if t.playing => "Tap a pad to queue a sequence; STOP stops".into(),
            _ => format!("Sequence {seq} (SEQ {seq}): PLAY plays it; pads pick another (dim = empty)"),
        },
        ScreenId::Record => {
            let done =
                m.ui.record
                    .target
                    .filter(|&p| m.kit.pads[p].sample.is_some());
            match done {
                Some(p) => format!(
                    "Take on {} - SAMPLE, tap it to hear; K1 START, K2 END trim it",
                    pad(p)
                ),
                None if m.ui.record.threshold_db > THRESHOLD_MIN_DB => {
                    "Tap a pad to arm; recording starts when sound passes K3".into()
                }
                None => "Tap the pad to record onto; K1 picks the source".into(),
            }
        }
        ScreenId::Browser => format!(
            "Turn or tap a row; push or tap again loads it on {}",
            pad(m.sel)
        ),
        ScreenId::Resample => super::resample::coach(m),
        ScreenId::PadFx => super::pad_fx::coach(m),
        ScreenId::FlexBeat if !t.playing => {
            "PLAY first - Flex Beat acts on the playing sequence".into()
        }
        ScreenId::FlexBeat => "Tap pads 2-16 for an effect, pad 1 for none; K1 One Shot or Loop".into(),
        ScreenId::FxSelect => {
            "Turn to choose the effect; tap pads to send them through it (lit = in); B2 all pads, B3 bypass".into()
        }
        ScreenId::Menu => "Tap an entry to go there; CLOSE, MENU or Esc closes".into(),
        ScreenId::Lessons => super::learn::list::coach(m),
        ScreenId::ResamplePads => super::resample_pads::coach(m).into(),
        ScreenId::Name => "Turn for a letter, push for the next; B3 Do It, B1 Cancel".into(),
        ScreenId::Project => super::project::coach(m),
        ScreenId::Chop => "Chop: K3 TYPE picks how to slice; pads play the slices; SAMPLE goes back".into(),
        ScreenId::TimeCorrect => {
            "Fix the timing (TIME CORRECT): tap pads or B2 for all, B3 DO IT; B1 cancels".into()
        }
        ScreenId::Song if m.session.project.song.is_empty() => {
            "Song: tap a pad for its sequence, B3 INSERT adds it; PLAY plays the song".into()
        }
        ScreenId::Song => "Song: PLAY plays the parts in order; B3 INSERT adds the picked sequence".into(),
        s if s.is_menu() => format!("{}: SAMPLE or Esc leaves; MENU lists all", name(s)),
        s => format!("{}: SAMPLE goes back; MENU lists every page", name(s)),
    }
}

/// The coach line tapped: undoes the erase it names, or brings the big list back over the
/// pads; otherwise does nothing.
pub fn tap(m: &mut EngineModel) {
    if super::big::offered(m) && m.ui.big.hidden {
        super::big::pads(m, false);
    } else if m.ui.erased.is_some() || m.ui.erased_seq.is_some() {
        m.transport(crate::transport::Control::Undo);
        m.say("erase undone");
    }
}
