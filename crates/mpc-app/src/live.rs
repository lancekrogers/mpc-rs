//! Keeps the running engine in step with the app's kit and project: new or edited samples and
//! pads, chop points, Full Level and 16 Levels are sent when they change. Samples and stretch
//! renders are built here, off the audio thread, and swapped in by it.

use std::sync::Arc;

use mpc_audio::Command;
use mpc_core::levels::{self, SixteenLevels};
use mpc_core::pad::{Warp, WarpMode};
use mpc_core::player::project_tempos;
use mpc_core::project::Project;
use mpc_core::{Kit, KitChange, PadParams, Sample, WarpSet};

pub struct Live {
    samples: Vec<Arc<Sample>>,
    pads: Vec<PadParams>,
    levels: (bool, SixteenLevels),
    points: Vec<Vec<f64>>,
}

impl Live {
    /// What the engine was built with.
    pub fn new(kit: &Kit, project: &Project) -> Self {
        Self {
            samples: kit.samples.clone(),
            pads: kit.pads.clone(),
            levels: levels::from_project(project),
            points: points(project),
        }
    }

    /// Commands for whatever changed since the last call.
    pub fn changes(&mut self, kit: &Kit, project: &Project) -> Vec<Command> {
        let mut out = Vec::new();
        if let Some(c) = self.kit_change(kit, project) {
            out.push(Command::Kit(Box::new(c)));
        }
        let now = levels::from_project(project);
        if now != self.levels {
            self.levels = now;
            out.push(Command::Levels {
                full: now.0,
                sixteen: now.1,
            });
        }
        for (i, pad) in project.pads.iter().enumerate() {
            let p = &pad.chop.points;
            match self.points.get_mut(i) {
                Some(sent) if sent == p => {}
                Some(sent) => {
                    sent.clone_from(p);
                    out.push(Command::slices(i, p));
                }
                None => {
                    self.points.push(p.clone());
                    out.push(Command::slices(i, p));
                }
            }
        }
        out
    }
}

impl Live {
    fn kit_change(&mut self, kit: &Kit, project: &Project) -> Option<KitChange> {
        let samples_changed = kit.samples.len() != self.samples.len()
            || kit
                .samples
                .iter()
                .zip(&self.samples)
                .any(|(a, b)| !Arc::ptr_eq(a, b));
        let pads: Vec<(usize, PadParams)> = kit
            .pads
            .iter()
            .enumerate()
            .filter(|(i, p)| self.pads.get(*i) != Some(*p))
            .map(|(i, p)| (i, p.clone()))
            .collect();
        if !samples_changed && pads.is_empty() {
            return None;
        }
        let stretched = |p: &PadParams| {
            p.sample.is_some() && p.warp != Warp::Off && p.warp_mode == WarpMode::Stretch
        };
        let rebuild = kit.pads.iter().any(stretched) || self.pads.iter().any(stretched);
        self.samples.clone_from(&kit.samples);
        self.pads.clone_from(&kit.pads);
        Some(KitChange {
            samples: kit.samples.clone(),
            names: kit.sample_names.clone(),
            pads,
            warps: rebuild.then(|| Box::new(WarpSet::build(kit, &project_tempos(project)))),
        })
    }
}

fn points(project: &Project) -> Vec<Vec<f64>> {
    project.pads.iter().map(|p| p.chop.points.clone()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn sends_only_what_changed() {
        let mut p = Project::new("t");
        let mut kit = Kit::default();
        let mut live = Live::new(&kit, &p);
        assert!(live.changes(&kit, &p).is_empty());
        p.pads[5].chop.points = vec![0.0, 0.5];
        p.rest.insert("fullLevel".into(), json!(true));
        let cmds = live.changes(&kit, &p);
        assert!(matches!(
            cmds[..],
            [
                Command::Levels { full: true, .. },
                Command::Slices {
                    pad: 5,
                    count: 2,
                    ..
                }
            ]
        ));
        assert!(live.changes(&kit, &p).is_empty());

        mpc_core::take::place_on_kit(&mut kit, 3, Sample::mono(44_100, vec![0.5; 10]), "t");
        let cmds = live.changes(&kit, &p);
        let [Command::Kit(c)] = &cmds[..] else {
            panic!("{cmds:?}");
        };
        assert_eq!(c.samples.len(), 1);
        assert_eq!(c.pads.len(), 1);
        assert_eq!(c.pads[0].0, 3);
        assert!(c.warps.is_none(), "no stretched pads");
        assert!(live.changes(&kit, &p).is_empty());
    }
}
