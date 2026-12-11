//! Keeps the running engine in step with the project: chop points, Full Level and 16 Levels
//! are sent when they change.

use mpc_audio::Command;
use mpc_core::levels::{self, SixteenLevels};
use mpc_core::project::Project;

pub struct Live {
    levels: (bool, SixteenLevels),
    points: Vec<Vec<f64>>,
}

impl Live {
    /// What the engine was built with.
    pub fn new(project: &Project) -> Self {
        Self {
            levels: levels::from_project(project),
            points: points(project),
        }
    }

    /// Commands for whatever changed since the last call.
    pub fn changes(&mut self, project: &Project) -> Vec<Command> {
        let mut out = Vec::new();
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
        let mut live = Live::new(&p);
        assert!(live.changes(&p).is_empty());
        p.pads[5].chop.points = vec![0.0, 0.5];
        p.rest.insert("fullLevel".into(), json!(true));
        let cmds = live.changes(&p);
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
        assert!(live.changes(&p).is_empty());
    }
}
