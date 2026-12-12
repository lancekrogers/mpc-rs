//! Sample Mode parameters (label, value text, position, step and drag) and the pages B1-B3
//! cycle through, as term-mpc's table has them. Knobs, the encoder and -/+ use the same table.

use mpc_core::project::AutoParam;
use mpc_core::{DecayFrom, FilterType, PadParams, Warp, WarpMode};

use super::EngineModel;
use super::screen::Knob;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum P {
    Start,
    End,
    Loop,
    ZoomStart,
    ZoomEnd,
    ZoomLoop,
    Volume,
    KitVolume,
    Pan,
    AmpAttack,
    AmpDecay,
    AmpDecayFrom,
    VelSens,
    Semi,
    Fine,
    Warp,
    Beats,
    Poly,
    MuteGroup,
    PadLink,
    Offset,
    Cutoff,
    Reso,
    FilterType,
    FenvAttack,
    FenvDecay,
    FenvDecayFrom,
    FenvDepth,
}

pub struct Page {
    pub name: &'static str,
    /// B1, B2 or B3 cycles to it.
    pub button: usize,
    pub knobs: [Option<P>; 3],
    pub shift: [Option<P>; 3],
}

use P::*;

pub const PAGES: [Page; 7] = [
    Page {
        name: "TRIM",
        button: 0,
        knobs: [Some(Start), Some(End), Some(Loop)],
        shift: [Some(ZoomStart), Some(ZoomEnd), Some(ZoomLoop)],
    },
    Page {
        name: "MIX",
        button: 0,
        knobs: [Some(Volume), None, Some(Pan)],
        shift: [None, Some(KitVolume), None],
    },
    Page {
        name: "AMP ENV",
        button: 0,
        knobs: [Some(AmpAttack), Some(AmpDecay), Some(VelSens)],
        shift: [None, Some(AmpDecayFrom), None],
    },
    Page {
        name: "TUNE",
        button: 1,
        knobs: [Some(Semi), Some(Fine), Some(Warp)],
        shift: [None, None, Some(Beats)],
    },
    Page {
        name: "PLAY",
        button: 1,
        knobs: [Some(Poly), Some(MuteGroup), Some(Offset)],
        shift: [None, Some(PadLink), None],
    },
    Page {
        name: "FILTER",
        button: 2,
        knobs: [Some(Cutoff), Some(Reso), Some(FilterType)],
        shift: [None, None, None],
    },
    Page {
        name: "FILT ENV",
        button: 2,
        knobs: [Some(FenvAttack), Some(FenvDecay), Some(FenvDepth)],
        shift: [None, Some(FenvDecayFrom), None],
    },
];

const GAP: f64 = 0.001;

pub fn db_text(db: f64) -> String {
    if db == f64::NEG_INFINITY {
        "-INF".into()
    } else {
        format!("{}{db:.2}dB", if db > 0.0 { "+" } else { "" })
    }
}

pub fn db_meter(db: f64) -> f64 {
    if db == f64::NEG_INFINITY {
        0.0
    } else {
        ((db + 74.0) / 80.0).clamp(0.0, 1.0)
    }
}

pub fn db_from_meter(v: f64) -> f64 {
    if v <= 0.005 {
        f64::NEG_INFINITY
    } else {
        ((-74.0 + v * 80.0) * 10.0).round() / 10.0
    }
}

pub fn step_db(db: f64, dir: i32) -> f64 {
    if db == f64::NEG_INFINITY {
        return if dir > 0 { -74.0 } else { f64::NEG_INFINITY };
    }
    let next = db + dir as f64;
    if next < -74.0 {
        f64::NEG_INFINITY
    } else {
        next.min(6.0)
    }
}

fn pan_text(v: f64) -> String {
    match v {
        0.0 => "C".into(),
        v if v < 0.0 => format!("{}L", -v),
        v => format!("{v}R"),
    }
}

fn off_or(v: u8) -> String {
    if v == 0 { "OFF".into() } else { v.to_string() }
}

fn signed(v: f64) -> String {
    format!("{}{v}", if v > 0.0 { "+" } else { "" })
}

fn from_text(f: DecayFrom) -> &'static str {
    match f {
        DecayFrom::Start => "START",
        DecayFrom::End => "END",
    }
}

const WARP_STEPS: usize = 153;

fn warp_index(w: Warp) -> usize {
    match w {
        Warp::Off => 0,
        Warp::Percent(p) => (p.round() as usize).clamp(50, 200) - 49,
        Warp::Seq => WARP_STEPS - 1,
    }
}

fn warp_at(i: usize) -> Warp {
    match i {
        0 => Warp::Off,
        i if i >= WARP_STEPS - 1 => Warp::Seq,
        i => Warp::Percent((i + 49) as f64),
    }
}

fn beats_list() -> impl Iterator<Item = f64> {
    [0.25, 0.5].into_iter().chain((1..=128).map(f64::from))
}

fn step_list(v: f64, list: impl Iterator<Item = f64>, dir: i32) -> f64 {
    let all: Vec<f64> = list.collect();
    let at = all.iter().position(|x| (*x - v).abs() < 1e-9).unwrap_or(0) as i32;
    all[(at + dir.signum()).clamp(0, all.len() as i32 - 1) as usize]
}

fn int(v: f64, dir: i32, lo: f64, hi: f64) -> f64 {
    (v + dir as f64).clamp(lo, hi)
}

impl P {
    pub fn label(self, p: &PadParams) -> &'static str {
        match self {
            Start => "START",
            End => "END",
            Loop => "LOOP",
            ZoomStart => "ZOOM:START",
            ZoomEnd => "ZOOM:END",
            ZoomLoop => "ZOOM:LOOP",
            Volume => "VOLUME",
            KitVolume => "KIT VOL",
            Pan => "PAN",
            AmpAttack | FenvAttack => "ATTACK",
            AmpDecay | FenvDecay if p.note_on => "RELEASE",
            AmpDecay | FenvDecay => "DECAY",
            AmpDecayFrom | FenvDecayFrom => "DECAY FROM",
            VelSens => "VEL SENS",
            Semi => "SEMI",
            Fine => "FINE",
            Warp => "WARP",
            Beats => "# BEATS",
            Poly => "POLY",
            MuteGroup => "MUTE GRP",
            PadLink => "PAD LINK",
            Offset => "OFFSET",
            Cutoff => "CUTOFF",
            Reso => "RESO",
            FilterType => "TYPE",
            FenvDepth => "DEPTH",
        }
    }

    /// Unavailable now: Pitch warp takes over tuning.
    pub fn off(self, p: &PadParams) -> bool {
        matches!(self, Semi | Fine) && p.warp_mode == WarpMode::Pitch && p.warp != Warp::Off
    }

    fn zoom(self) -> Option<usize> {
        match self {
            ZoomStart => Some(0),
            ZoomEnd => Some(1),
            ZoomLoop => Some(2),
            _ => None,
        }
    }

    pub fn display(self, m: &EngineModel, p: &PadParams) -> String {
        if self.off(p) {
            return "--".into();
        }
        match self {
            Start => format!("{:.2}%", p.start * 100.0),
            End => format!("{:.2}%", p.end * 100.0),
            Loop => format!(
                "{:.2}%",
                if p.loop_lock { p.start } else { p.loop_point } * 100.0
            ),
            ZoomStart | ZoomEnd | ZoomLoop => {
                format!("{:.0}%", m.ui.sample.zoom[self.zoom().unwrap_or(0)])
            }
            Volume => db_text(p.volume_db),
            KitVolume => db_text(m.session.project.kit_volume_db),
            Pan => pan_text(p.pan),
            AmpAttack => p.amp_attack.to_string(),
            AmpDecay => p.amp_decay.to_string(),
            AmpDecayFrom => from_text(p.amp_decay_from).into(),
            VelSens => p.vel_sens.to_string(),
            Semi => signed(p.semi),
            Fine => signed(p.fine),
            Warp => super::view::warp_text(p.warp),
            Beats => p.beats.to_string(),
            Poly => if p.mono { "MONO" } else { "POLY" }.into(),
            MuteGroup => off_or(p.mute_group),
            PadLink => off_or(p.pad_link),
            Offset => format!("{:.0}%", p.offset * 100.0),
            Cutoff => p.cutoff.to_string(),
            Reso => p.reso.to_string(),
            FilterType => match p.filter_type {
                FilterType::Off => "OFF".into(),
                t => t.name().to_uppercase(),
            },
            FenvAttack => p.fenv_attack.to_string(),
            FenvDecay => p.fenv_decay.to_string(),
            FenvDecayFrom => from_text(p.fenv_decay_from).into(),
            FenvDepth => p.fenv_depth.to_string(),
        }
    }

    pub fn meter(self, m: &EngineModel, p: &PadParams) -> f64 {
        let n127 = |v: f64| v / 127.0;
        match self {
            Start => p.start,
            End => p.end,
            Loop => {
                if p.loop_lock {
                    p.start
                } else {
                    p.loop_point
                }
            }
            ZoomStart | ZoomEnd | ZoomLoop => m.ui.sample.zoom[self.zoom().unwrap_or(0)] / 100.0,
            Volume => db_meter(p.volume_db),
            KitVolume => db_meter(m.session.project.kit_volume_db),
            Pan => (p.pan + 50.0) / 100.0,
            AmpAttack => n127(p.amp_attack),
            AmpDecay => n127(p.amp_decay),
            VelSens => n127(p.vel_sens),
            Cutoff => n127(p.cutoff),
            Reso => n127(p.reso),
            FenvAttack => n127(p.fenv_attack),
            FenvDecay => n127(p.fenv_decay),
            FenvDepth => n127(p.fenv_depth),
            AmpDecayFrom => f64::from(p.amp_decay_from == DecayFrom::End),
            FenvDecayFrom => f64::from(p.fenv_decay_from == DecayFrom::End),
            Semi => (p.semi + 24.0) / 48.0,
            Fine => (p.fine + 90.0) / 180.0,
            Warp => warp_index(p.warp) as f64 / (WARP_STEPS - 1) as f64,
            Beats => (p.beats.max(1.0) - 1.0) / 127.0,
            Poly => f64::from(!p.mono),
            MuteGroup => p.mute_group as f64 / 16.0,
            PadLink => p.pad_link as f64 / 16.0,
            Offset => p.offset,
            FilterType => {
                FilterType::ALL
                    .iter()
                    .position(|t| *t == p.filter_type)
                    .unwrap_or(0) as f64
                    / 7.0
            }
        }
    }

    /// One step of a trim point: a hundredth of what is on screen, at least one frame.
    fn trim_step(m: &EngineModel) -> f64 {
        let frames = m.sel_frames().max(1) as f64;
        let (a, b) = super::sample::view_range(m, 0.5);
        (1.0 / frames).max((b - a) / 100.0)
    }

    pub fn step(self, m: &mut EngineModel, dir: i32) {
        if let Some(z) = self.zoom() {
            let zoom = &mut m.ui.sample.zoom[z];
            *zoom = (*zoom + dir as f64 * 2.0).clamp(0.0, 100.0);
            m.ui.sample.focus = z;
            return;
        }
        if self == KitVolume {
            let db = step_db(m.session.project.kit_volume_db, dir);
            m.set_kit_volume(db);
            return;
        }
        let d = dir as f64;
        let trim = match self {
            Start | End | Loop => P::trim_step(m) * d,
            _ => 0.0,
        };
        let sel = m.sel;
        if matches!(self, Start | End | Loop) {
            m.ui.sample.focus = match self {
                Start => 0,
                End => 1,
                _ => 2,
            };
        }
        m.edit_pad(sel, |p| match self {
            Start => set_start(p, p.start + trim),
            End => p.end = (p.end + trim).clamp(p.start + GAP, 1.0),
            Loop => set_loop(p, if p.loop_lock { p.start } else { p.loop_point } + trim),
            Volume => p.volume_db = step_db(p.volume_db, dir),
            Pan => p.pan = int(p.pan, dir, -50.0, 50.0),
            AmpAttack => p.amp_attack = int(p.amp_attack, dir, 0.0, 127.0),
            AmpDecay => p.amp_decay = int(p.amp_decay, dir, 0.0, 127.0),
            VelSens => p.vel_sens = int(p.vel_sens, dir, 0.0, 127.0),
            Cutoff => p.cutoff = int(p.cutoff, dir, 0.0, 127.0),
            Reso => p.reso = int(p.reso, dir, 0.0, 127.0),
            FenvAttack => p.fenv_attack = int(p.fenv_attack, dir, 0.0, 127.0),
            FenvDecay => p.fenv_decay = int(p.fenv_decay, dir, 0.0, 127.0),
            FenvDepth => p.fenv_depth = int(p.fenv_depth, dir, 0.0, 127.0),
            AmpDecayFrom => {
                p.amp_decay_from = if dir > 0 {
                    DecayFrom::End
                } else {
                    DecayFrom::Start
                }
            }
            FenvDecayFrom => {
                p.fenv_decay_from = if dir > 0 {
                    DecayFrom::End
                } else {
                    DecayFrom::Start
                }
            }
            Semi if !self.off(p) => p.semi = int(p.semi, dir, -24.0, 24.0),
            Fine if !self.off(p) => p.fine = int(p.fine, dir, -90.0, 90.0),
            Warp => {
                p.warp = warp_at(
                    (warp_index(p.warp) as i32 + dir.signum()).clamp(0, WARP_STEPS as i32 - 1)
                        as usize,
                )
            }
            Beats => p.beats = step_list(p.beats, beats_list(), dir),
            Poly => p.mono = dir < 0,
            MuteGroup => p.mute_group = (p.mute_group as i32 + dir).clamp(0, 16) as u8,
            PadLink => p.pad_link = (p.pad_link as i32 + dir).clamp(0, 16) as u8,
            Offset => p.offset = ((p.offset * 100.0).round() + d).clamp(0.0, 100.0) / 100.0,
            FilterType => {
                let at = FilterType::ALL
                    .iter()
                    .position(|t| *t == p.filter_type)
                    .unwrap_or(0) as i32;
                p.filter_type = FilterType::ALL[(at + dir.signum()).clamp(0, 7) as usize];
            }
            _ => {}
        });
    }

    /// From a 0..1 drag; false for stepped choices.
    pub fn set(self, m: &mut EngineModel, v: f64) -> bool {
        let v = v.clamp(0.0, 1.0);
        if let Some(z) = self.zoom() {
            m.ui.sample.zoom[z] = (v * 50.0).round() * 2.0;
            return true;
        }
        if self == KitVolume {
            m.set_kit_volume(db_from_meter(v));
            return true;
        }
        let r127 = (v * 127.0).round();
        let sel = m.sel;
        let mut ok = true;
        m.edit_pad(sel, |p| match self {
            Start => set_start(p, v),
            End => p.end = v.clamp(p.start + GAP, 1.0),
            Loop => set_loop(p, v),
            Volume => p.volume_db = db_from_meter(v),
            Pan => p.pan = (v * 100.0).round() - 50.0,
            AmpAttack => p.amp_attack = r127,
            AmpDecay => p.amp_decay = r127,
            VelSens => p.vel_sens = r127,
            Cutoff => p.cutoff = r127,
            Reso => p.reso = r127,
            FenvAttack => p.fenv_attack = r127,
            FenvDecay => p.fenv_decay = r127,
            FenvDepth => p.fenv_depth = r127,
            Semi if !self.off(p) => p.semi = (v * 48.0).round() - 24.0,
            Fine if !self.off(p) => p.fine = (v * 180.0).round() - 90.0,
            Offset => p.offset = (v * 100.0).round() / 100.0,
            _ => ok = false,
        });
        ok
    }

    pub fn knob(self, m: &EngineModel) -> Knob {
        let p = m.pad(m.sel);
        Knob::new(self.label(p), self.display(m, p), self.meter(m, p))
    }
}

fn set_start(p: &mut PadParams, v: f64) {
    p.start = v.clamp(0.0, (p.end - GAP).max(0.0));
    if p.loop_lock {
        p.loop_point = p.start;
    }
}

fn set_loop(p: &mut PadParams, v: f64) {
    let v = v.clamp(0.0, (p.end - GAP).max(0.0));
    if p.loop_lock {
        p.start = v;
        p.loop_point = v;
    } else {
        p.loop_point = v;
    }
}

/// The pad parameters that changed and are recorded as automation while recording.
pub fn automation(before: &PadParams, after: &PadParams) -> Vec<(AutoParam, f64)> {
    let pairs = [
        (AutoParam::Volume, before.volume_db, after.volume_db),
        (AutoParam::Pan, before.pan, after.pan),
        (AutoParam::Semi, before.semi, after.semi),
        (AutoParam::Fine, before.fine, after.fine),
        (AutoParam::AmpAttack, before.amp_attack, after.amp_attack),
        (AutoParam::AmpDecay, before.amp_decay, after.amp_decay),
        (AutoParam::FenvAttack, before.fenv_attack, after.fenv_attack),
        (AutoParam::FenvDecay, before.fenv_decay, after.fenv_decay),
        (AutoParam::FenvDepth, before.fenv_depth, after.fenv_depth),
        (AutoParam::VelSens, before.vel_sens, after.vel_sens),
        (AutoParam::Offset, before.offset, after.offset),
        (AutoParam::Cutoff, before.cutoff, after.cutoff),
        (
            AutoParam::Mute,
            f64::from(u8::from(before.mute)),
            f64::from(u8::from(after.mute)),
        ),
    ];
    pairs
        .into_iter()
        .filter(|(_, a, b)| a != b && b.is_finite())
        .map(|(p, _, b)| (p, b))
        .collect()
}

impl EngineModel {
    pub(super) fn set_kit_volume(&mut self, db: f64) {
        self.session.project.kit_volume_db = db;
        self.kit.volume_db = db;
        self.session.dirty = true;
        self.send([mpc_audio::Command::KitVolume(db)]);
    }

    /// Frames of the selected pad's sample, 0 when it has none.
    pub(super) fn sel_frames(&self) -> usize {
        self.kit.pads[self.sel]
            .sample
            .and_then(|i| self.kit.samples.get(i))
            .map_or(0, |s| s.frames())
    }
}
