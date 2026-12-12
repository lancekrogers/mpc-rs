//! Port of term-mpc's sequencer: transport, 960 PPQ scheduling, recording, note repeat,
//! metronome and automation, run from inside the player's block loop. Positions are a float
//! anchor (frame, tick) plus a tempo, so an event's frame is always computed from the anchor.
//!
//! Nothing here allocates once a project is loaded: sequences carry room to record into,
//! and the lists the sequencer keeps have fixed capacity.

mod click;
mod data;
mod live;
mod run;
mod song;
mod triggers;

pub use click::Click;
pub use data::{AUTO_HEADROOM, Auto, Edit, NOTE_HEADROOM, Note, Recorded, SeqData};
pub use triggers::{MAX_TRIGGERS, Trig, Triggers};

use crate::kit::PAD_COUNT;
use crate::pad::PadParams;
use crate::project::{AutoParam, BpmMode, Metronome, Project, SEQUENCE_COUNT};
use crate::timing::{Division, PPQ, ticks_per_bar, ticks_per_frame};
use data::RecordLog;

/// Edits reported per callback before the app drains them.
pub const REPORT_CAPACITY: usize = 1024;
const LIVE_CAPACITY: usize = 1024;

/// term-mpc's `%` followed by a positive fix-up, kept to the same float operations.
pub(crate) fn md(v: f64, n: f64) -> f64 {
    ((v % n) + n) % n
}

#[derive(Debug, Clone, PartialEq)]
pub struct SeqConfig {
    pub bpm: f64,
    pub bpm_mode: BpmMode,
    pub time_sig: [u32; 2],
    pub q: Division,
    /// Time Correct swing, used by Note Repeat.
    pub swing: f64,
    /// Real-time swing applied to playback relative to Q.
    pub rt_swing: f64,
    pub rec_quantize: bool,
    pub metronome: Metronome,
    pub metro_volume: f64,
    pub count_in: bool,
    /// The count-in clicks whatever the metronome is (term-mpc); else only when the
    /// metronome is On or Record, as on the device.
    pub count_in_always_clicks: bool,
    /// Frames between what is rendered and what the player hears; live hits are stamped
    /// that much earlier.
    pub rec_offset: f64,
}

impl SeqConfig {
    pub fn of(p: &Project) -> SeqConfig {
        SeqConfig {
            bpm: p.bpm,
            bpm_mode: p.bpm_mode,
            time_sig: p.time_sig,
            q: p.q,
            swing: p.swing,
            rt_swing: p.rt_swing,
            rec_quantize: p.rec_quantize,
            metronome: p.metronome,
            metro_volume: p.metro_volume,
            count_in: p.count_in,
            count_in_always_clicks: false,
            rec_offset: 0.0,
        }
    }
}

/// Transport as the app shows it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SeqState {
    pub tick: f64,
    pub playing: bool,
    pub recording: bool,
    pub count_in: bool,
    pub armed: bool,
    pub sequence: usize,
    pub queued: Option<usize>,
    pub bpm: f64,
    pub length: f64,
    pub note_repeat: bool,
    pub can_recall: bool,
}

/// What the sequencer needs from the player it runs in.
pub struct Host<'a> {
    pub pads: &'a mut [PadParams],
    /// Tempo in effect; the player's Seq warp and Offset follow it.
    pub bpm: &'a mut f64,
    /// The next frame the player renders.
    pub now: f64,
}

#[derive(Debug, Clone, Copy)]
struct Prev {
    seq: usize,
    len: f64,
    end_tick: f64,
    tpf: f64,
    frame: f64,
}

/// Where a live hit landed, judged at the frame the player heard it.
#[derive(Debug, Clone, Copy)]
struct Heard {
    tick: f64,
    seq: usize,
    len: f64,
    /// Heard in the pass playing now, not just before a wrap or the end of a count-in.
    now: bool,
}

#[derive(Debug, Clone, Copy)]
struct Held {
    note: Note,
    seq: usize,
    at: f64,
    /// Pass the note was heard in; it may replay once that pass is over.
    pass: i64,
}

#[derive(Debug, Clone, Copy)]
struct Repeat {
    pad: u8,
    vel: u8,
    slice: Option<u8>,
    /// Next grid index to fire.
    next: f64,
    /// Fire grid index 0 after the next wrap? False when the press already took it.
    skip_zero: bool,
    /// Frame the free-running repeat (transport stopped) counts from.
    free_frame: f64,
}

#[derive(Debug, Clone, Copy)]
struct Off {
    pad: u8,
    frame: f64,
}

/// A live hit while playing, for Recall.
#[derive(Debug, Clone, Copy)]
struct LiveHit {
    tick: f64,
    pad: u8,
    vel: u8,
    slice: Option<u8>,
}

pub struct Seq {
    cfg: SeqConfig,
    rate: f64,
    seqs: Vec<SeqData>,

    playing: bool,
    recording: bool,
    armed: bool,
    counting: bool,
    count_end: f64,
    cur: usize,
    queued: Option<usize>,
    once: bool,
    pos: f64,

    anchor_frame: f64,
    anchor_tick: f64,
    tpf: f64,
    elapsed_base: f64,

    sched_ok: bool,
    auto_ok: bool,
    /// Events recorded during the current pass sound from the next pass on.
    fresh: u32,
    /// Events recorded at the next pass's downbeat; they become `fresh` at the wrap.
    carry: u32,
    next_set: u32,
    next_id: u32,
    pass: i64,
    /// The boundary just crossed (wrap or end of count-in), for hits heard before it.
    prev: Option<Prev>,
    log: RecordLog,
    report: Vec<Recorded>,
    dropped: u64,
    offs: Vec<Off>,
    held: Vec<Held>,
    repeat_on: bool,
    repeat_div: Division,
    repeats: Vec<Repeat>,
    erasing: [bool; PAD_COUNT],
    live_now: Vec<LiveHit>,
    live_last: Vec<LiveHit>,
    live_seq: usize,
    /// Static pad values replaced by automation playback, restored on stop.
    base: Vec<Option<f64>>,
    song: Vec<usize>,
    song_pos: Option<usize>,
}

impl Seq {
    pub fn new(rate: u32) -> Seq {
        let rate = rate.max(1) as f64;
        Seq {
            cfg: SeqConfig::of(&Project::new("")),
            rate,
            seqs: Vec::new(),
            playing: false,
            recording: false,
            armed: false,
            counting: false,
            count_end: 0.0,
            cur: 0,
            queued: None,
            once: false,
            pos: 0.0,
            anchor_frame: 0.0,
            anchor_tick: 0.0,
            tpf: ticks_per_frame(120.0, rate),
            elapsed_base: 0.0,
            sched_ok: false,
            auto_ok: false,
            fresh: 1,
            carry: 2,
            next_set: 2,
            next_id: 0,
            pass: 0,
            prev: None,
            log: RecordLog::new(),
            report: Vec::with_capacity(REPORT_CAPACITY),
            dropped: 0,
            offs: Vec::with_capacity(crate::mixer::MAX_VOICES * 16),
            held: Vec::with_capacity(PAD_COUNT),
            repeat_on: false,
            repeat_div: Division::Q16,
            repeats: Vec::with_capacity(PAD_COUNT),
            erasing: [false; PAD_COUNT],
            live_now: Vec::with_capacity(LIVE_CAPACITY),
            live_last: Vec::with_capacity(LIVE_CAPACITY),
            live_seq: 0,
            base: vec![None; PAD_COUNT * AutoParam::ALL.len()],
            song: Vec::new(),
            song_pos: None,
        }
    }

    pub fn config(&self) -> &SeqConfig {
        &self.cfg
    }

    pub fn sequence(&self, index: usize) -> Option<&SeqData> {
        self.seqs.get(index)
    }

    /// Recorded edits since the last drain, in order.
    pub fn report(&mut self) -> &mut Vec<Recorded> {
        &mut self.report
    }

    /// Hits, held notes, automation and erases not recorded because a sequence or the
    /// report was full.
    pub fn dropped(&self) -> u64 {
        self.dropped
    }

    /// The project's sequences and settings. Allocates: not for the audio callback.
    pub fn load(&mut self, p: &Project, host: &mut Host) {
        self.seqs = p.sequences.iter().map(SeqData::from_sequence).collect();
        for i in 0..self.seqs.len() {
            self.assign_ids(i);
        }
        self.log.clear();
        self.song = song::valid(&p.song);
        let rec_offset = self.cfg.rec_offset;
        self.cfg = SeqConfig {
            rec_offset,
            ..SeqConfig::of(p)
        };
        self.base.fill(None);
        self.invalidate();
        self.retempo(host);
    }

    fn assign_ids(&mut self, index: usize) {
        for n in &mut self.seqs[index].notes {
            self.next_id = self.next_id.wrapping_add(1).max(1);
            n.id = self.next_id;
        }
    }

    fn new_id(&mut self) -> u32 {
        self.next_id = self.next_id.wrapping_add(1).max(1);
        self.next_id
    }

    fn new_set(&mut self) -> u32 {
        self.next_set = self.next_set.wrapping_add(1).max(3);
        self.next_set
    }

    pub fn set_rec_offset(&mut self, frames: f64) {
        if frames.is_finite() {
            self.cfg.rec_offset = frames.max(0.0);
        }
    }

    pub fn set_global_bpm(&mut self, bpm: f64, host: &mut Host) {
        if !bpm.is_finite() {
            return;
        }
        self.cfg.bpm = bpm.clamp(1.0, 300.0);
        self.retempo(host);
    }

    pub fn configure(&mut self, next: SeqConfig, host: &mut Host) {
        let before = std::mem::replace(&mut self.cfg, next);
        let c = &mut self.cfg;
        if !(c.time_sig[0] >= 1 && [2, 4, 8, 16].contains(&c.time_sig[1])) {
            c.time_sig = before.time_sig;
        }
        if !c.bpm.is_finite() {
            c.bpm = before.bpm;
        }
        c.bpm = c.bpm.clamp(1.0, 300.0);
        if c.q != before.q || c.rt_swing != before.rt_swing || c.time_sig != before.time_sig {
            self.invalidate();
        }
        self.retempo(host);
    }

    /// A sequence edited by the app. Edits recorded after serial `seen` are merged into it;
    /// without `seen` it replaces everything. Returns the replaced data, to be dropped
    /// outside the callback.
    pub fn set_sequence(
        &mut self,
        index: usize,
        mut data: Box<SeqData>,
        seen: Option<u64>,
        host: &mut Host,
    ) -> Box<SeqData> {
        if index >= self.seqs.len() {
            return data;
        }
        std::mem::swap(&mut self.seqs[index], &mut data);
        self.assign_ids(index);
        self.log.merge(index, &mut self.seqs[index], seen);
        if index == self.cur {
            self.invalidate();
            self.retempo(host);
        }
        data
    }

    // ---- transport ----

    fn tpb(&self) -> f64 {
        ticks_per_bar(self.cfg.time_sig) as f64
    }

    fn seq_ticks(&self, index: usize) -> f64 {
        self.seqs
            .get(index)
            .map_or(self.tpb(), |s| s.bars.max(1) as f64 * self.tpb())
    }

    fn length(&self) -> f64 {
        self.seq_ticks(self.cur)
    }

    fn tick_at(&self, frame: f64) -> f64 {
        self.anchor_tick + (frame - self.anchor_frame) * self.tpf
    }

    fn frame_at(&self, tick: f64) -> f64 {
        self.anchor_frame + (tick - self.anchor_tick) / self.tpf
    }

    fn invalidate(&mut self) {
        self.sched_ok = false;
        self.auto_ok = false;
    }

    fn effective_bpm(&self) -> f64 {
        match (self.cfg.bpm_mode, self.seqs.get(self.cur)) {
            (BpmMode::Seq, Some(s)) => s.bpm,
            _ => self.cfg.bpm,
        }
    }

    /// Applies the effective tempo; while playing, re-anchors at the next frame.
    fn retempo(&mut self, host: &mut Host) {
        let bpm = self.effective_bpm();
        let tpf = ticks_per_frame(bpm, self.rate);
        if self.playing && tpf != self.tpf {
            let now = host.now;
            self.anchor_tick = self.tick_at(now);
            self.anchor_frame = now;
        }
        self.tpf = tpf;
        *host.bpm = bpm;
    }

    pub fn select(&mut self, index: usize, host: &mut Host) {
        self.select_with(index, false, host);
    }

    fn select_with(&mut self, index: usize, force: bool, host: &mut Host) {
        if index >= self.seqs.len().max(1) {
            return;
        }
        if self.playing && !force {
            if self.song_pos.is_none() {
                self.queued = (index != self.cur).then_some(index);
            }
            return;
        }
        if index != self.cur {
            self.cur = index;
            self.pos = 0.0;
            self.invalidate();
        }
        self.queued = None;
        self.retempo(host);
    }

    /// PLAY (from the start) or CONTINUE (from the playhead); `once` stops at the end.
    pub fn play(&mut self, sequence: Option<usize>, cont: bool, once: bool, host: &mut Host) {
        if let Some(s) = sequence {
            self.select_with(s, true, host);
        }
        self.song_pos = None;
        self.once = once;
        self.start(if cont { self.pos } else { 0.0 }, host);
    }

    fn start(&mut self, tick: f64, host: &mut Host) {
        let now = host.now;
        self.retempo(host);
        let len = self.length();
        self.playing = true;
        self.anchor_frame = now;
        self.anchor_tick = md(tick, len);
        self.elapsed_base = 0.0;
        self.counting = false;
        self.recording = false;
        if self.armed {
            self.armed = false;
            if self.cfg.count_in {
                self.counting = true;
                self.count_end = self.anchor_tick;
                self.anchor_tick -= self.tpb();
            } else {
                self.recording = true;
            }
        }
        self.fresh = self.new_set();
        self.carry = self.new_set();
        self.prev = None;
        self.live_now.clear();
        self.live_last.clear();
        self.live_seq = self.cur;
        let t = if self.counting {
            self.count_end
        } else {
            self.anchor_tick
        };
        let div = self.repeat_div.ticks() as f64;
        for r in &mut self.repeats {
            r.next = (t / div).ceil();
            r.skip_zero = false;
        }
    }

    pub fn stop(&mut self, host: &mut Host) {
        let now = host.now;
        if self.playing {
            self.finish_held(now);
            self.pos = if self.counting {
                self.count_end
            } else {
                md(self.tick_at(now).floor(), self.length())
            };
        }
        self.playing = false;
        self.recording = false;
        self.armed = false;
        self.counting = false;
        self.song_pos = None;
        self.queued = None;
        for off in &mut self.offs {
            off.frame = f64::NEG_INFINITY;
        }
        let n = AutoParam::ALL.len();
        for (i, b) in self.base.iter_mut().enumerate() {
            if let Some(v) = b.take()
                && let Some(p) = host.pads.get_mut(i / n)
            {
                crate::mixer::set_param_value(p, AutoParam::ALL[i % n], v);
            }
        }
        for r in &mut self.repeats {
            r.free_frame = now;
            r.next = 1.0;
        }
    }

    /// SEQ REC: arms while stopped, punches in or out while playing. `None` toggles.
    pub fn record(&mut self, on: Option<bool>, host: &mut Host) {
        let active = self.recording || self.counting || self.armed;
        let want = on.unwrap_or(!active);
        if !self.playing {
            self.armed = want;
            return;
        }
        if want {
            if !self.counting {
                self.recording = true;
            }
            return;
        }
        let now = host.now;
        self.finish_held(now);
        self.recording = false;
        if self.counting {
            self.counting = false;
            self.anchor_tick = self.count_end;
            self.anchor_frame = now;
            self.prev = None;
        }
    }

    /// Moves the playhead to `tick`, or by `delta` ticks.
    pub fn locate(&mut self, tick: Option<f64>, delta: Option<f64>, host: &mut Host) {
        if !tick.unwrap_or(0.0).is_finite() || !delta.unwrap_or(0.0).is_finite() {
            return;
        }
        let len = self.length();
        if !self.playing {
            let t = tick.unwrap_or(self.pos + delta.unwrap_or(0.0));
            self.pos = md(crate::params::js_round(t), len);
            return;
        }
        if self.counting {
            return;
        }
        let now = host.now;
        let target = md(
            tick.unwrap_or(self.tick_at(now) + delta.unwrap_or(0.0)),
            len,
        );
        self.anchor_tick = target;
        self.anchor_frame = now;
        self.prev = None;
    }

    pub fn note_repeat(&mut self, on: bool, division: Option<Division>) {
        self.repeat_on = on;
        if let Some(d) = division {
            self.repeat_div = d;
        }
        if !on {
            self.repeats.clear();
        }
    }

    /// ERASE held with a pad: its events go as the playhead passes them.
    pub fn erase_hold(&mut self, pad: usize, on: bool) {
        if let Some(e) = self.erasing.get_mut(pad) {
            *e = on;
        }
    }

    pub fn state(&self, now: f64, bpm: f64) -> SeqState {
        let mut tick = self.pos;
        if self.playing {
            tick = if self.counting {
                self.count_end
            } else {
                md((self.tick_at(now) + 1e-6).floor(), self.length())
            };
        }
        SeqState {
            tick,
            playing: self.playing,
            recording: self.recording,
            count_in: self.counting,
            armed: self.armed,
            sequence: self.cur,
            queued: self.queued,
            bpm,
            length: self.length(),
            note_repeat: self.repeat_on,
            can_recall: !self.live_last.is_empty() || !self.live_now.is_empty(),
        }
    }

    fn click_on(&self) -> bool {
        (self.counting && (self.cfg.count_in_always_clicks || self.cfg.metronome != Metronome::Off))
            || self.cfg.metronome == Metronome::On
            || (self.cfg.metronome == Metronome::Record && self.recording)
    }

    fn beat_ticks(&self) -> f64 {
        (PPQ as f64 * 4.0) / self.cfg.time_sig[1] as f64
    }
}

const _: () = assert!(SEQUENCE_COUNT <= u16::MAX as usize);
