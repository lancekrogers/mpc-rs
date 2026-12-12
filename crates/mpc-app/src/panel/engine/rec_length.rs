//! Rec Length, K2 on Sample Record and Input Config: FREE records until stopped (up to the
//! 20-minute cap); SEQ records exactly one pass of the current sequence at its tempo. With
//! SEQ while the sequence plays, the take waits for the end of the current loop and starts
//! there; stopped, it starts at the tap (or the threshold) and the sequence stays stopped.
//! Kept in the project as `record.length`, where term-mpc reads it too.

use mpc_core::limits::MAX_SAMPLE_SECONDS;
use mpc_core::record::RecConfig;

use super::EngineModel;
use super::screen::Knob;

/// Rate the sequence's length is measured at; the take is stored at this rate.
const RATE: u32 = mpc_core::take::TAKE_RATE;

#[derive(Debug, Default)]
pub struct RecLengthUi {
    waiting: Option<Wait>,
}

#[derive(Debug, Clone, Copy)]
struct Wait {
    pad: usize,
    seq: usize,
    tick: f64,
}

pub fn is_seq(m: &EngineModel) -> bool {
    m.session
        .project
        .rest
        .get("record")
        .and_then(|r| r.get("length"))
        .and_then(|v| v.as_str())
        == Some("seq")
}

fn set_seq(m: &mut EngineModel, seq: bool) {
    let record = m
        .session
        .project
        .rest
        .entry("record")
        .or_insert_with(|| serde_json::json!({}));
    if let Some(o) = record.as_object_mut() {
        o.insert("length".into(), if seq { "seq" } else { "free" }.into());
    }
    m.session.dirty = true;
}

/// One pass of the current sequence, in seconds.
pub fn seconds(m: &EngineModel) -> f64 {
    let i = super::seq::current(m);
    mpc_core::export::sequence_frames_exact(&m.session.project, i, RATE) / RATE as f64
}

pub fn knob(m: &EngineModel) -> Knob {
    if is_seq(m) {
        Knob::new("LENGTH", format!("SEQ {:.2}s", seconds(m)), 1.0)
    } else {
        Knob::new("LENGTH", "FREE", 0.0)
    }
}

pub fn turn(m: &mut EngineModel, dir: i32) {
    if dir == 0 {
        return;
    }
    set_seq(m, dir > 0);
    let seq = super::seq::current(m) + 1;
    m.say(if dir > 0 {
        format!(
            "Rec Length SEQ: a take is one pass of SEQ {seq} ({:.2}s); playing, it starts at the loop's end",
            seconds(m)
        )
    } else {
        "Rec Length FREE: a take runs until you stop it".to_string()
    });
}

/// Before a take onto `pad`: its length is set; true when it waits for the loop's end.
pub fn before_take(m: &mut EngineModel, pad: usize) -> bool {
    let seq = is_seq(m);
    let max = if seq { seconds(m) } else { MAX_SAMPLE_SECONDS };
    if let Some(s) = m.sampling.as_mut() {
        let config = RecConfig {
            max_seconds: max,
            ..s.config()
        };
        s.set_config(config);
    }
    let t = m.t();
    if !(seq && t.playing && !t.count_in) {
        return false;
    }
    m.ui.rec_length.waiting = Some(Wait {
        pad,
        seq: t.sequence,
        tick: t.tick,
    });
    m.say(format!(
        "{}: the take starts at the end of this loop; tap it again or STOP to cancel",
        m.pad_label(pad)
    ));
    true
}

/// The pad a take waits for the loop's end to start on.
pub fn waiting(m: &EngineModel) -> Option<usize> {
    m.ui.rec_length.waiting.map(|w| w.pad)
}

/// Lets a waiting take go; true when one was waiting.
pub fn cancel(m: &mut EngineModel) -> bool {
    m.ui.rec_length.waiting.take().is_some()
}

/// Each tick: a waiting take starts once the playhead wraps or the next sequence begins.
pub fn tick(m: &mut EngineModel) {
    let Some(w) = m.ui.rec_length.waiting else {
        return;
    };
    let t = m.t();
    if !t.playing {
        m.ui.rec_length.waiting = None;
        m.say("playback stopped: the take did not start");
        return;
    }
    if t.tick + 1e-6 < w.tick || t.sequence != w.seq {
        m.ui.rec_length.waiting = None;
        super::record::begin(m, w.pad);
        return;
    }
    if let Some(w) = m.ui.rec_length.waiting.as_mut() {
        w.tick = t.tick;
    }
}
