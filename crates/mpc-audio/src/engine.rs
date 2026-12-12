use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU32, AtomicU64, Ordering};

use mpc_core::chop::MAX_SLICES;
use mpc_core::fx::FxCommand;
use mpc_core::fx::knob::KnobFx;
use mpc_core::levels::SixteenLevels;
use mpc_core::project::AutoParam;
use mpc_core::seq::{Recorded, SeqConfig, SeqData};
use mpc_core::timing::Division;
use mpc_core::{BLOCK, KitChange, Player, WarpSet};

use crate::preview::{Clip, Preview};
use crate::sender::Sender;
use crate::sync::ClockOut;
use crate::tap::OutputTap;

/// Largest block rendered at once; bigger device buffers are rendered in chunks.
pub const MAX_BLOCK: usize = 2048;
pub const COMMAND_CAPACITY: usize = 256;
/// Recorded edits waiting for the app.
pub const EVENT_CAPACITY: usize = 4096;
const TRASH_CAPACITY: usize = 64;

#[derive(Debug)]
pub enum Command {
    Hit {
        pad: u8,
        velocity: u8,
    },
    /// A live hit of one slice of a pad (`None`: the whole pad).
    HitSlice {
        pad: u8,
        velocity: u8,
        slice: Option<u8>,
    },
    /// Pad let go: ends Note On voices and held notes.
    Release {
        pad: u8,
    },
    StopAll,
    /// PLAY from the start, or CONTINUE from the playhead.
    Play {
        cont: bool,
    },
    Stop,
    /// SEQ REC on, off, or toggled.
    Record(Option<bool>),
    /// Picks a sequence; while playing it waits for the end of the current one.
    Select(u8),
    Locate {
        tick: Option<f64>,
        delta: Option<f64>,
    },
    /// Global tempo; send the warp renders for it first (`Warps`).
    Bpm(f64),
    Configure(Box<SeqConfig>),
    EraseHold {
        pad: u8,
        on: bool,
    },
    NoteRepeat {
        on: bool,
        division: Division,
    },
    Recall,
    /// A sequence edited by the app, with the last recorded serial it applied.
    SetSequence {
        index: u8,
        data: Box<SeqData>,
        seen: Option<u64>,
    },
    Warps(Box<WarpSet>),
    /// PLAY in Song: the song from entry `from`, over and over.
    PlaySong {
        from: usize,
    },
    /// The song list, edited by the app.
    Song(Vec<usize>),
    /// New or edited samples and pads, built off the audio thread.
    Kit(Box<KitChange>),
    /// An effect control; ignored when no effects are installed.
    Fx(FxCommand),
    /// Another Knob FX type, built off the audio thread with `KnobFx::loaded`.
    KnobFx(Box<KnobFx>),
    Levels {
        full: bool,
        sixteen: SixteenLevels,
    },
    /// A pad's chop points: the first `count` of `points`.
    Slices {
        pad: u8,
        points: [f64; MAX_SLICES],
        count: u8,
    },
    /// MAIN VOLUME, 0..1.
    MainVolume(f64),
    /// Kit volume in dB.
    KitVolume(f64),
    /// A knob or fader move on a pad parameter; recorded as automation while recording.
    Automate {
        pad: u8,
        param: AutoParam,
        value: f64,
    },
    /// A sample heard while browsing, at the output rate; None stops it.
    Preview(Option<Box<Clip>>),
}

impl Command {
    /// A pad's chop points; past [`MAX_SLICES`] are dropped.
    pub fn slices(pad: usize, list: &[f64]) -> Command {
        let mut points = [0.0; MAX_SLICES];
        let count = list.len().min(MAX_SLICES);
        points[..count].copy_from_slice(&list[..count]);
        Command::Slices {
            pad: pad.min(u8::MAX as usize) as u8,
            points,
            count: count as u8,
        }
    }
}

/// Replaced data the audio thread hands back to be dropped elsewhere.
pub enum Trash {
    Sequence(Box<SeqData>),
    Warps(Box<WarpSet>),
    Config(Box<SeqConfig>),
    Song(Vec<usize>),
    Kit(Box<KitChange>),
    KnobFx(Box<KnobFx>),
    Preview(Box<Clip>),
}

/// Transport as last rendered.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Transport {
    pub playing: bool,
    pub recording: bool,
    pub count_in: bool,
    pub armed: bool,
    pub sequence: usize,
    pub queued: Option<usize>,
    pub tick: f64,
    pub length: f64,
    pub bpm: f64,
}

#[derive(Debug, Default)]
pub struct Status {
    active_voices: AtomicU32,
    callbacks: AtomicU64,
    frames: AtomicU64,
    last_callback_frames: AtomicU32,
    dropped_commands: AtomicU64,
    stream_errors: AtomicU64,
    playing: AtomicBool,
    recording: AtomicBool,
    count_in: AtomicBool,
    armed: AtomicBool,
    sequence: AtomicU32,
    queued: AtomicI64,
    tick: AtomicU64,
    length: AtomicU64,
    bpm: AtomicU64,
    not_recorded: AtomicU64,
    lost_events: AtomicU64,
    leaked: AtomicU64,
    warp_misses: AtomicU64,
    rec_offset: AtomicU32,
    song_pos: AtomicI64,
    peak_l: AtomicU32,
    peak_r: AtomicU32,
    sounding: [AtomicU64; 2],
    /// Pads the engine plays muted, recorded mutes included, as last rendered.
    muted: [AtomicU64; 2],
    /// Each pad's playhead, 0..1 of its sample as f32 bits (NaN: not sounding).
    playheads: Playheads,
    /// The compressor's gain reduction, dB as f32 bits.
    reduction: AtomicU32,
    previewing: AtomicBool,
}

#[derive(Debug)]
struct Playheads([AtomicU32; mpc_core::PAD_COUNT]);

impl Default for Playheads {
    fn default() -> Self {
        Playheads(std::array::from_fn(|_| AtomicU32::new(f32::NAN.to_bits())))
    }
}

impl Status {
    pub fn active_voices(&self) -> u32 {
        self.active_voices.load(Ordering::Relaxed)
    }
    pub fn callbacks(&self) -> u64 {
        self.callbacks.load(Ordering::Relaxed)
    }
    pub fn frames(&self) -> u64 {
        self.frames.load(Ordering::Relaxed)
    }
    pub fn last_callback_frames(&self) -> u32 {
        self.last_callback_frames.load(Ordering::Relaxed)
    }
    pub fn dropped_commands(&self) -> u64 {
        self.dropped_commands.load(Ordering::Relaxed)
    }
    pub fn stream_errors(&self) -> u64 {
        self.stream_errors.load(Ordering::Relaxed)
    }
    pub(crate) fn note_stream_error(&self) {
        self.stream_errors.fetch_add(1, Ordering::Relaxed);
    }
    /// Hits or edits not recorded because a sequence or the report was full.
    pub fn not_recorded(&self) -> u64 {
        self.not_recorded.load(Ordering::Relaxed)
    }
    /// Recorded edits the app never received because its queue was full.
    pub fn lost_events(&self) -> u64 {
        self.lost_events.load(Ordering::Relaxed)
    }
    /// Replaced data the audio thread could not hand back (leaked rather than freed there).
    pub fn leaked(&self) -> u64 {
        self.leaked.load(Ordering::Relaxed)
    }
    pub fn warp_misses(&self) -> u64 {
        self.warp_misses.load(Ordering::Relaxed)
    }
    /// Frames live hits are stamped earlier by, from the output latency.
    pub fn rec_offset(&self) -> u32 {
        self.rec_offset.load(Ordering::Relaxed)
    }
    /// The song entry playing, while a song plays.
    pub fn song_pos(&self) -> Option<usize> {
        let p = self.song_pos.load(Ordering::Relaxed);
        (p >= 0).then_some(p as usize)
    }
    pub fn transport(&self) -> Transport {
        let f = |a: &AtomicU64| f64::from_bits(a.load(Ordering::Relaxed));
        let q = self.queued.load(Ordering::Relaxed);
        Transport {
            playing: self.playing.load(Ordering::Relaxed),
            recording: self.recording.load(Ordering::Relaxed),
            count_in: self.count_in.load(Ordering::Relaxed),
            armed: self.armed.load(Ordering::Relaxed),
            sequence: self.sequence.load(Ordering::Relaxed) as usize,
            queued: (q >= 0).then_some(q as usize),
            tick: f(&self.tick),
            length: f(&self.length),
            bpm: f(&self.bpm),
        }
    }
    /// Output peaks (absolute, after the master stage) since the last call; resets them.
    pub fn take_peaks(&self) -> (f32, f32) {
        let r = Ordering::Relaxed;
        (
            f32::from_bits(self.peak_l.swap(0, r)),
            f32::from_bits(self.peak_r.swap(0, r)),
        )
    }
    /// Where `pad`'s newest voice reads, 0..1 of its sample, as last rendered.
    pub fn playhead(&self, pad: usize) -> Option<f64> {
        let v = f32::from_bits(self.playheads.0.get(pad)?.load(Ordering::Relaxed));
        (!v.is_nan()).then_some(v as f64)
    }

    /// The compressor's gain reduction in dB, as last rendered (0 without effects).
    pub fn reduction_db(&self) -> f64 {
        f32::from_bits(self.reduction.load(Ordering::Relaxed)) as f64
    }

    /// A browsed sample is being heard, as last rendered.
    pub fn previewing(&self) -> bool {
        self.previewing.load(Ordering::Relaxed)
    }

    /// Pads with a voice sounding, as last rendered.
    pub fn sounding(&self, pad: usize) -> bool {
        let word = self.sounding[(pad / 64).min(1)].load(Ordering::Relaxed);
        pad < 128 && word & (1 << (pad % 64)) != 0
    }

    /// Pads the engine plays muted, a sequence's recorded mutes included, as last rendered.
    pub fn muted(&self, pad: usize) -> bool {
        let word = self.muted[(pad / 64).min(1)].load(Ordering::Relaxed);
        pad < 128 && word & (1 << (pad % 64)) != 0
    }
    pub(crate) fn note_dropped(&self) {
        self.dropped_commands.fetch_add(1, Ordering::Relaxed);
    }
}

/// The UI side: sends commands without blocking, receives recorded edits.
pub struct Controller {
    tx: rtrb::Producer<Command>,
    events: rtrb::Consumer<Recorded>,
    trash: rtrb::Consumer<Trash>,
    status: Arc<Status>,
    aux: Option<rtrb::Producer<Command>>,
}

impl Controller {
    /// False if the queue is full (the command is dropped and counted).
    pub fn send(&mut self, cmd: Command) -> bool {
        let ok = self.tx.push(cmd).is_ok();
        if !ok {
            self.status.dropped_commands.fetch_add(1, Ordering::Relaxed);
        }
        ok
    }

    pub fn hit(&mut self, pad: usize, velocity: u8) -> bool {
        self.send(Command::Hit {
            pad: pad.min(u8::MAX as usize) as u8,
            velocity,
        })
    }

    pub fn release(&mut self, pad: usize) -> bool {
        self.send(Command::Release {
            pad: pad.min(u8::MAX as usize) as u8,
        })
    }

    /// Recorded edits, oldest first.
    pub fn drain(&mut self, mut f: impl FnMut(Recorded)) {
        while let Ok(r) = self.events.pop() {
            f(r);
        }
        self.collect_trash();
    }

    /// Drops what the audio thread replaced.
    pub fn collect_trash(&mut self) {
        while let Ok(t) = self.trash.pop() {
            drop(t);
        }
    }

    pub fn status(&self) -> &Arc<Status> {
        &self.status
    }

    /// A second sender for another thread (MIDI); there is one, so later calls get None.
    pub fn take_sender(&mut self) -> Option<Sender> {
        Some(Sender::new(self.aux.take()?, self.status.clone()))
    }
}

/// The audio side: owned by the real-time callback.
pub struct Engine {
    player: Player,
    rx: rtrb::Consumer<Command>,
    aux: rtrb::Consumer<Command>,
    events: rtrb::Producer<Recorded>,
    trash: rtrb::Producer<Trash>,
    status: Arc<Status>,
    /// The block being played out, and how much of it has been.
    l: Box<[f32; BLOCK]>,
    r: Box<[f32; BLOCK]>,
    played: usize,
    tap: Option<Box<dyn OutputTap>>,
    clock: Option<ClockOut>,
    preview: Preview,
    /// MAIN VOLUME, which the preview follows as the mixer does (squared).
    main: f64,
}

pub fn engine_pair(player: Player) -> (Controller, Engine) {
    let (tx, rx) = rtrb::RingBuffer::new(COMMAND_CAPACITY);
    let (aux_tx, aux) = rtrb::RingBuffer::new(COMMAND_CAPACITY);
    let (ev_tx, ev_rx) = rtrb::RingBuffer::new(EVENT_CAPACITY);
    let (trash_tx, trash_rx) = rtrb::RingBuffer::new(TRASH_CAPACITY);
    let status = Arc::new(Status::default());
    let main = player.mixer().main_volume();
    let controller = Controller {
        tx,
        events: ev_rx,
        trash: trash_rx,
        status: status.clone(),
        aux: Some(aux_tx),
    };
    let mut engine = Engine {
        player,
        rx,
        aux,
        events: ev_tx,
        trash: trash_tx,
        status,
        l: Box::new([0.0; BLOCK]),
        r: Box::new([0.0; BLOCK]),
        played: BLOCK,
        tap: None,
        clock: None,
        preview: Preview::default(),
        main,
    };
    engine.publish();
    (controller, engine)
}

impl Engine {
    pub fn player(&self) -> &Player {
        &self.player
    }

    pub fn status(&self) -> &Arc<Status> {
        &self.status
    }

    /// Output latency in frames, from the backend; hits are stamped that much earlier.
    pub fn set_latency(&mut self, frames: u32) {
        if frames != self.status.rec_offset.load(Ordering::Relaxed) {
            self.status.rec_offset.store(frames, Ordering::Relaxed);
            self.player.set_rec_offset(frames as f64);
        }
    }

    /// Sees (and may add to) every rendered block; set before the stream starts.
    pub fn set_tap(&mut self, tap: Box<dyn OutputTap>) {
        self.tap = Some(tap);
    }

    /// Sends MIDI clock from the rendered blocks; set before the stream starts.
    pub fn set_clock_out(&mut self, clock: ClockOut) {
        self.clock = Some(clock);
    }

    /// The whole callback body: apply queued commands, render, interleave into `out`.
    /// One output channel gets the mono sum; channels past the second get silence.
    /// No allocation, locking or blocking.
    pub fn process(&mut self, out: &mut [f32], channels: usize) {
        self.render_into(out, channels);
        self.end_callback(out.len() / channels.max(1));
    }

    fn discard(&mut self, t: Trash) {
        if let Err(rtrb::PushError::Full(t)) = self.trash.push(t) {
            std::mem::forget(t);
            self.status.leaked.fetch_add(1, Ordering::Relaxed);
        }
    }

    fn apply(&mut self, cmd: Command) {
        let p = &mut self.player;
        match cmd {
            Command::Hit { pad, velocity } => p.hit(pad as usize, velocity),
            Command::HitSlice {
                pad,
                velocity,
                slice,
            } => p.hit_slice(pad as usize, velocity, slice),
            Command::Release { pad } => p.release(pad as usize),
            Command::StopAll => {
                p.stop_all();
                if let Some(old) = self.preview.set(None) {
                    self.discard(Trash::Preview(old));
                }
            }
            Command::Play { cont } => p.play(None, cont, false),
            Command::Stop => p.stop(),
            Command::Record(on) => p.record(on),
            Command::Select(i) => p.select(i as usize),
            Command::Locate { tick, delta } => p.locate(tick, delta),
            Command::Bpm(bpm) => p.set_bpm(bpm),
            Command::Configure(cfg) => {
                p.configure((*cfg).clone());
                self.discard(Trash::Config(cfg));
            }
            Command::EraseHold { pad, on } => p.erase_hold(pad as usize, on),
            Command::NoteRepeat { on, division } => p.note_repeat(on, Some(division)),
            Command::Recall => p.recall(),
            Command::SetSequence { index, data, seen } => {
                let old = p.set_sequence(index as usize, data, seen);
                self.discard(Trash::Sequence(old));
            }
            Command::Warps(w) => {
                let old = p.mixer_mut().swap_warps(w);
                self.discard(Trash::Warps(old));
            }
            Command::Levels { full, sixteen } => {
                p.mixer_mut().set_full_level(full);
                p.mixer_mut().set_sixteen_levels(sixteen);
            }
            Command::Slices { pad, points, count } => {
                p.mixer_mut()
                    .set_slices(pad as usize, &points[..count as usize]);
            }
            Command::Kit(mut c) => {
                p.mixer_mut().swap_kit(&mut c);
                self.discard(Trash::Kit(c));
            }
            Command::Fx(c) => {
                if let Some(fx) = p.mixer_mut().fx_mut() {
                    fx.apply(c);
                }
            }
            Command::KnobFx(k) => {
                let old = match p.mixer_mut().fx_mut() {
                    Some(fx) => fx.swap_knob_fx(k),
                    None => k,
                };
                self.discard(Trash::KnobFx(old));
            }
            Command::PlaySong { from } => p.play_song(from, false),
            Command::Song(song) => {
                let old = p.set_song(song);
                self.discard(Trash::Song(old));
            }
            Command::MainVolume(v) => {
                p.mixer_mut().set_main_volume(v);
                self.main = p.mixer().main_volume();
            }
            Command::KitVolume(db) => p.mixer_mut().set_kit_volume_db(db),
            Command::Automate { pad, param, value } => p.automate(pad as usize, param, value),
            Command::Preview(clip) => {
                if let Some(old) = self.preview.set(clip) {
                    self.discard(Trash::Preview(old));
                }
            }
        }
    }

    /// One 256-frame block, as term-mpc renders: queued commands apply between blocks, never
    /// inside one, whatever size the device asks for.
    fn render_block(&mut self) {
        while let Ok(cmd) = self.rx.pop().or_else(|_| self.aux.pop()) {
            self.apply(cmd);
        }
        if let Some(c) = &mut self.clock {
            c.block(&self.player.state(), BLOCK);
        }
        self.player.render(&mut self.l[..], &mut self.r[..]);
        if let Some(c) = &mut self.clock {
            c.pad_notes(self.player.seq_notes());
            if !self.player.state().playing {
                c.release_held();
            }
        }
        if let Some(tap) = &mut self.tap {
            tap.process(&mut self.l[..], &mut self.r[..]);
        }
        let gain = (self.main * self.main) as f32;
        self.preview.mix(&mut self.l[..], &mut self.r[..], gain);
        while let Some(done) = self.preview.finished() {
            self.discard(Trash::Preview(done));
        }
        let peak = |x: &[f32]| x.iter().fold(0.0f32, |m, v| m.max(v.abs()));
        let (pl, pr) = (peak(&self.l[..]), peak(&self.r[..]));
        self.status
            .peak_l
            .fetch_max(pl.to_bits(), Ordering::Relaxed);
        self.status
            .peak_r
            .fetch_max(pr.to_bits(), Ordering::Relaxed);
        self.played = 0;
    }

    /// `process` without the per-callback bookkeeping, for callers that split one callback.
    pub fn render_into(&mut self, out: &mut [f32], channels: usize) {
        if let Some(c) = &mut self.clock {
            c.begin_callback(self.status.frames(), self.status.rec_offset());
        }
        let channels = channels.max(1);
        let frames = out.len() / channels;
        let mut done = 0;
        while done < frames {
            if self.played == BLOCK {
                self.render_block();
            }
            let n = (frames - done).min(BLOCK - self.played);
            let (l, r) = (
                &self.l[self.played..self.played + n],
                &self.r[self.played..self.played + n],
            );
            let dest = &mut out[done * channels..(done + n) * channels];
            for (i, frame) in dest.chunks_exact_mut(channels).enumerate() {
                if channels == 1 {
                    frame[0] = 0.5 * (l[i] + r[i]);
                } else {
                    frame[0] = l[i];
                    frame[1] = r[i];
                    frame[2..].fill(0.0);
                }
            }
            self.played += n;
            done += n;
        }
        out[frames * channels..].fill(0.0);
        let Engine {
            player,
            events,
            status,
            ..
        } = self;
        player.drain(|r| {
            if events.push(r).is_err() {
                status.lost_events.fetch_add(1, Ordering::Relaxed);
            }
        });
    }

    fn publish(&mut self) {
        let s = &self.status;
        let t = self.player.state();
        let r = Ordering::Relaxed;
        s.playing.store(t.playing, r);
        s.recording.store(t.recording, r);
        s.count_in.store(t.count_in, r);
        s.armed.store(t.armed, r);
        s.sequence.store(t.sequence as u32, r);
        s.queued.store(t.queued.map_or(-1, |q| q as i64), r);
        s.tick.store(t.tick.to_bits(), r);
        s.length.store(t.length.to_bits(), r);
        s.bpm.store(t.bpm.to_bits(), r);
        let song_pos = self.player.seq().song_pos();
        s.song_pos.store(song_pos.map_or(-1, |p| p as i64), r);
        s.not_recorded.store(self.player.seq().dropped(), r);
        s.warp_misses.store(self.player.mixer().warp_misses(), r);
        s.active_voices
            .store(self.player.mixer().active_voices() as u32, r);
        let sounding = self.player.mixer().pads_sounding();
        for (w, word) in s.sounding.iter().enumerate() {
            let mut bits = 0u64;
            for (i, on) in sounding.iter().skip(w * 64).take(64).enumerate() {
                bits |= u64::from(*on) << i;
            }
            word.store(bits, r);
        }
        let pads = &self.player.mixer().kit().pads;
        for (w, word) in s.muted.iter().enumerate() {
            let mut bits = 0u64;
            for (i, p) in pads.iter().skip(w * 64).take(64).enumerate() {
                bits |= u64::from(p.mute) << i;
            }
            word.store(bits, r);
        }
        let mut heads = [0f32; mpc_core::PAD_COUNT];
        self.player.mixer().playheads(&mut heads);
        for (a, h) in s.playheads.0.iter().zip(heads) {
            a.store(h.to_bits(), r);
        }
        let gr = self
            .player
            .mixer()
            .fx()
            .map_or(0.0, |f| f.compressor().reduction_db());
        s.reduction.store((gr as f32).to_bits(), r);
        s.previewing.store(self.preview.playing(), r);
    }

    pub fn end_callback(&mut self, frames: usize) {
        if let Some(c) = &mut self.clock {
            c.end_callback();
        }
        self.publish();
        let s = &self.status;
        s.callbacks.fetch_add(1, Ordering::Relaxed);
        s.frames.fetch_add(frames as u64, Ordering::Relaxed);
        s.last_callback_frames
            .store(frames as u32, Ordering::Relaxed);
    }
}
