//! Sequence length, speed, copy and Step Edit edits, as term-mpc's `seqedit.ts` does them.
//! Each returns a new sequence (or None when nothing can change) and leaves its input alone.

use crate::kit::PAD_COUNT;
use crate::params::js_round;
use crate::project::{AutoParam, MAX_BARS, MAX_SEQUENCE_BARS, Project, SEQUENCE_COUNT, Sequence};
use crate::timing::{Division, ticks_per_bar};

/// K1 steps through these; SHIFT+K1 reaches any length in between.
pub const BAR_STEPS: [u32; 8] = [1, 2, 4, 8, 16, 32, 64, 128];

fn sorted(mut s: Sequence) -> Sequence {
    s.events.sort_by_key(|e| e.tick);
    s.automation.sort_by_key(|a| a.tick);
    s
}

fn len(seq: &Sequence, time_sig: [u32; 2]) -> u32 {
    seq.bars * ticks_per_bar(time_sig)
}

/// K1 length: 1-128 bars; events past the end stay. Longer song-made sequences are fixed.
pub fn set_bars(seq: &Sequence, bars: i64) -> Option<Sequence> {
    if seq.bars > MAX_BARS {
        return None;
    }
    let bars = bars.clamp(1, MAX_BARS as i64) as u32;
    (bars != seq.bars).then(|| Sequence {
        bars,
        ..seq.clone()
    })
}

/// The next K1 step up or down (1, 2, 4, ... 128).
pub fn step_bars(bars: u32, dir: i32) -> u32 {
    if dir > 0 {
        BAR_STEPS
            .iter()
            .copied()
            .find(|&b| b > bars)
            .unwrap_or(MAX_BARS)
    } else {
        BAR_STEPS
            .iter()
            .rev()
            .copied()
            .find(|&b| b < bars)
            .unwrap_or(1)
    }
}

/// SHIFT+PAD 2: half the length; what was past the new end goes.
pub fn half_seq(seq: &Sequence, time_sig: [u32; 2]) -> Option<Sequence> {
    if seq.bars <= 1 {
        return None;
    }
    let bars = (seq.bars / 2).max(1);
    let end = bars * ticks_per_bar(time_sig);
    let mut out = seq.clone();
    out.bars = bars;
    out.events.retain(|e| e.tick < end);
    out.automation.retain(|a| a.tick < end);
    Some(sorted(out))
}

/// SHIFT+PAD 3: twice the length, the events repeated in the second half.
pub fn double_seq(seq: &Sequence, time_sig: [u32; 2]) -> Option<Sequence> {
    if seq.bars * 2 > MAX_BARS {
        return None;
    }
    let l = len(seq, time_sig);
    let mut out = seq.clone();
    out.bars = seq.bars * 2;
    out.events.retain(|e| e.tick < l);
    out.automation.retain(|a| a.tick < l);
    let events = out.events.clone();
    let autos = out.automation.clone();
    out.events.extend(events.into_iter().map(|mut e| {
        e.tick += l;
        e
    }));
    out.automation.extend(autos.into_iter().map(|mut a| {
        a.tick += l;
        a
    }));
    Some(sorted(out))
}

/// SHIFT+PAD 6: every tick and duration doubles, and the length too.
pub fn half_speed(seq: &Sequence, time_sig: [u32; 2]) -> Option<Sequence> {
    let bars = seq.bars * 2;
    if bars > MAX_SEQUENCE_BARS {
        return None;
    }
    let max = bars.max(MAX_BARS) as u64 * ticks_per_bar(time_sig) as u64;
    let mut out = seq.clone();
    out.bars = bars;
    out.events.retain(|e| (e.tick as u64) * 2 < max);
    out.automation.retain(|a| (a.tick as u64) * 2 < max);
    for e in &mut out.events {
        e.tick *= 2;
        e.dur *= 2;
    }
    for a in &mut out.automation {
        a.tick *= 2;
    }
    Some(sorted(out))
}

/// SHIFT+PAD 7: every tick and duration halves, and the length too (at least one bar).
pub fn double_speed(seq: &Sequence) -> Option<Sequence> {
    let mut out = seq.clone();
    out.bars = (seq.bars / 2).max(1);
    for e in &mut out.events {
        e.tick = js_round(e.tick as f64 / 2.0) as u32;
        e.dur = (js_round(e.dur as f64 / 2.0) as u32).max(1);
    }
    for a in &mut out.automation {
        a.tick = js_round(a.tick as f64 / 2.0) as u32;
    }
    let out = sorted(out);
    (out != *seq).then_some(out)
}

/// ERASE + a sequence's pad in Sequence Mode: events and automation go; length and tempo stay.
pub fn erase_sequence(seq: &Sequence) -> Sequence {
    Sequence {
        events: Vec::new(),
        automation: Vec::new(),
        ..seq.clone()
    }
}

/// One parameter's automation on one pad.
pub fn erase_automation(seq: &Sequence, pad: u8, param: AutoParam) -> Sequence {
    let mut out = seq.clone();
    out.automation.retain(|a| a.pad != pad || a.param != param);
    out
}

/// COPY in Sequence Mode: the sequence onto each target slot.
pub fn copy_sequence(project: &mut Project, from: usize, to: &[usize]) -> usize {
    let Some(src) = project.sequences.get(from).cloned() else {
        return 0;
    };
    let mut n = 0;
    for &t in to {
        if t != from && t < SEQUENCE_COUNT.min(project.sequences.len()) {
            project.sequences[t] = src.clone();
            n += 1;
        }
    }
    n
}

/// COPY in Sample Mode: the pad (sample and every setting) onto each target pad.
pub fn copy_pad(project: &mut Project, from: usize, to: &[usize]) -> usize {
    let Some(src) = project.pads.get(from).cloned() else {
        return 0;
    };
    let mut n = 0;
    for &t in to {
        if t != from && t < PAD_COUNT.min(project.pads.len()) {
            project.pads[t] = src.clone();
            n += 1;
        }
    }
    n
}

/// COPY with events: each target pad's events in `seq` give way to copies of `from`'s, at the
/// same ticks, velocities, lengths and slices. Returns the events copied per target.
pub fn copy_pad_events(seq: &mut Sequence, from: u8, to: &[u8]) -> usize {
    let src: Vec<_> = seq
        .events
        .iter()
        .filter(|e| e.pad == from)
        .cloned()
        .collect();
    for &t in to.iter().filter(|&&t| t != from) {
        seq.events.retain(|e| e.pad != t);
        for e in &src {
            let mut c = e.clone();
            c.pad = t;
            seq.insert(c);
        }
    }
    src.len()
}

/// Steps of length Q in the sequence.
pub fn step_count(seq: &Sequence, q: Division, time_sig: [u32; 2]) -> u32 {
    len(seq, time_sig).div_ceil(q.ticks()).max(1)
}

/// Indices of the events whose tick is on step `step` at Q.
pub fn events_at_step(seq: &Sequence, step: u32, q: Division) -> Vec<usize> {
    let lo = step * q.ticks();
    let hi = lo + q.ticks();
    seq.events
        .iter()
        .enumerate()
        .filter(|(_, e)| e.tick >= lo && e.tick < hi)
        .map(|(i, _)| i)
        .collect()
}

/// Fader in Step Edit: one event moved by `delta` ticks, wrapping. Returns the new index.
pub fn nudge(seq: &Sequence, index: usize, delta: i64, time_sig: [u32; 2]) -> (Sequence, usize) {
    if index >= seq.events.len() {
        return (seq.clone(), index);
    }
    let l = len(seq, time_sig) as i64;
    let mut out = seq.clone();
    let mut moved = out.events.remove(index);
    moved.tick = (moved.tick as i64 + delta).rem_euclid(l.max(1)) as u32;
    let at = out.events.partition_point(|e| e.tick <= moved.tick);
    out.events.insert(at, moved);
    (out, at)
}

/// K3 in Step Edit: velocity 1-127.
pub fn set_velocity(seq: &Sequence, index: usize, vel: i64) -> Sequence {
    let mut out = seq.clone();
    if let Some(e) = out.events.get_mut(index) {
        e.vel = vel.clamp(1, 127) as u8;
    }
    out
}

/// B3 in Step Edit: the event goes.
pub fn remove_event(seq: &Sequence, index: usize) -> Sequence {
    let mut out = seq.clone();
    if index < out.events.len() {
        out.events.remove(index);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::NoteEvent;

    fn seq(bars: u32, ticks: &[u32]) -> Sequence {
        let mut s = Sequence {
            bars,
            ..Sequence::default()
        };
        for &t in ticks {
            s.insert(NoteEvent::new(t, 1, 100, 240));
        }
        s
    }

    #[test]
    fn length_and_speed_edits_follow_term_mpc() {
        let sig = [4, 4];
        let s = seq(2, &[0, 3840, 4000]);
        let h = half_seq(&s, sig).unwrap();
        assert_eq!((h.bars, h.events.len()), (1, 1));
        assert!(half_seq(&h, sig).is_none());
        let d = double_seq(&h, sig).unwrap();
        assert_eq!(d.bars, 2);
        assert_eq!(
            d.events.iter().map(|e| e.tick).collect::<Vec<_>>(),
            [0, 3840]
        );
        let slow = half_speed(&s, sig).unwrap();
        assert_eq!(slow.bars, 4);
        assert_eq!(slow.events[2].tick, 8000);
        assert_eq!(slow.events[2].dur, 480);
        let fast = double_speed(&slow).unwrap();
        assert_eq!(fast, s);
        assert_eq!(step_bars(2, 1), 4);
        assert_eq!(step_bars(3, -1), 2);
        assert_eq!(step_bars(128, 1), 128);
        assert_eq!(set_bars(&s, 3).unwrap().bars, 3);
        assert!(set_bars(&s, 2).is_none());
    }

    #[test]
    fn step_edit_moves_one_event_and_wraps() {
        let sig = [4, 4];
        let s = seq(1, &[0, 240, 480]);
        assert_eq!(step_count(&s, Division::Q16, sig), 16);
        assert_eq!(events_at_step(&s, 1, Division::Q16), [1]);
        let (n, at) = nudge(&s, 0, -10, sig);
        assert_eq!((n.events[at].tick, at), (3830, 2));
        assert_eq!(set_velocity(&s, 1, 500).events[1].vel, 127);
        assert_eq!(remove_event(&s, 1).events.len(), 2);
        let mut p = Project::new("t");
        p.sequences[0] = s.clone();
        assert_eq!(copy_sequence(&mut p, 0, &[0, 3, 400]), 1);
        assert_eq!(p.sequences[3], s);
        p.pads[0].params.semi = 5.0;
        assert_eq!(copy_pad(&mut p, 0, &[1, 2]), 2);
        assert_eq!(p.pads[2].params.semi, 5.0);
        assert!(erase_sequence(&s).events.is_empty());
    }
}
