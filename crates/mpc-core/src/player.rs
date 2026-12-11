//! The mixer with the sequencer and metronome around it, rendering in term-mpc's order:
//! voice refresh at each 256-frame block, the sequencer's triggers for the span in offset
//! order, the master stage, then the click on top.

use crate::kit::Kit;
use crate::mixer::{BLOCK, Mixer};
use crate::project::{AutoParam, Project};
use crate::seq::{Click, Host, Recorded, Seq, SeqConfig, SeqData, SeqState, Trig, Triggers};
use crate::timing::{Division, ticks_per_bar, ticks_per_frame};

pub struct Player {
    mixer: Mixer,
    seq: Seq,
    click: Click,
    trig: Triggers,
    frame: u64,
    notes: Vec<SeqNote>,
}

/// A note the sequencer played during the last `render`, for Pad MIDI Out.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SeqNote {
    /// Frame offset into the last `render` call.
    pub at: usize,
    pub pad: u8,
    /// 0 for a release.
    pub vel: u8,
    /// The event's length in frames, 0 when unknown.
    pub len: f32,
    pub has_sample: bool,
    /// The pad plays Note On: its release comes as its own note.
    pub held: bool,
}

macro_rules! host {
    ($s:ident) => {
        &mut Host {
            pads: &mut $s.mixer.kit.pads,
            bpm: &mut $s.mixer.bpm,
            now: $s.frame as f64,
        }
    };
}

impl Player {
    /// Loads the project's sequences and settings (chop points, Full Level, 16 Levels) and
    /// prepares warp renders for every tempo it can reach. Not for the audio callback.
    pub fn new(kit: Kit, project: &Project, rate: u32) -> Player {
        let mut p = Player {
            mixer: Mixer::new(kit, rate),
            seq: Seq::new(rate),
            click: Click::new(rate),
            trig: Triggers::default(),
            frame: 0,
            notes: Vec::with_capacity(crate::seq::MAX_TRIGGERS),
        };
        p.mixer.set_main_volume(project.main_volume);
        p.mixer.set_kit_volume_db(project.kit_volume_db);
        p.seq.load(project, host!(p));
        let (full, six) = crate::levels::from_project(project);
        p.mixer.set_full_level(full);
        p.mixer.set_sixteen_levels(six);
        for (i, pad) in project.pads.iter().enumerate() {
            p.mixer.set_slices(i, &pad.chop.points);
        }
        p.mixer.prepare_tempos(&project_tempos(project));
        p
    }

    /// Puts the effects behind the mixer with the project's settings, as term-mpc always runs
    /// them. Allocates about 50 MB; not for the audio callback.
    pub fn install_fx(&mut self, project: &Project) {
        let s = crate::fx::settings::FxSettings::of_project(project);
        self.mixer.install_fx().apply_settings(&s);
    }

    /// A kit with an empty project at the kit's tempo and volume.
    pub fn from_kit(kit: Kit, rate: u32) -> Player {
        let mut p = Project::new(&kit.name);
        p.bpm = kit.bpm;
        p.kit_volume_db = kit.volume_db;
        Player::new(kit, &p, rate)
    }

    /// Frames between rendering and hearing; live hits are recorded that much earlier.
    pub fn set_rec_offset(&mut self, frames: f64) {
        self.seq.set_rec_offset(frames);
    }

    pub fn mixer(&self) -> &Mixer {
        &self.mixer
    }

    pub fn mixer_mut(&mut self) -> &mut Mixer {
        &mut self.mixer
    }

    pub fn seq(&self) -> &Seq {
        &self.seq
    }

    /// Frames rendered so far.
    pub fn frame(&self) -> u64 {
        self.frame
    }

    pub fn state(&self) -> SeqState {
        self.seq.state(self.frame as f64, self.mixer.bpm)
    }

    /// A live pad hit: recorded if recording, and played now.
    pub fn hit(&mut self, pad: usize, vel: u8) {
        self.hit_slice(pad, vel, None);
    }

    /// A live hit of one slice of a pad (`None`: the whole pad), recorded with its slice and
    /// with the velocity Full Level and 16 Levels give it.
    pub fn hit_slice(&mut self, pad: usize, vel: u8, slice: Option<u8>) {
        if vel == 0 {
            return;
        }
        let rec = self.mixer.recorded_velocity(pad, vel);
        self.seq.pad_down(pad, rec, slice, host!(self));
        self.mixer.play(pad, vel, slice.map(usize::from), false);
    }

    pub fn release(&mut self, pad: usize) {
        self.seq.pad_up(pad, host!(self));
        self.mixer.release(pad);
    }

    pub fn play(&mut self, sequence: Option<usize>, cont: bool, once: bool) {
        self.seq.play(sequence, cont, once, host!(self));
    }

    pub fn stop(&mut self) {
        self.seq.stop(host!(self));
    }

    pub fn play_song(&mut self, from: usize, once: bool) {
        self.seq.play_song(from, once, host!(self));
    }

    /// Returns the old song list, to be dropped outside the callback.
    pub fn set_song(&mut self, song: Vec<usize>) -> Vec<usize> {
        self.seq.set_song(song)
    }

    pub fn record(&mut self, on: Option<bool>) {
        self.seq.record(on, host!(self));
    }

    pub fn select(&mut self, index: usize) {
        self.seq.select(index, host!(self));
    }

    pub fn locate(&mut self, tick: Option<f64>, delta: Option<f64>) {
        self.seq.locate(tick, delta, host!(self));
    }

    pub fn configure(&mut self, cfg: SeqConfig) {
        self.seq.configure(cfg, host!(self));
    }

    pub fn set_bpm(&mut self, bpm: f64) {
        self.seq.set_global_bpm(bpm, host!(self));
    }

    pub fn note_repeat(&mut self, on: bool, division: Option<Division>) {
        self.seq.note_repeat(on, division);
    }

    pub fn erase_hold(&mut self, pad: usize, on: bool) {
        self.seq.erase_hold(pad, on);
    }

    pub fn automate(&mut self, pad: usize, param: AutoParam, value: f64) {
        self.seq.automate(pad, param, value, host!(self));
    }

    pub fn recall(&mut self) {
        self.seq.recall();
    }

    /// Replaces a sequence (edits recorded after serial `seen` are kept) and returns the old
    /// data, to be dropped outside the callback.
    pub fn set_sequence(
        &mut self,
        index: usize,
        data: Box<SeqData>,
        seen: Option<u64>,
    ) -> Box<SeqData> {
        self.seq.set_sequence(index, data, seen, host!(self))
    }

    /// Recorded edits since the last call, oldest first.
    pub fn drain(&mut self, mut f: impl FnMut(Recorded)) {
        for r in self.seq.report().drain(..) {
            f(r);
        }
    }

    pub fn stop_all(&mut self) {
        self.mixer.stop_all();
    }

    /// Overwrites `l` and `r` (equal length) with the next frames. Never allocates.
    /// The notes the sequencer played in the last `render`.
    pub fn seq_notes(&self) -> &[SeqNote] {
        &self.notes
    }

    pub fn render(&mut self, l: &mut [f32], r: &mut [f32]) {
        self.notes.clear();
        let n = l.len().min(r.len());
        let mut done = 0;
        while done < n {
            let a = self.mixer.span_start();
            let m = (n - done).min(BLOCK - a);
            self.trig.clear();
            let start = self.frame as f64;
            let Player {
                mixer, seq, trig, ..
            } = self;
            seq.block(
                start,
                m as f64,
                trig,
                &mut Host {
                    pads: &mut mixer.kit.pads,
                    bpm: &mut mixer.bpm,
                    now: start,
                },
            );
            self.trig.sort();
            if a == 0 && self.mixer.fx().is_some() {
                let s = self.seq.state(start, self.mixer.bpm);
                if let Some(fx) = self.mixer.fx_mut() {
                    fx.set_transport(s.playing, s.tick);
                }
            }
            let mut pos = 0;
            let mut click = None;
            for &(off, t) in self.trig.iter() {
                let o = (off.max(0.0) as usize).min(m);
                if let Trig::Click { accent, gain } = t {
                    click = Some((o, accent, gain));
                    continue;
                }
                self.mixer.render_voices(a + pos, a + o);
                pos = pos.max(o);
                match t {
                    Trig::Down {
                        pad,
                        vel,
                        slice,
                        len,
                    } => {
                        self.mixer
                            .play(pad as usize, vel, slice.map(usize::from), true);
                        note(&mut self.notes, &self.mixer, done + o, pad, vel, len);
                    }
                    Trig::Up { pad } => {
                        self.mixer.release(pad as usize);
                        note(&mut self.notes, &self.mixer, done + o, pad, 0, 0.0);
                    }
                    Trig::Param { pad, param, value } => {
                        self.mixer.set_param(pad as usize, param, value)
                    }
                    Trig::Click { .. } => {}
                }
            }
            self.mixer.render_voices(a + pos, a + m);
            let (ol, or) = (&mut l[done..done + m], &mut r[done..done + m]);
            self.mixer.span_end(a, ol, or);
            if let Some((o, accent, gain)) = click {
                self.click.start(o, accent, gain);
            }
            let master = self.mixer.main_volume() * self.mixer.main_volume();
            self.click.render(ol, or, master);
            self.frame += m as u64;
            done += m;
        }
    }
}

fn note(notes: &mut Vec<SeqNote>, mixer: &Mixer, at: usize, pad: u8, vel: u8, len: f32) {
    if notes.len() < notes.capacity() {
        let p = mixer.kit.pads.get(pad as usize);
        notes.push(SeqNote {
            at,
            pad,
            vel,
            len,
            has_sample: p.is_some_and(|p| p.sample.is_some()),
            held: p.is_some_and(|p| p.note_on),
        });
    }
}

/// The tempos a project can reach: its own and each sequence's.
pub fn project_tempos(project: &Project) -> Vec<f64> {
    let mut tempos = vec![project.bpm];
    tempos.extend(project.sequences.iter().map(|s| s.bpm));
    tempos
}

/// Exact length in frames of one pass of sequence `index`, as term-mpc's `renderLength`.
pub fn sequence_frames(project: &Project, index: usize, rate: u32) -> usize {
    let Some(s) = project.sequences.get(index) else {
        return 0;
    };
    let ticks = s.bars.max(1) as f64 * ticks_per_bar(project.time_sig) as f64;
    let frames = ticks / ticks_per_frame(project.sequence_bpm(index), rate as f64);
    0f64.max((frames - 1e-6).ceil()) as usize
}

/// Port of term-mpc's `renderOffline` for one sequence: played once from the start, with the
/// metronome, count-in and main volume left out.
pub fn render_sequence(
    kit: Kit,
    project: &Project,
    index: usize,
    rate: u32,
) -> (Vec<f32>, Vec<f32>) {
    let mut p = project.clone();
    p.metronome = crate::project::Metronome::Off;
    p.count_in = false;
    p.main_volume = 1.0;
    let mut player = Player::new(kit, &p, rate);
    player.install_fx(&p);
    player.play(Some(index), false, true);
    let total = sequence_frames(&p, index, rate);
    let mut l = vec![0.0; total];
    let mut r = vec![0.0; total];
    let mut done = 0;
    while done < total {
        let n = BLOCK.min(total - done);
        player.render(&mut l[done..done + n], &mut r[done..done + n]);
        done += n;
    }
    (l, r)
}
