//! What a step's test reads: the app as it is now, a snapshot from when the step began, and
//! the pads hit and controls used since.

use std::path::PathBuf;

use mpc_core::project::{ChopType, Project};
use mpc_core::{PAD_COUNT, PadParams};

use super::super::EngineModel;
use super::super::screen::ScreenId;
use crate::panel::model::ControlId;

/// The app when a step began.
pub struct Mark {
    pub project: Project,
    /// The kit's sample on every pad.
    pub samples: Vec<Option<usize>>,
    pub params: Vec<PadParams>,
    pub dir: Option<PathBuf>,
    pub exported: Option<PathBuf>,
    pub knob_params: Vec<f64>,
}

impl Mark {
    pub fn take(m: &EngineModel) -> Mark {
        Mark {
            project: m.session.project.clone(),
            samples: m.kit.pads.iter().map(|p| p.sample).collect(),
            params: m.kit.pads.clone(),
            dir: m.session.dir.clone(),
            exported: m.ui.song.exported.clone(),
            knob_params: m.session.fx.knob_fx.params.to_vec(),
        }
    }
}

/// A pad hit during the step: the pad (0..128) and whether a sequence was recording.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Hit {
    pub pad: usize,
    pub recording: bool,
}

pub struct Check<'a> {
    pub m: &'a EngineModel,
    pub mark: &'a Mark,
    pub hits: &'a [Hit],
    pub used: &'a [ControlId],
}

impl Check<'_> {
    pub fn playing(&self) -> bool {
        self.m.t().playing
    }

    pub fn recording(&self) -> bool {
        let t = self.m.t();
        t.recording && !t.count_in
    }

    pub fn armed(&self) -> bool {
        let t = self.m.t();
        t.armed && !t.recording && !t.playing
    }

    pub fn on(&self, s: ScreenId) -> bool {
        self.m.screen == s
    }

    pub fn hit(&self, pad: usize) -> bool {
        self.hits.iter().any(|h| h.pad == pad)
    }

    /// Different pads among `pads` hit.
    pub fn hit_of(&self, pads: std::ops::Range<usize>) -> usize {
        pads.filter(|&p| self.hit(p)).count()
    }

    pub fn hits_recorded(&self) -> usize {
        self.hits.iter().filter(|h| h.recording).count()
    }

    pub fn used(&self, id: &str) -> bool {
        self.used.contains(&id)
    }

    fn seq(&self) -> usize {
        super::super::seq::current(self.m)
    }

    /// Notes of `pad` in the current sequence, now and when the step began.
    pub fn events(&self, pad: u8) -> (usize, usize) {
        let count = |p: &Project| {
            p.sequences[self.seq()]
                .events
                .iter()
                .filter(|e| e.pad == pad)
                .count()
        };
        (count(&self.m.session.project), count(&self.mark.project))
    }

    pub fn bars(&self) -> (u32, u32) {
        let i = self.seq();
        (
            self.m.session.project.sequences[i].bars,
            self.mark.project.sequences[i].bars,
        )
    }

    /// A pad's parameters now and when the step began.
    pub fn pad(&self, pad: usize) -> (&PadParams, &PadParams) {
        let pad = pad.min(PAD_COUNT - 1);
        (&self.m.kit.pads[pad], &self.mark.params[pad])
    }

    pub fn sample_changed(&self, pad: usize) -> bool {
        let now = self.m.kit.pads[pad].sample;
        now.is_some() && now != self.mark.samples[pad]
    }

    pub fn chop(&self, pad: usize) -> ChopType {
        self.m.session.project.pads[pad].chop.kind
    }

    pub fn page(&self) -> &'static str {
        super::super::sample::page(self.m).name
    }

    pub fn held(&self, pad: usize) -> bool {
        self.m.held_pads.values().any(|(p, _)| *p == pad)
    }
}
