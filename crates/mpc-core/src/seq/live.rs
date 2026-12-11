//! Live input: hits stamped at the tick the player heard them, recorded into the pass they
//! belong to; Note On lengths; Note Repeat presses; automation; Recall.

use super::{Heard, Held, Host, LiveHit, Repeat, Seq, md};
use crate::params::js_round;
use crate::project::AutoParam;
use crate::seq::data::{Auto, Edit, Note, Recorded, Sets};
use crate::timing::{PPQ, unswing_tick};

const MAX_SAFE_INTEGER: f64 = 9007199254740991.0;

/// Which "recorded this pass" set a new event joins.
#[derive(Clone, Copy)]
enum Hold {
    None,
    Fresh,
    Carry,
}

impl Seq {
    /// Position of what the player is hearing now, or None during count-in or when stopped.
    fn heard(&self, now: f64) -> Option<Heard> {
        if !self.playing || self.counting {
            return None;
        }
        let at = now - self.cfg.rec_offset;
        if let Some(p) = self.prev
            && at < p.frame
        {
            let tick = md(p.end_tick - (p.frame - at) * p.tpf, p.len);
            return Some(Heard {
                tick: self.straight(tick, p.len),
                seq: p.seq,
                len: p.len,
                now: false,
            });
        }
        let len = self.length();
        Some(Heard {
            tick: self.straight(md(self.tick_at(at), len), len),
            seq: self.cur,
            len,
            now: true,
        })
    }

    /// A live hit's tick with RT swing taken out, so playback (which swings again) puts it
    /// where it was played.
    fn straight(&self, t: f64, len: f64) -> f64 {
        let q = self.cfg.q;
        unswing_tick(t, q.ticks() as f64, self.cfg.rt_swing, len, q.triplet())
    }

    pub(super) fn elapsed_at(&self, frame: f64) -> f64 {
        self.elapsed_base + self.tick_at(frame)
    }

    pub fn pad_down(&mut self, pad: usize, vel: u8, slice: Option<u8>, host: &mut Host) {
        let Ok(pad) = u8::try_from(pad) else {
            return;
        };
        if self.repeat_on {
            self.start_repeat(pad, vel, slice, host);
        }
        let Some(h) = self.heard(host.now) else {
            return;
        };
        if !self.recording {
            if self.live_now.len() < self.live_now.capacity() {
                self.live_now.push(LiveHit {
                    tick: h.tick,
                    pad,
                    vel,
                    slice,
                });
            }
            return;
        }
        if self.repeat_on {
            return;
        }
        let q = if self.cfg.rec_quantize {
            self.cfg.q.ticks() as f64
        } else {
            1.0
        };
        self.record_at(h, js_round(h.tick / q) * q, pad, vel, slice, true, host);
    }

    pub fn pad_up(&mut self, pad: usize, host: &mut Host) {
        self.repeats.retain(|r| r.pad as usize != pad);
        if let Some(i) = self.held.iter().position(|h| h.note.pad as usize == pad) {
            let elapsed = self.elapsed_at(host.now);
            self.finish_note(i, elapsed);
        }
    }

    /// Records a live hit at `tick` (already rounded) of the pass it was heard in. Rounded up
    /// to the loop end it belongs to the next downbeat; when that downbeat is still ahead the
    /// sequencer must not play it on top of the hit.
    #[allow(clippy::too_many_arguments)]
    fn record_at(
        &mut self,
        h: Heard,
        tick: f64,
        pad: u8,
        vel: u8,
        slice: Option<u8>,
        live: bool,
        host: &mut Host,
    ) {
        let (seq, tick, hold, pass) = if tick < h.len {
            let hold = if h.now { Hold::Fresh } else { Hold::None };
            (
                h.seq,
                tick,
                hold,
                if h.now { self.pass } else { self.pass - 1 },
            )
        } else if h.now {
            (self.cur, 0.0, Hold::Carry, self.pass + 1)
        } else {
            (self.cur, 0.0, Hold::Fresh, self.pass)
        };
        let note = Note::new(tick as u32, pad, vel, PPQ / 4, slice);
        self.record_note(seq, note, live, hold, pass, host);
    }

    pub(super) fn record_repeat(&mut self, note: Note, host: &mut Host) {
        let (cur, pass) = (self.cur, self.pass);
        self.record_note(cur, note, false, Hold::Fresh, pass, host);
    }

    fn live_sets(&self) -> [u32; 2] {
        [self.fresh, self.carry]
    }

    fn report_room(&self) -> usize {
        self.report.capacity() - self.report.len()
    }

    fn record_note(
        &mut self,
        index: usize,
        mut ev: Note,
        live: bool,
        hold: Hold,
        pass: i64,
        host: &mut Host,
    ) {
        let note_on = live && host.pads.get(ev.pad as usize).is_some_and(|p| p.note_on);
        let full = self.seqs.get(index).is_none_or(|s| s.note_room() == 0);
        if full || self.report_room() < self.held.len() + 1 {
            self.dropped += 1;
            return;
        }
        ev.id = self.new_id();
        let live_sets = self.live_sets();
        match hold {
            Hold::Fresh => ev.sets.add(self.fresh, live_sets),
            Hold::Carry => ev.sets.add(self.carry, live_sets),
            Hold::None => {}
        }
        self.seqs[index].insert_note(ev);
        if index == self.cur {
            self.sched_ok = false;
        }
        if note_on {
            if let Some(i) = self.held.iter().position(|h| h.note.pad == ev.pad) {
                let elapsed = self.elapsed_at(host.now);
                self.finish_note(i, elapsed);
            }
            ev.sets.add(self.fresh, live_sets);
            self.with_note(index, ev.id, |n| n.sets = ev.sets);
            let at = self.elapsed_at(host.now);
            self.held.push(Held {
                note: ev,
                seq: index,
                at,
                pass,
            });
            return;
        }
        self.emit(index, Edit::Note(ev));
    }

    fn with_note(&mut self, seq: usize, id: u32, f: impl FnOnce(&mut Note)) -> bool {
        match self.seqs[seq].notes.iter_mut().find(|n| n.id == id) {
            Some(n) => {
                f(n);
                true
            }
            None => false,
        }
    }

    pub(super) fn finish_note(&mut self, held: usize, elapsed: f64) {
        let mut h = self.held.remove(held);
        let len = self.seq_ticks(h.seq);
        h.note.dur = 1f64.max(len.min(js_round(elapsed - h.at))) as u32;
        let dur = h.note.dur;
        let drop_fresh = h.pass != self.pass;
        let fresh = self.fresh;
        if drop_fresh {
            h.note.sets.remove(fresh);
        }
        let found = self.with_note(h.seq, h.note.id, |n| {
            n.dur = dur;
            if drop_fresh {
                n.sets.remove(fresh);
            }
        });
        if !found && !self.seqs[h.seq].insert_note(h.note) {
            self.dropped += 1;
            return;
        }
        if h.seq == self.cur {
            self.sched_ok = false;
        }
        self.emit(h.seq, Edit::Note(h.note));
    }

    pub(super) fn finish_held(&mut self, frame: f64) {
        let elapsed = self.elapsed_at(frame);
        while !self.held.is_empty() {
            self.finish_note(0, elapsed);
        }
    }

    pub(super) fn hold_fresh(&mut self) {
        let fresh = self.fresh;
        let live_sets = self.live_sets();
        for i in 0..self.held.len() {
            let Held { seq, note, .. } = self.held[i];
            self.held[i].note.sets.add(fresh, live_sets);
            self.with_note(seq, note.id, |n| n.sets.add(fresh, live_sets));
        }
    }

    pub(super) fn emit(&mut self, seq: usize, edit: Edit) {
        let n = self.log.next();
        let r = Recorded { seq, n, edit };
        self.log.add(r);
        if self.report.len() < self.report.capacity() {
            self.report.push(r);
        } else {
            self.dropped += 1;
        }
    }

    fn start_repeat(&mut self, pad: u8, vel: u8, slice: Option<u8>, host: &mut Host) {
        let div = self.repeat_div.ticks() as f64;
        let mut r = Repeat {
            pad,
            vel,
            slice,
            next: 1.0,
            skip_zero: false,
            free_frame: host.now,
        };
        if let Some(h) = self.heard(host.now) {
            let k0 = js_round(h.tick / div);
            if !h.now {
                r.next = (self.tick_at(host.now) / div).ceil();
            } else if k0 * div >= h.len {
                r.next = MAX_SAFE_INTEGER;
                r.skip_zero = true;
            } else {
                r.next = k0 + 1.0;
            }
            if self.recording {
                self.record_at(h, k0 * div, pad, vel, slice, false, host);
            }
        }
        if let Some(i) = self.repeats.iter().position(|x| x.pad == pad) {
            self.repeats[i] = r;
        } else if self.repeats.len() < self.repeats.capacity() {
            self.repeats.push(r);
        }
    }

    /// A parameter moved while recording: stored at the heard tick.
    pub fn automate(&mut self, pad: usize, param: AutoParam, value: f64, host: &mut Host) {
        let Some(h) = self.heard(host.now) else {
            return;
        };
        if !self.recording || !value.is_finite() || pad >= host.pads.len() {
            return;
        }
        if self.seqs[h.seq].auto_room() == 0 || self.report_room() < self.held.len() + 1 {
            self.dropped += 1;
            return;
        }
        let mut ev = Auto {
            tick: (js_round(h.tick) % h.len) as u32,
            pad: pad as u8,
            param,
            value,
            sets: Sets::default(),
        };
        if h.now {
            ev.sets.add(self.fresh, self.live_sets());
        }
        self.seqs[h.seq].insert_auto(ev);
        if h.seq == self.cur {
            self.auto_ok = false;
        }
        self.base[pad * AutoParam::ALL.len() + param as usize] = None;
        self.emit(h.seq, Edit::Auto(ev));
    }

    /// SHIFT + SEQ REC: the pad hits of the last pass (or this one) become events.
    pub fn recall(&mut self) {
        let last = !self.live_last.is_empty();
        let take = if last {
            &self.live_last
        } else {
            &self.live_now
        };
        if take.is_empty() {
            return;
        }
        let index = self.live_seq;
        let len = self.seq_ticks(index);
        let q = self.cfg.q.ticks() as f64;
        let quantize = self.cfg.rec_quantize;
        for i in 0..take.len() {
            let hit = if last {
                self.live_last[i]
            } else {
                self.live_now[i]
            };
            let t = if quantize {
                js_round(hit.tick / q) * q
            } else {
                js_round(hit.tick)
            };
            let mut ev = Note::new(md(t, len) as u32, hit.pad, hit.vel, PPQ / 4, hit.slice);
            if self.seqs[index].note_room() == 0 || self.report_room() < self.held.len() + 1 {
                self.dropped += 1;
                continue;
            }
            ev.id = self.new_id();
            if !last {
                ev.sets.add(self.fresh, self.live_sets());
            }
            self.seqs[index].insert_note(ev);
            self.emit(index, Edit::Note(ev));
        }
        if index == self.cur {
            self.sched_ok = false;
        }
        if last {
            self.live_last.clear();
        } else {
            self.live_now.clear();
        }
    }
}
