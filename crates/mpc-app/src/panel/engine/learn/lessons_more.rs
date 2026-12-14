//! The second half of the lessons: pad settings, effects, songs, and saving and exporting.

use super::super::screen::ScreenId as S;
use super::lessons::{Lesson, Setup, s};

pub const PAD_SETTINGS: Lesson = Lesson {
    id: "pad-settings",
    name: "Pad settings: tune, level, mute groups, hold",
    setup: Setup::Demo,
    steps: &[
        s(
            "Tap PAD 1 to choose it: the settings in this lesson change the chosen pad.",
            &["pad1"],
            |c| c.hit(0) && c.m.sel == 0,
            "PAD 1 is chosen; the screen's top line names it.",
        ),
        s(
            "Press B2 for the TUNE page (pitch).",
            &["b2"],
            |c| c.page() == "TUNE",
            "On this page K1 is SEMI: pitch in whole steps.",
        ),
        s(
            "Turn K1 (SEMI) a few steps, then tap PAD 1 to hear it.",
            &["k1", "pad1"],
            |c| c.pad(0).0.semi != c.pad(0).1.semi && c.hit(0),
            "The same drum, tuned higher or lower.",
        ),
        s(
            "Press B1 until the screen says MIX: how loud the pad is (level) and where (pan).",
            &["b1"],
            |c| c.page() == "MIX",
            "On this page K1 is VOLUME.",
        ),
        s(
            "Turn K1 (VOLUME) to make PAD 1 quieter or louder.",
            &["k1"],
            |c| c.pad(0).0.volume_db != c.pad(0).1.volume_db,
            "Each pad has a level of its own.",
        ),
        s(
            "Press B2 until the screen says PLAY: how the pad plays.",
            &["b2"],
            |c| c.page() == "PLAY",
            "On this page K2 is MUTE GRP (mute group).",
        ),
        s(
            "Turn K2 (MUTE GRP) to 1. Pads in one group cut each other off, like open and closed hi-hats.",
            &["k2"],
            |c| c.pad(0).0.mute_group != c.pad(0).1.mute_group,
            "PAD 1 is in a mute group now.",
        ),
        s(
            "Press SHIFT, then CHOP: its red name NOTE ON makes the pad play only while you hold it.",
            &["shift", "chop"],
            |c| c.pad(0).0.note_on != c.pad(0).1.note_on,
            "PAD 1 now plays only while held (NOTE ON). Without it a pad plays to its end (one shot).",
        ),
        s(
            "Hold PAD 1 for a moment, then let go: the sound stops when you let go.",
            &["pad1"],
            |c| c.hit(0) && !c.held(0),
            "One shot plays to the end; hold (NOTE ON) stops when you let go.",
        ),
    ],
    end: "You changed a pad's tune, level and mute group, and how it plays.",
};

pub const EFFECTS: Lesson = Lesson {
    id: "effects",
    name: "Effects: pad effects and the knob effect",
    setup: Setup::Demo,
    steps: &[
        s(
            "Press PLAY: effects change what is playing.",
            &["play"],
            |c| c.playing(),
            "The loop is playing.",
        ),
        s(
            "Press PAD FX: each pad is now an effect, named on the pad.",
            &["padfx"],
            |c| c.on(S::PadFx),
            "Sixteen effects, one on each pad.",
        ),
        s(
            "Hold PAD 3: its effect works only while you hold it.",
            &["pad3"],
            |c| c.hit(2) && !c.held(2),
            "Let go and it stops.",
        ),
        s(
            "Tap PAD 3, then press B1 (LATCH) to keep its effect on without holding.",
            &["pad3", "b1"],
            |c| c.m.ui.fx.latched.contains_key(&2),
            "Kept on (latched): PAD 3 is green.",
        ),
        s(
            "Press B1 again (UNLATCH) to let it go.",
            &["b1"],
            |c| c.m.ui.fx.latched.is_empty(),
            "Off again.",
        ),
        s(
            "Press SHIFT, then KNOB FX (FX SELECT): choose the knob effect and the pads it acts on.",
            &["shift", "knobfx"],
            |c| c.on(S::FxSelect),
            "The list chooses the effect; the pads choose what goes through it.",
        ),
        s(
            "Tap PAD 1 and PAD 2 so they light: those pads now go through the effect.",
            &["pad1", "pad2"],
            |c| c.m.session.fx.knob_fx.pads[0] && c.m.session.fx.knob_fx.pads[1],
            "Lit pads feed the knob effect.",
        ),
        s(
            "Press KNOB FX to turn the knob effect on.",
            &["knobfx"],
            |c| super::super::fx::knob_fx_on(c.m),
            "On: K1 to K3 now set the effect, whatever page is open.",
        ),
        s(
            "Turn K1 and listen to the kick and snare change.",
            &["k1"],
            |c| c.m.session.fx.knob_fx.params.to_vec() != c.mark.knob_params,
            "The knob effect stays on until you press KNOB FX again.",
        ),
        s(
            "Press KNOB FX to turn it off, then STOP.",
            &["knobfx", "stop"],
            |c| !super::super::fx::knob_fx_on(c.m) && !c.playing(),
            "Effects off, loop stopped.",
        ),
    ],
    end: "Pad effects play while held or latched; the knob effect runs on the pads you chose.",
};

pub const SONG: Lesson = Lesson {
    id: "song",
    name: "Build a song from sequences",
    setup: Setup::Demo,
    steps: &[
        s(
            "Press SHIFT, then PAD 12 (SONG): a song plays sequences one after another.",
            &["shift", "pad12"],
            |c| c.on(S::Song),
            "The song is empty.",
        ),
        s(
            "Tap PAD 1 to pick sequence 1, then press B3 (INSERT) to add it to the song.",
            &["pad1", "b3"],
            |c| c.m.session.project.song.len() > c.mark.project.song.len(),
            "Sequence 1 is the song's first part.",
        ),
        s(
            "Tap PAD 2, then B3 (INSERT): sequence 2 goes after it.",
            &["pad2", "b3"],
            |c| {
                let song = &c.m.session.project.song;
                song.len() > c.mark.project.song.len() && song.last() == Some(&1)
            },
            "Two parts.",
        ),
        s(
            "Press PLAY: the song plays sequence 1, then sequence 2.",
            &["play"],
            |c| c.playing(),
            "The top left shows which part is playing.",
        ),
        s(
            "Press STOP.",
            &["stop"],
            |c| !c.playing(),
            "That is a song. It is saved with the project.",
        ),
    ],
    end: "Songs chain sequences in order; PLAY on the song page plays them all.",
};

pub const SAVE_EXPORT: Lesson = Lesson {
    id: "save-export",
    name: "Save, reopen and export audio",
    setup: Setup::Song,
    steps: &[
        s(
            "Press SHIFT, then PAD 16 (PROJECT): saving, opening and starting projects.",
            &["shift", "pad16"],
            |c| c.on(S::Project),
            "SAVE is the highlighted row.",
        ),
        s(
            "Press B3 (DO IT) to save. The app also saves by itself a moment after each change.",
            &["b3"],
            |c| !c.m.session.dirty && c.m.session.message.starts_with("saved"),
            "Saved.",
        ),
        s(
            "Turn the ENCODER, or tap a row, to NEW PROJECT, then press B3 (DO IT).",
            &["encoder", "display", "b3"],
            |c| c.m.ui.project.confirm_new,
            "It asks before it starts a new project.",
        ),
        s(
            "Press B3 (DO IT) to start an empty project. This one is saved first.",
            &["b3"],
            |c| c.m.session.dir != c.mark.dir,
            "A new, empty project. The practice beat is safe in its folder.",
        ),
        s(
            "Press SHIFT, then PAD 16 (PROJECT) again.",
            &["shift", "pad16"],
            |c| c.on(S::Project),
            "Below NEW PROJECT are the projects you can open (LOAD).",
        ),
        s(
            "Turn the ENCODER, or tap a row, to LOAD Practice, then press B3 (DO IT).",
            &["encoder", "display", "b3"],
            |c| {
                c.m.session.dir.as_deref().and_then(|d| d.file_name())
                    == Some(std::ffi::OsStr::new(super::practice::NAME))
            },
            "The practice project is back, as you saved it.",
        ),
        s(
            "Press SHIFT, then PAD 12 (SONG): this project's song has two parts.",
            &["shift", "pad12"],
            |c| c.on(S::Song),
            "Export makes a sound file of the song.",
        ),
        s(
            "Press B1 (EXPORT), then B2 (AUDIO).",
            &["b1", "b2"],
            |c| c.on(S::Name),
            "The file gets this name; turn and push to change it, or keep it.",
        ),
        s(
            "Press B3 (DO IT). The file goes into the project's recordings folder.",
            &["b3"],
            |c| c.m.ui.song.exported.is_some() && c.m.ui.song.exported != c.mark.exported,
            "Exported: a WAV file of the whole song.",
        ),
    ],
    end: "You saved, started a new project, opened this one again and exported its song.",
};
