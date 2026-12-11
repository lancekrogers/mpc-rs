//! The block loop: count-in and loop boundaries, triggers at exact frames, Note On releases,
//! automation, ERASE, Note Repeat.

use super::{Host, Off, Prev, Seq, Triggers, md};
use crate::mixer::param_field;
use crate::params::js_round;
use crate::project::AutoParam;
use crate::seq::data::Edit;
use crate::timing::swing_tick;

impl Seq {
    /// Triggers for the frames `[start, start + frames)`, offsets relative to `start`.
    pub fn block(&mut self, start: f64, frames: f64, out: &mut Triggers, host: &mut Host) {
        let end = start + frames;
        if !self.offs.is_empty() {
            self.flush_offs(start, end, out);
        }
        if !self.playing {
            if !self.repeats.is_empty() {
                self.free_repeat(start, end, out);
            }
            return;
        }
        let mut f = start;
        for _ in 0..64 {
            let len = self.length();
            let t_a = self.tick_at(f);
            let t_end = self.tick_at(end);
            let boundary = if self.counting { self.count_end } else { len };
            let t_b = t_end.min(boundary);
            if t_b > t_a {
                self.segment(t_a, t_b, start, frames, out, host);
            }
            if t_end < boundary {
                return;
            }
            let at = f.max(self.frame_at(boundary));
            if self.counting {
                self.counting = false;
                self.recording = true;
                self.prev = Some(Prev {
                    seq: self.cur,
                    len,
                    end_tick: self.count_end,
                    tpf: self.tpf,
                    frame: at,
                });
                let div = self.repeat_div.ticks() as f64;
                for r in &mut self.repeats {
                    r.next = (self.count_end / div).ceil();
                    r.skip_zero = false;
                }
                f = at;
                continue;
            }
            if !self.wrap(at, host) {
                return;
            }
            f = at;
        }
    }

    fn flush_offs(&mut self, start: f64, end: f64, out: &mut Triggers) {
        let mut keep = 0;
        for i in 0..self.offs.len() {
            let off = self.offs[i];
            if off.frame < end {
                out.up(0f64.max((off.frame - start - 1e-6).ceil()), off.pad);
            } else {
                self.offs[keep] = off;
                keep += 1;
            }
        }
        self.offs.truncate(keep);
    }

    fn offset(&self, tick: f64, start: f64) -> f64 {
        0f64.max((self.frame_at(tick) - start - 1e-6).ceil())
    }

    fn schedule(&mut self) {
        if self.sched_ok {
            return;
        }
        let len = self.length();
        let q = self.cfg.q.ticks() as f64;
        let trip = self.cfg.q.triplet();
        let swing = self.cfg.rt_swing;
        let s = &mut self.seqs[self.cur];
        s.sched.clear();
        for (i, ev) in s.notes.iter().enumerate() {
            let t = ev.tick as f64;
            if t < len && s.sched.len() < s.sched.capacity() {
                s.sched.push((swing_tick(t, q, swing, len, trip), i as u32));
            }
        }
        for i in 1..s.sched.len() {
            let x = s.sched[i];
            let mut j = i;
            while j > 0 && s.sched[j - 1].0 > x.0 {
                s.sched[j] = s.sched[j - 1];
                j -= 1;
            }
            s.sched[j] = x;
        }
        self.sched_ok = true;
    }

    fn auto_schedule(&mut self) {
        if self.auto_ok {
            return;
        }
        let len = self.length();
        let s = &mut self.seqs[self.cur];
        s.auto_sched.clear();
        for (i, a) in s.autos.iter().enumerate() {
            if (a.tick as f64) < len && s.auto_sched.len() < s.auto_sched.capacity() {
                s.auto_sched.push(i as u32);
            }
        }
        let autos = &s.autos;
        let sched = &mut s.auto_sched;
        for i in 1..sched.len() {
            let x = sched[i];
            let mut j = i;
            while j > 0 && autos[sched[j - 1] as usize].tick > autos[x as usize].tick {
                sched[j] = sched[j - 1];
                j -= 1;
            }
            sched[j] = x;
        }
        self.auto_ok = true;
    }

    fn segment(
        &mut self,
        t_a: f64,
        t_b: f64,
        start: f64,
        frames: f64,
        out: &mut Triggers,
        host: &mut Host,
    ) {
        let end = start + frames;
        if self.click_on() {
            let beat = self.beat_ticks();
            let bar = self.tpb();
            let gain = self.cfg.metro_volume;
            let mut k = (t_a / beat - 1e-9).ceil();
            while k * beat < t_b {
                let t = k * beat;
                let accent = md(js_round(t), bar) == 0.0;
                out.click(self.offset(t, start), accent, gain);
                k += 1.0;
            }
        }
        if self.counting {
            return;
        }

        self.auto_schedule();
        let params = AutoParam::ALL.len();
        for k in 0..self.seqs[self.cur].auto_sched.len() {
            let s = &self.seqs[self.cur];
            let a = s.autos[s.auto_sched[k] as usize];
            let tick = a.tick as f64;
            if tick < t_a {
                continue;
            }
            if tick >= t_b {
                break;
            }
            if a.sets.has(self.fresh) {
                continue;
            }
            let Some(pad) = host.pads.get_mut(a.pad as usize) else {
                continue;
            };
            let slot = &mut self.base[a.pad as usize * params + a.param as usize];
            if slot.is_none() {
                *slot = Some(*param_field(pad, a.param));
            }
            out.param(self.offset(tick, start), a.pad, a.param, a.value);
        }

        if self.erasing.iter().any(|&e| e) {
            self.erase_range(t_a, t_b);
        }

        self.schedule();
        let cur = self.cur;
        let lo = self.seqs[cur].sched.partition_point(|e| e.0 < t_a);
        for i in lo..self.seqs[cur].sched.len() {
            let (eff, idx) = self.seqs[cur].sched[i];
            if eff >= t_b {
                break;
            }
            let ev = self.seqs[cur].notes[idx as usize];
            if ev.sets.has(self.fresh) {
                continue;
            }
            out.down(
                self.offset(eff, start),
                ev.pad,
                ev.vel,
                ev.slice,
                (ev.dur as f64 / self.tpf) as f32,
            );
            if host.pads.get(ev.pad as usize).is_some_and(|p| p.note_on) {
                let off_frame = self.frame_at(eff) + ev.dur as f64 / self.tpf;
                if off_frame < end {
                    out.up(0f64.max((off_frame - start - 1e-6).ceil()), ev.pad);
                } else if self.offs.len() < self.offs.capacity() {
                    self.offs.push(Off {
                        pad: ev.pad,
                        frame: off_frame,
                    });
                }
            }
        }

        if !self.repeats.is_empty() {
            self.play_repeat(t_a, t_b, start, out, host);
        }
    }

    fn erase_range(&mut self, t_a: f64, t_b: f64) {
        let cur = self.cur;
        let from = t_a.floor();
        let erasing = self.erasing;
        let hit = |e: &super::Note| {
            let t = e.tick as f64;
            erasing[e.pad as usize] && t >= from && t < t_b
        };
        let count = self.seqs[cur].notes.iter().filter(|e| hit(e)).count();
        if count == 0 {
            return;
        }
        if self.report.capacity() - self.report.len() < count + self.held.len() {
            self.dropped += count as u64;
            return;
        }
        for i in 0..self.seqs[cur].notes.len() {
            let e = self.seqs[cur].notes[i];
            if !hit(&e)
                || self.seqs[cur].notes[..i]
                    .iter()
                    .any(|p| hit(p) && p.pad == e.pad)
            {
                continue;
            }
            let n = self.log.next();
            for j in i..self.seqs[cur].notes.len() {
                let x = self.seqs[cur].notes[j];
                if hit(&x) && x.pad == e.pad {
                    let r = super::Recorded {
                        seq: cur,
                        n,
                        edit: Edit::Erase {
                            pad: x.pad,
                            tick: x.tick,
                        },
                    };
                    self.log.add(r);
                    self.report.push(r);
                }
            }
        }
        self.seqs[cur].notes.retain(|e| !hit(e));
        self.sched_ok = false;
    }

    fn play_repeat(&mut self, t_a: f64, t_b: f64, start: f64, out: &mut Triggers, host: &mut Host) {
        let div = self.repeat_div.ticks() as f64;
        let len = self.length();
        let trip = self.repeat_div.triplet();
        let swing = self.cfg.swing;
        for ri in 0..self.repeats.len() {
            loop {
                let r = self.repeats[ri];
                if r.next * div >= len {
                    break;
                }
                let g = r.next * div;
                let eff = swing_tick(g, div, swing, len, trip);
                if eff >= t_b {
                    break;
                }
                self.repeats[ri].next += 1.0;
                if eff < t_a {
                    continue;
                }
                // While recording, a grid point already in the sequence plays from it.
                if self.recording
                    && self.seqs[self.cur]
                        .notes
                        .iter()
                        .any(|e| e.pad == r.pad && e.tick as f64 == g && !e.sets.has(self.fresh))
                {
                    continue;
                }
                out.down(self.offset(eff, start), r.pad, r.vel, r.slice, 0.0);
                if self.recording {
                    let note =
                        super::Note::new(g as u32, r.pad, r.vel, crate::timing::PPQ / 4, r.slice);
                    self.record_repeat(note, host);
                }
            }
        }
    }

    fn free_repeat(&mut self, start: f64, end: f64, out: &mut Triggers) {
        let div = self.repeat_div.ticks() as f64;
        let trip = self.repeat_div.triplet();
        let swing = self.cfg.swing;
        for r in &mut self.repeats {
            loop {
                let x = r.free_frame
                    + swing_tick(r.next * div, div, swing, f64::INFINITY, trip) / self.tpf;
                if x >= end {
                    break;
                }
                if x >= start {
                    out.down(
                        0f64.max((x - start - 1e-6).ceil()),
                        r.pad,
                        r.vel,
                        r.slice,
                        0.0,
                    );
                }
                r.next += 1.0;
            }
        }
    }

    /// Loop end at `frame`: overdub continues, a queued sequence starts. False if playback
    /// stopped.
    fn wrap(&mut self, frame: f64, host: &mut Host) -> bool {
        let len = self.length();
        self.prev = Some(Prev {
            seq: self.cur,
            len,
            end_tick: len,
            tpf: self.tpf,
            frame,
        });
        self.elapsed_base += len;
        self.pass += 1;
        self.fresh = self.carry;
        self.carry = self.new_set();
        self.hold_fresh();
        std::mem::swap(&mut self.live_last, &mut self.live_now);
        self.live_now.clear();
        if self.song_step() {
            return self.end_at(frame);
        }
        let next = match self.queued.take() {
            Some(q) => q,
            None if self.once => return self.end_at(frame),
            None => self.cur,
        };
        if next != self.cur {
            self.cur = next;
            self.live_seq = next;
            self.live_last.clear();
            self.invalidate();
        }
        self.anchor_tick = 0.0;
        self.anchor_frame = frame;
        let bpm = self.effective_bpm();
        self.tpf = crate::timing::ticks_per_frame(bpm, self.rate);
        *host.bpm = bpm;
        for r in &mut self.repeats {
            r.next = if r.skip_zero { 1.0 } else { 0.0 };
            r.skip_zero = false;
        }
        true
    }

    fn end_at(&mut self, frame: f64) -> bool {
        self.finish_held(frame);
        self.playing = false;
        self.recording = false;
        self.song_pos = None;
        self.pos = 0.0;
        false
    }
}
