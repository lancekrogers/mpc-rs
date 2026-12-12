//! Sequence edits and the undo history, as term-mpc's `seqedit.ts` does them.

use crate::params::js_round;
use crate::project::{Project, Sequence};
use crate::timing::Division;

fn md(v: f64, n: f64) -> f64 {
    ((v % n) + n) % n
}

/// Time Correct: the chosen pads' events (all with `None`) snap to the nearest Q, every
/// second division moves by Swing (50-75 %), then all move by `shift` ticks, wrapping inside
/// the sequence. Events past its end stay where they are.
pub fn time_correct(
    seq: &Sequence,
    pads: Option<&[u8]>,
    q: Division,
    shift: f64,
    swing: f64,
    time_sig: [u32; 2],
) -> Sequence {
    let len = seq.bars as f64 * crate::timing::ticks_per_bar(time_sig) as f64;
    let grid = q.ticks() as f64;
    let swing_ticks = if q.triplet() {
        0.0
    } else {
        js_round(((swing.clamp(50.0, 75.0) - 50.0) / 50.0) * grid)
    };
    let mut out = seq.clone();
    for e in &mut out.events {
        if e.tick as f64 >= len || pads.is_some_and(|p| !p.contains(&e.pad)) {
            continue;
        }
        let k = js_round(e.tick as f64 / grid);
        let odd = md(k, 2.0) == 1.0;
        let t = k * grid + if odd { swing_ticks } else { 0.0 } + js_round(shift);
        e.tick = md(t, len) as u32;
    }
    out.events.sort_by_key(|e| e.tick);
    out.automation.sort_by_key(|a| a.tick);
    out
}

/// ERASE + pad: every event of the pad.
pub fn erase_pad(seq: &Sequence, pad: u8) -> Sequence {
    let mut out = seq.clone();
    out.events.retain(|e| e.pad != pad);
    out
}

/// Undo and redo of whole projects, 64 steps, each named for the edit that followed it. Chop
/// settings are not undone (they keep their current state), as in term-mpc.
#[derive(Debug, Default)]
pub struct History {
    undo: Vec<(Project, String)>,
    redo: Vec<(Project, String)>,
}

const LIMIT: usize = 64;

/// A project brought back by undo or redo: the edit's name and its place among the
/// `of` edits held, counted from the oldest (1-based).
#[derive(Debug, Clone, PartialEq)]
pub struct Restored {
    pub project: Project,
    pub name: String,
    pub at: usize,
    pub of: usize,
}

impl History {
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// Call before an undoable edit, with the project as it is before the edit and the edit's
    /// name.
    pub fn push(&mut self, project: &Project, name: impl Into<String>) {
        self.undo.push((project.clone(), name.into()));
        if self.undo.len() > LIMIT {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    /// The edit an undo would take back, and its number.
    pub fn next_undo(&self) -> Option<(&str, usize)> {
        self.undo.last().map(|(_, n)| (n.as_str(), self.undo.len()))
    }

    /// The edit a redo would bring back, and its number.
    pub fn next_redo(&self) -> Option<(&str, usize)> {
        self.redo
            .last()
            .map(|(_, n)| (n.as_str(), self.undo.len() + 1))
    }

    /// Edits held, undone ones included.
    pub fn len(&self) -> usize {
        self.undo.len() + self.redo.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The project to show after undo, or None when there is nothing to undo.
    pub fn undo(&mut self, current: &Project) -> Option<Restored> {
        let (prev, name) = self.undo.pop()?;
        let at = self.undo.len() + 1;
        self.redo.push((current.clone(), name.clone()));
        Some(Restored {
            project: keep_chops(prev, current),
            name,
            at,
            of: self.len(),
        })
    }

    pub fn redo(&mut self, current: &Project) -> Option<Restored> {
        let (next, name) = self.redo.pop()?;
        self.undo.push((current.clone(), name.clone()));
        Some(Restored {
            project: keep_chops(next, current),
            name,
            at: self.undo.len(),
            of: self.len(),
        })
    }

    pub fn clear(&mut self) {
        self.undo.clear();
        self.redo.clear();
    }
}

/// Chops are not undoable, and neither is where the files are: the library (id to path) stays
/// as it is now, so an undo never points a pad at a path a move or delete has left. A pad
/// whose sample the step changes (a copy, an erase, a load) gets its chop back with it.
fn keep_chops(mut restored: Project, current: &Project) -> Project {
    for (pad, now) in restored.pads.iter_mut().zip(&current.pads) {
        if pad.sample == now.sample {
            pad.chop = now.chop.clone();
        }
    }
    restored.library = current.library.clone();
    restored
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::NoteEvent;

    #[test]
    fn undo_and_redo_walk_the_snapshots_and_keep_chops() {
        let mut h = History::default();
        let mut p = Project::new("a");
        h.push(&p, "add a note");
        p.sequences[0].insert(NoteEvent::new(0, 1, 100, 240));
        p.pads[0].chop.on = true;
        let back = h.undo(&p).unwrap();
        assert_eq!((back.name.as_str(), back.at, back.of), ("add a note", 1, 1));
        let back = back.project;
        assert!(back.sequences[0].events.is_empty());
        assert!(back.pads[0].chop.on, "chop is not undone");
        assert!(h.undo(&back).is_none());
        let again = h.redo(&back).unwrap();
        assert_eq!((again.at, again.of), (1, 1));
        assert_eq!(again.project.sequences[0].events.len(), 1);
        for _ in 0..70 {
            h.push(&p, "x");
        }
        assert_eq!(h.undo.len(), LIMIT);
        assert!(!h.can_redo());
    }

    #[test]
    fn each_step_keeps_its_name_and_number_and_a_new_edit_drops_the_redos() {
        let mut h = History::default();
        let p = Project::new("a");
        for name in ["one", "two", "three"] {
            h.push(&p, name);
        }
        assert_eq!(h.next_undo(), Some(("three", 3)));
        let r = h.undo(&p).unwrap();
        assert_eq!((r.name.as_str(), r.at, r.of), ("three", 3, 3));
        let r = h.undo(&p).unwrap();
        assert_eq!((r.name.as_str(), r.at, r.of), ("two", 2, 3));
        assert_eq!(h.next_redo(), Some(("two", 2)));
        let r = h.redo(&p).unwrap();
        assert_eq!((r.name.as_str(), r.at, r.of), ("two", 2, 3));
        h.push(&p, "four");
        assert!(!h.can_redo());
        assert_eq!((h.next_undo(), h.len()), (Some(("four", 3)), 3));
        for i in 0..70 {
            h.push(&p, format!("e{i}"));
        }
        assert_eq!(h.next_undo(), Some(("e69", LIMIT)));
        assert_eq!(h.undo(&p).unwrap().of, LIMIT);
    }
}
