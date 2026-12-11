//! Song list edits, as term-mpc's `seqedit.ts` does them. A song is the project's `song`
//! field: sequence indices played in order. A repeat is the same index entered again.

use crate::project::{MAX_SEQUENCE_BARS, Project, Sequence};
use crate::timing::ticks_per_bar;

/// INSERT: `seq` goes after the highlighted entry (first if the song is empty). Returns the
/// new list and the entry to highlight, the one inserted.
pub fn song_insert(song: &[usize], cursor: usize, seq: usize) -> (Vec<usize>, usize) {
    let at = if song.is_empty() {
        0
    } else {
        cursor.saturating_add(1).min(song.len())
    };
    let mut next = song.to_vec();
    next.insert(at, seq);
    (next, at)
}

/// REMOVE: the highlighted entry goes; the highlight stays in range.
pub fn song_remove(song: &[usize], cursor: usize) -> (Vec<usize>, usize) {
    if song.is_empty() {
        return (Vec::new(), 0);
    }
    let mut next = song.to_vec();
    next.remove(cursor.min(song.len() - 1));
    let cursor = cursor.min(next.len().saturating_sub(1));
    (next, cursor)
}

/// No events and no automation.
pub fn is_empty_sequence(seq: &Sequence) -> bool {
    seq.events.is_empty() && seq.automation.is_empty()
}

/// The first empty sequence slot that is not `after` and not in `skip`.
pub fn next_free_sequence(
    project: &Project,
    after: Option<usize>,
    skip: &[usize],
) -> Option<usize> {
    (0..project.sequences.len()).find(|&i| {
        Some(i) != after && !skip.contains(&i) && is_empty_sequence(&project.sequences[i])
    })
}

/// Bars the song plays, counting each entry.
pub fn song_bars(project: &Project) -> u64 {
    project
        .song
        .iter()
        .map(|&s| project.sequences.get(s).map_or(0, |q| q.bars as u64))
        .sum()
}

/// Song to sequence: the song's sequences one after another in the next free slot, at the
/// first entry's tempo. Over 128 bars its length cannot be edited. `None` when the song is
/// empty or no slot is free. Returns the new project and the slot.
pub fn song_to_sequence(project: &Project) -> Option<(Project, usize)> {
    let first = *project.song.first()?;
    let index = next_free_sequence(project, None, &project.song)?;
    let tpb = ticks_per_bar(project.time_sig);
    let mut out = Sequence {
        bars: 0,
        bpm: project.sequences.get(first).map_or(project.bpm, |s| s.bpm),
        ..Sequence::default()
    };
    for &s in &project.song {
        let Some(seq) = project.sequences.get(s) else {
            continue;
        };
        let offset = out.bars * tpb;
        let len = seq.bars * tpb;
        for e in seq.events.iter().filter(|e| e.tick < len) {
            let mut e = e.clone();
            e.tick += offset;
            out.events.push(e);
        }
        for a in seq.automation.iter().filter(|a| a.tick < len) {
            let mut a = a.clone();
            a.tick += offset;
            out.automation.push(a);
        }
        out.bars += seq.bars;
    }
    out.bars = out.bars.clamp(1, MAX_SEQUENCE_BARS);
    out.events.sort_by_key(|e| e.tick);
    out.automation.sort_by_key(|a| a.tick);
    let mut p = project.clone();
    p.sequences[index] = out;
    Some((p, index))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn insert_goes_after_the_highlight_and_remove_keeps_it_in_range() {
        assert_eq!(song_insert(&[], 5, 3), (vec![3], 0));
        assert_eq!(song_insert(&[1, 2], 0, 7), (vec![1, 7, 2], 1));
        assert_eq!(song_insert(&[1, 2], 9, 7), (vec![1, 2, 7], 2));
        assert_eq!(song_remove(&[], 2), (vec![], 0));
        assert_eq!(song_remove(&[1, 2, 3], 2), (vec![1, 2], 1));
        assert_eq!(song_remove(&[1, 2, 3], 9), (vec![1, 2], 1));
        assert_eq!(song_remove(&[4], 0), (vec![], 0));
    }

    #[test]
    fn song_to_sequence_needs_a_song_and_a_free_slot() {
        let mut p = Project::new("t");
        assert!(song_to_sequence(&p).is_none());
        p.song = vec![0];
        for s in &mut p.sequences {
            s.insert(crate::project::NoteEvent::new(0, 0, 100, 240));
        }
        assert!(song_to_sequence(&p).is_none());
    }
}
