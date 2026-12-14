//! The lessons, as data: each step is one plain sentence, the controls it outlines, the test
//! that says the user did it, and what just happened. A new lesson is one more table here.

use mpc_core::project::ChopType;

use super::super::screen::ScreenId as S;
use super::check::Check;
use crate::panel::model::ControlId;

pub type Done = fn(&Check) -> bool;

/// Which runs of a lesson a step belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Needs {
    Any,
    /// An input device could be opened.
    Input,
    /// No input device: the step works with a sound that comes with the app.
    NoInput,
}

pub struct Step {
    pub say: &'static str,
    pub controls: &'static [ControlId],
    pub done: Done,
    pub then: &'static str,
    pub needs: Needs,
}

/// What the practice project holds when a lesson starts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Setup {
    /// The bundled kit's four sequences, and more sounds on bank B.
    Demo,
    /// Every sequence empty and one bar long.
    Blank,
    /// Sequence 1 has late kicks and busy hi-hats.
    Messy,
    /// PAD 13 empty, for a sound of the user's own.
    Take,
    /// A short melody on PAD 13.
    Riff,
    /// The demo with a song of sequences 1 and 2.
    Song,
}

pub struct Lesson {
    /// Its key in the saved progress.
    pub id: &'static str,
    pub name: &'static str,
    pub setup: Setup,
    pub steps: &'static [Step],
    /// What the lesson taught, shown when it is done.
    pub end: &'static str,
}

pub(super) const fn s(
    say: &'static str,
    controls: &'static [ControlId],
    done: Done,
    then: &'static str,
) -> Step {
    Step {
        say,
        controls,
        done,
        then,
        needs: Needs::Any,
    }
}

const fn only(needs: Needs, step: Step) -> Step {
    Step { needs, ..step }
}

pub(super) const FOUR: &[ControlId] = &["pad1", "pad2", "pad3", "pad4"];
const ALL_PADS: &[ControlId] = &[
    "pad1", "pad2", "pad3", "pad4", "pad5", "pad6", "pad7", "pad8", "pad9", "pad10", "pad11",
    "pad12", "pad13", "pad14", "pad15", "pad16",
];

const PADS: Lesson = Lesson {
    id: "pads",
    name: "Play the pads and switch banks",
    setup: Setup::Demo,
    steps: &[
        s(
            "Tap PAD 1: each pad plays the sound that is on it.",
            &["pad1"],
            |c| c.hit(0),
            "That was a kick drum. The pad lights while it plays.",
        ),
        s(
            "Tap PAD 2, PAD 3 and PAD 4: each one holds a different drum.",
            &["pad2", "pad3", "pad4"],
            |c| c.hit(1) && c.hit(2) && c.hit(3),
            "Snare, hi-hat and clap: the first four pads are a small drum kit.",
        ),
        s(
            "Press PLAY to hear the beat saved in this practice project.",
            &["play"],
            |c| c.playing(),
            "That is sequence 1 (SEQ 1): a loop of pad hits, playing over and over.",
        ),
        s(
            "Tap any pads along with it. The loop keeps going while you play.",
            ALL_PADS,
            |c| c.hits.len() >= 3,
            "What you tap plays on top of the loop. Nothing is recorded yet.",
        ),
        s(
            "Press STOP to stop the loop.",
            &["stop"],
            |c| !c.playing(),
            "Stopped.",
        ),
        s(
            "Press PAD BANK: the same 16 pads now play another set of sounds (bank B).",
            &["padbank"],
            |c| c.m.bank == 1,
            "The big letter at the top left says B. There are eight banks, A to H.",
        ),
        s(
            "Tap PAD 1 to PAD 4 to hear bank B.",
            FOUR,
            |c| c.hit_of(16..32) >= 1,
            "Other sounds, same pads.",
        ),
        s(
            "Press SHIFT, then PAD BANK: after SHIFT a control does its red name, here PREV BANK.",
            &["shift", "padbank"],
            |c| c.m.bank == 0,
            "Back on bank A. Every red name under a control works this way, after SHIFT.",
        ),
    ],
    end: "You played pads, played along with a loop and moved between banks A and B.",
};

const FIRST_BEAT: Lesson = Lesson {
    id: "first-beat",
    name: "Record a first beat",
    setup: Setup::Blank,
    steps: &[
        s(
            "Press SEQ to open the sequence page (Sequence Mode): a sequence is a loop you record.",
            &["seq"],
            |c| c.on(S::Seq),
            "Sequence 1 is empty and one bar long.",
        ),
        s(
            "Turn K1 to the right to make the loop 2 bars long (LENGTH).",
            &["k1"],
            |c| c.bars().0 > c.bars().1,
            "A longer loop gives you more room before it repeats.",
        ),
        s(
            "Press SEQ REC. It flashes: recording is ready (armed) but has not started.",
            &["seqrecord"],
            |c| c.armed(),
            "Ready. Nothing is recorded until the loop runs.",
        ),
        s(
            "Press PLAY. Recording starts and the loop goes round; every tap is kept.",
            &["play"],
            |c| c.recording(),
            "Recording: the badge at the top left says RECORDING.",
        ),
        s(
            "Tap PAD 1 and PAD 2 in a rhythm, a few times each.",
            &["pad1", "pad2"],
            |c| c.hits_recorded() >= 4,
            "Each tap went into the loop at the moment you played it.",
        ),
        s(
            "Press SEQ REC again: recording stops and the loop keeps playing, so you can listen.",
            &["seqrecord"],
            |c| c.playing() && !c.recording(),
            "Listen: that is your beat.",
        ),
        s(
            "Press STOP.",
            &["stop"],
            |c| !c.playing(),
            "Your beat is kept in sequence 1, and the project saves by itself.",
        ),
    ],
    end: "You armed recording with SEQ REC, recorded with PLAY and stopped with SEQ REC and STOP.",
};

const FIX_IT: Lesson = Lesson {
    id: "fix-it",
    name: "Fix a beat: undo, erase, timing",
    setup: Setup::Messy,
    steps: &[
        s(
            "Press PLAY: in this beat the kicks come late and the hi-hats are too busy.",
            &["play"],
            |c| c.playing(),
            "Listen for the kick on PAD 1 dragging behind the beat.",
        ),
        s(
            "Press SEQ REC to record over the beat while it plays (overdub).",
            &["seqrecord"],
            |c| c.recording(),
            "Recording on top of what is there.",
        ),
        s(
            "Tap PAD 4 a few times: these claps will be the mistake.",
            &["pad4"],
            |c| c.hits.iter().filter(|h| h.pad == 3 && h.recording).count() >= 2,
            "Claps recorded.",
        ),
        s(
            "Press SEQ REC to stop recording; the beat keeps playing.",
            &["seqrecord"],
            |c| !c.recording() && c.events(3).0 > 0,
            "Hear the claps? Now take them back.",
        ),
        s(
            "Press SHIFT, then − (UNDO). The line at the bottom names what was undone.",
            &["shift", "minus"],
            |c| c.events(3).0 < c.events(3).1,
            "Undo takes back one change at a time and says which. SHIFT then + (REDO) brings it back.",
        ),
        s(
            "Tap ERASE, then hold PAD 3 for a whole loop: its hi-hats go as the beat passes.",
            &["erase", "pad3"],
            |c| c.events(2).0 == 0,
            "Only PAD 3's hits are gone; the rest of the beat stays.",
        ),
        s(
            "Press SHIFT, then PAD 14 (TIME CORRECT): it moves hits onto the beat's grid.",
            &["shift", "pad14"],
            |c| c.on(S::TimeCorrect),
            "Time Correct is open: it lines hits up to the nearest step (quantize).",
        ),
        s(
            "Press B2 (ALL) to correct every pad.",
            &["b2"],
            |c| c.m.ui.seq.tc_all,
            "All pads are picked.",
        ),
        s(
            "Press B3 (DO IT) and listen: the kicks land on the beat now.",
            &["b3"],
            |c| {
                let e = &c.m.session.project.sequences[0].events;
                e.iter().any(|e| e.pad == 0)
                    && e.iter()
                        .filter(|e| e.pad == 0)
                        .all(|e| e.tick % (mpc_core::timing::PPQ / 4) == 0)
            },
            "Every hit moved to the nearest step. SHIFT then − would undo this too.",
        ),
        s("Press STOP.", &["stop"], |c| !c.playing(), "Fixed."),
    ],
    end: "You undid a recording by name, erased one pad's hits and lined the timing up.",
};

const SAMPLING: Lesson = Lesson {
    id: "sampling",
    name: "Record a sound onto a pad",
    setup: Setup::Take,
    steps: &[
        only(
            Needs::Input,
            s(
                "Press SAMPLE REC: this page records sound from your input (a microphone or line in).",
                &["samplerecord"],
                |c| c.on(S::Record),
                "The meter at the right shows what the input hears.",
            ),
        ),
        only(
            Needs::Input,
            s(
                "Tap PAD 13 to record onto it, then make a sound: clap, sing or tap the microphone.",
                &["pad13"],
                |c| {
                    c.hit(12)
                        && super::super::record::state(c.m) == mpc_core::record::RecState::Recording
                        || c.sample_changed(12)
                },
                "Recording: the waveform draws as the sound comes in.",
            ),
        ),
        only(
            Needs::Input,
            s(
                "Tap PAD 13 again to stop. Your sound (the take) goes onto the pad.",
                &["pad13", "samplerecord"],
                |c| c.sample_changed(12),
                "Your sound is on PAD 13 now.",
            ),
        ),
        only(
            Needs::NoInput,
            s(
                "No input could be used, so this lesson uses a sound that comes with the app. Tap PAD 13.",
                &["pad13"],
                |c| c.m.sel == 12,
                "PAD 13 is chosen. It is empty, so it made no sound.",
            ),
        ),
        only(
            Needs::NoInput,
            s(
                "Press SAMPLE SEL (sample select): the sound files you can put on the chosen pad.",
                &["sampleselect"],
                |c| c.on(S::Browser),
                "These are the sound files in this project.",
            ),
        ),
        only(
            Needs::NoInput,
            s(
                "Turn the ENCODER, or tap a row, to pick a sound. Each one plays as you land on it.",
                &["encoder", "display"],
                |c| c.used("encoder") || c.used("display"),
                "You hear each sound before you choose it (preview).",
            ),
        ),
        only(
            Needs::NoInput,
            s(
                "Push the ENCODER, or tap the row again (LOAD on the big list), to put that sound on PAD 13.",
                &["encoder", "display"],
                |c| c.sample_changed(12),
                "The sound is on PAD 13.",
            ),
        ),
        s(
            "Press SAMPLE, then tap PAD 13 to hear it.",
            &["sample", "pad13"],
            |c| c.on(S::Sample) && c.hit(12),
            "That sound now plays from a pad, like any drum in the kit.",
        ),
    ],
    end: "You put a sound of your own on a pad. The next lesson trims and chops one.",
};

const TRIM_CHOP: Lesson = Lesson {
    id: "trim-chop",
    name: "Trim and chop a sample",
    setup: Setup::Riff,
    steps: &[
        s(
            "Tap PAD 13: it holds a short melody. The screen draws its sound (waveform).",
            &["pad13"],
            |c| c.hit(12) && c.m.sel == 12,
            "The waveform runs from the start of the sound to its end.",
        ),
        s(
            "Turn K1 (START) to the right: playback starts later in the sound.",
            &["k1"],
            |c| c.pad(12).0.start > c.pad(12).1.start,
            "The start marker moved; the part before it no longer plays.",
        ),
        s(
            "Turn K2 (END) to the left: playback ends sooner.",
            &["k2"],
            |c| c.pad(12).0.end < c.pad(12).1.end,
            "The end marker moved too.",
        ),
        s(
            "Tap PAD 13 to hear the trimmed sound.",
            &["pad13"],
            |c| c.hit(12),
            "Only the part between START and END plays. The file itself is untouched.",
        ),
        s(
            "Press CHOP: it cuts the sound into slices that play from the pads.",
            &["chop"],
            |c| c.on(S::Chop),
            "Chop is open on PAD 13's sound.",
        ),
        s(
            "Turn K3 until it says REGIONS 8: eight equal slices.",
            &["k3"],
            |c| {
                matches!(
                    c.chop(12),
                    ChopType::Regions4 | ChopType::Regions8 | ChopType::Regions16
                )
            },
            "Each slice now plays from a pad of its own.",
        ),
        s(
            "Tap PAD 1 to PAD 4: each plays one slice of the melody.",
            FOUR,
            |c| c.hit_of(0..4) >= 3,
            "One sound became several you can play in any order.",
        ),
        s(
            "Press SAMPLE to go back to the sample page.",
            &["sample"],
            |c| c.on(S::Sample),
            "Back on the sample page; the slices are kept.",
        ),
    ],
    end: "You trimmed a sound with START and END and chopped it into slices.",
};

pub use super::lessons_more::{EFFECTS, PAD_SETTINGS, SAVE_EXPORT, SONG};

pub static LESSONS: [&Lesson; 9] = [
    &PADS,
    &FIRST_BEAT,
    &FIX_IT,
    &SAMPLING,
    &TRIM_CHOP,
    &PAD_SETTINGS,
    &EFFECTS,
    &SONG,
    &SAVE_EXPORT,
];
