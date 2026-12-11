//! Song playback: the song list's sequences in order, each switched in at the end of the one
//! before it, as term-mpc's sequencer does it.

use super::{Host, Seq};
use crate::project::SEQUENCE_COUNT;

pub(super) fn valid(song: &[usize]) -> Vec<usize> {
    song.iter()
        .copied()
        .filter(|&s| s < SEQUENCE_COUNT)
        .collect()
}

impl Seq {
    /// The song list as the sequencer plays it.
    pub fn song(&self) -> &[usize] {
        &self.song
    }

    /// The entry playing, while a song plays.
    pub fn song_pos(&self) -> Option<usize> {
        self.song_pos
    }

    /// A new song list (entries past the last sequence are dropped). A playing entry past
    /// its end moves to the last entry; an empty list leaves song playback and the sequence
    /// playing loops. Returns the old list, to be dropped outside the callback.
    pub fn set_song(&mut self, mut song: Vec<usize>) -> Vec<usize> {
        song.retain(|&s| s < SEQUENCE_COUNT);
        std::mem::swap(&mut self.song, &mut song);
        if self.song_pos.is_some_and(|p| p >= self.song.len()) {
            self.song_pos = self.song.len().checked_sub(1);
        }
        song
    }

    /// PLAY in Song: the song from entry `from` (clamped to the last). `once` stops after the
    /// last entry; otherwise the song starts over. Nothing happens when the song is empty.
    pub fn play_song(&mut self, from: usize, once: bool, host: &mut Host) {
        let Some(last) = self.song.len().checked_sub(1) else {
            return;
        };
        let pos = from.min(last);
        self.song_pos = Some(pos);
        self.once = once;
        self.queued = None;
        self.select_with(self.song[pos], true, host);
        self.start(0.0, host);
    }

    /// At the end of a sequence while a song plays: queues the next entry. True when a song
    /// played `once` has ended.
    pub(super) fn song_step(&mut self) -> bool {
        let Some(pos) = self.song_pos else {
            return false;
        };
        if self.song.is_empty() {
            return false;
        }
        let mut next = pos + 1;
        if next >= self.song.len() {
            if self.once {
                return true;
            }
            next = 0;
        }
        self.song_pos = Some(next);
        self.queued = Some(self.song[next]);
        false
    }
}
