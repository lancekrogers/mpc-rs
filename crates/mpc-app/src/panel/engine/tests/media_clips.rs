//! The README's clips and stills (see `media`). Skipped unless `MPC_MEDIA_DIR` is set.

use egui::vec2;

use super::Rig;
use super::media::{Film, folder, root};
use super::record_ui::fake;
use crate::panel::engine::EngineModel;
use crate::panel::engine::screen::ScreenId;
use crate::session::Session;

/// A project folder of the bundled kit with its sequences emptied, Pad FX and Knob FX on.
fn empty_project(clip: &str) -> Rig {
    Rig::project(&folder(clip, "My Beat"), true)
}

/// A project folder of the bundled kit with its four sequences, effects on.
fn demo(clip: &str) -> Rig {
    let (mut s, kit) = Session::open(&folder(clip, "Basic Kit")).unwrap();
    s.project.bpm = 120.0;
    Rig::with(s, kit, true)
}

const KICK: usize = 0;
const SNARE: usize = 1;
const HAT: usize = 2;
const CLAP: usize = 3;

#[test]
fn hero() {
    let Some(root) = root() else { return };
    let mut f = Film::new(&root, "hero", empty_project("hero"));
    f.run(0.2).roll();
    f.run(0.5);
    f.beat(&[(0.0, KICK), (0.3, SNARE), (0.6, HAT), (0.9, CLAP)]);
    f.run(0.4).click("seq").run(0.3).click("seqrecord").run(0.6);
    f.click("play");
    f.beat(&[
        (0.0, KICK),
        (0.5, SNARE),
        (0.75, KICK),
        (1.0, KICK),
        (1.5, SNARE),
        (2.0, HAT),
        (2.25, HAT),
        (2.5, HAT),
        (2.75, HAT),
        (3.0, HAT),
        (3.25, HAT),
        (3.5, HAT),
        (3.75, CLAP),
    ]);
    f.run(0.2).click("seqrecord").run(1.6);
    f.click("padfx").run(0.3).pad(HAT).click("b1").run(2.4);
    f.click("stop").run(0.6);
    f.finish();
}

#[test]
fn learn() {
    let Some(root) = root() else { return };
    let mut r = empty_project("learn");
    let settings = folder("learn", "settings.json");
    r.m =
        r.m.with_machine(crate::machine::Machine::load(&settings, true))
            .with_practice(folder("learn", "practice"));
    let mut f = Film::new(&root, "learn", r);
    f.run(0.2).roll();
    f.run(1.6);
    f.click("learn1").run(1.4).still("learn-02-step");
    f.pad(KICK).run(0.6);
    f.run(2.2);
    f.pad(SNARE).run(0.3).pad(HAT).run(0.3).pad(CLAP).run(2.8);
    f.run(0.4).click("seq").run(1.2).still("learn-04-wrong");
    f.click("sample").run(0.6).click("play").run(2.8);
    f.click("learn3").run(0.8);
    f.click("explain")
        .run(0.6)
        .click("play")
        .run(1.8)
        .still("learn-05-explain");
    f.click("explain").run(0.6);
    f.finish();
}

#[test]
fn first_beat() {
    let Some(root) = root() else { return };
    let (r, _ctl) = sampling(empty_project("first-beat"));
    let mut f = Film::new(&root, "first-beat", r);
    f.run(0.2).roll();
    f.pad(KICK).run(0.1).still("01-tap-pads");
    f.click("seq").run(0.3).still("02-seq");
    f.turn("k1", 1).run(0.3).still("03-length");
    f.click("seqrecord").run(0.3).still("04-armed");
    f.click("play");
    f.beat(&[(0.0, KICK), (0.5, SNARE), (1.0, KICK), (1.5, SNARE)]);
    f.still("05-recording");
    f.beat(&[(0.5, KICK), (1.0, SNARE), (1.75, KICK), (2.0, SNARE)]);
    f.click("seqrecord").run(0.8).still("06-playing");
    f.click("seqrecord");
    let hats: Vec<(f64, usize)> = (0..6).map(|i| (0.1 + i as f64 * 0.25, HAT)).collect();
    f.beat(&hats).click("seqrecord").run(0.3);
    f.shift_click("minus").run(0.4).still("07-undo");
    f.click("seqrecord")
        .click("mute")
        .pad(SNARE)
        .run(0.6)
        .still("08-mute");
    f.click("mute")
        .click("seqrecord")
        .run(0.4)
        .click("stop")
        .run(0.2);
    f.click("samplerecord")
        .wait(3.0, input_open)
        .run(0.3)
        .still("09-sample-record");
    f.finish();
}

#[test]
fn pads() {
    let Some(root) = root() else { return };
    let mut f = Film::new(&root, "pads", demo("pads"));
    f.run(0.2).roll();
    let fill = [
        KICK, HAT, SNARE, HAT, KICK, KICK, SNARE, CLAP, 4, 6, 5, 7, 8, 12, 13, 14,
    ];
    let hits: Vec<(f64, usize)> = fill
        .iter()
        .enumerate()
        .map(|(i, &p)| (i as f64 * 0.25, p))
        .collect();
    f.beat(&hits).run(0.3);
    f.beat(&[(0.0, KICK), (0.25, KICK), (0.5, SNARE), (0.75, CLAP)])
        .run(0.8);
    f.finish();
}

#[test]
fn sequences() {
    let Some(root) = root() else { return };
    let mut f = Film::new(&root, "sequences", demo("sequences"));
    f.run(0.2).roll();
    f.click("seq").run(0.3).click("play").run(1.6);
    f.pad(1).until(4.4).pad(2).until(8.6).click("stop").run(0.5);
    f.finish();
}

#[test]
fn effects() {
    let Some(root) = root() else { return };
    let mut f = Film::new(&root, "effects", demo("effects"));
    f.run(0.2).roll();
    f.click("padfx").run(0.3).click("play").run(1.2);
    f.down("pad3").drag(vec2(0.0, -60.0), 12).up();
    f.click("b1").run(1.5);
    f.pad(9).click("b1").run(2.0);
    f.click("b1").run(0.6).click("stop").run(0.5);
    f.finish();
}

#[test]
fn song() {
    let Some(root) = root() else { return };
    let mut f = Film::new(&root, "song", demo("song"));
    f.run(0.2).roll();
    f.shift_click("pad12").run(0.4);
    for p in [0, 0, 1, 2] {
        f.pad(p).run(0.1).click("b3").run(0.2);
    }
    f.click("play").run(5.0).click("stop").run(0.4);
    f.finish();
}

#[test]
fn export() {
    let Some(root) = root() else { return };
    let mut f = Film::new(&root, "export", demo("export"));
    f.run(0.2);
    f.shift_click("pad12").run(0.2);
    for p in [0, 1] {
        f.pad(p).click("b3");
    }
    f.roll();
    f.run(0.6)
        .click("b1")
        .run(0.6)
        .click("b2")
        .run(0.8)
        .click("b3");
    f.wait(20.0, |m| m.ui.song.export.is_none()).run(1.2);
    f.finish();
    let song = f.m().ui.song.exported.clone().expect("exported");
    f.keep(&song, "export.wav");
}

/// A short plucked riff, mono at 48 kHz, made here.
fn riff() -> Vec<f32> {
    let rate = 48_000.0;
    let notes = [220.0, 261.63, 329.63, 392.0, 329.63, 261.63, 293.66, 196.0];
    let step = 0.25;
    let len = (notes.len() as f64 * step * rate) as usize;
    let mut out = vec![0.0f32; len + 12_000];
    for (i, f) in notes.iter().enumerate() {
        let start = (i as f64 * step * rate) as usize;
        for n in 0..(0.45 * rate) as usize {
            let t = n as f64 / rate;
            let env = (-t * 7.0).exp() * (t * 400.0).min(1.0);
            let w = 2.0 * std::f64::consts::PI * f * t;
            let v = env * (w.sin() + 0.35 * (2.0 * w).sin() + 0.15 * (3.0 * w).sin());
            out[start + n] += (0.5 * v) as f32;
        }
    }
    out
}

const TAKE_PAD: usize = 12;

fn sampling(r: Rig) -> (Rig, mpc_audio::fake::FakeControl) {
    let (s, ctl) = fake(48_000, 1);
    let mut r = r;
    r.m = r.m.with_sampling(s);
    (r, ctl)
}

fn input_open(m: &EngineModel) -> bool {
    m.sampling.as_ref().unwrap().status().open.is_some()
}

fn take_landed(before: Option<usize>) -> impl Fn(&EngineModel) -> bool {
    move |m| m.kit.pads[TAKE_PAD].sample.is_some() && m.kit.pads[TAKE_PAD].sample != before
}

#[test]
fn sample_record() {
    let Some(root) = root() else { return };
    let (r, ctl) = sampling(demo("sample-record"));
    let mut f = Film::new(&root, "sample-record", r);
    f.run(0.2).roll();
    f.click("samplerecord").wait(3.0, input_open).run(0.6);
    let before = f.m().kit.pads[TAKE_PAD].sample;
    f.pad(TAKE_PAD).run(0.4).sing(ctl, riff()).run(2.4);
    f.click("samplerecord")
        .wait(5.0, take_landed(before))
        .run(0.6);
    f.pad(TAKE_PAD).run(2.4);
    f.finish();
}

#[test]
fn chop() {
    let Some(root) = root() else { return };
    let (r, ctl) = sampling(demo("chop"));
    let mut f = Film::new(&root, "chop", r);
    f.click("samplerecord").wait(3.0, input_open);
    let before = f.m().kit.pads[TAKE_PAD].sample;
    f.pad(TAKE_PAD).sing(ctl, riff()).run(2.6);
    f.click("samplerecord")
        .wait(5.0, take_landed(before))
        .run(0.2);
    f.roll();
    f.run(0.4).click("chop").run(0.6).turn("k3", 2).run(0.6);
    let hits: Vec<(f64, usize)> = [0, 1, 2, 3, 4, 5, 6, 7, 0, 2, 4, 7]
        .iter()
        .enumerate()
        .map(|(i, &p)| (i as f64 * 0.3, p))
        .collect();
    f.beat(&hits).run(0.8);
    f.finish();
}

/// A mono 32-bit float file, as ffmpeg's `f32le` writes it.
fn mono_f32(file: &str) -> Vec<f32> {
    std::fs::read(file)
        .unwrap()
        .as_chunks::<4>()
        .0
        .iter()
        .map(|b| f32::from_le_bytes(*b))
        .collect()
}

/// A sample recorded, chopped and played into two bars with two fingers, for an animated
/// film: the touches go to `touches.json`. Needs `MPC_FILM_SAMPLE`, a mono 48 kHz 32-bit
/// float file of eight beats; the beat runs at 90 BPM, so a sixteenth is five frames. Gives
/// the film still recording, and the frame PLAY landed on.
fn sampled_beat(clip: &str) -> Option<(Film, usize)> {
    let (Some(root), Ok(file)) = (root(), std::env::var("MPC_FILM_SAMPLE")) else {
        return None;
    };
    // `MPC_FILM_SCALE=0.25` films a small draft, to check a session quickly
    let scale = std::env::var("MPC_FILM_SCALE").map_or(2.0, |s| s.parse().unwrap());
    let sound = mono_f32(&file);
    let seconds = sound.len() as f64 / 48_000.0;
    let (mut r, ctl) = line_in(empty_project(clip));
    r.m.set_bpm(90.0);
    for p in [KICK, SNARE, HAT] {
        r.m.session.project.pads[p].params.volume_db = if p == HAT { -9.0 } else { -4.0 };
    }
    r.m.flush();
    let mut f = Film::sized(&root, clip, r, 30.0, scale);
    f.run(0.2).roll();
    f.run(1.2).tap(0, "samplerecord");
    f.wait(3.0, input_open).run(0.5);
    let before = f.m().kit.pads[TAKE_PAD].sample;
    f.mark("sound")
        .press(1, "pad13")
        .sing(ctl, sound)
        .frames(3)
        .lift(1);
    let from = f.t;
    f.until(from + seconds - 0.1);
    f.tap(0, "samplerecord").mark("sound-end");
    f.wait(5.0, take_landed(before)).run(0.5);
    f.m().session.project.pads[TAKE_PAD].params.mono = true;
    f.m().flush();
    f.tap(1, "chop").run(0.4).twist(0, "k3", 2, 8).run(0.3);
    let chop = &f.m().session.project.pads[TAKE_PAD].chop;
    assert!(chop.on && chop.points.len() == 8, "{chop:?}");
    let at = f.count();
    f.play(
        at,
        4,
        &[
            (0, 0, "pad1"),
            (14, 1, "pad3"),
            (28, 0, "pad5"),
            (42, 1, "pad8"),
        ],
    );
    f.run(0.4)
        .tap(0, "seq")
        .run(0.3)
        .twist(1, "k1", 1, 8)
        .twist(1, "k3", 8, 2)
        .run(0.2);
    f.tap(0, "sample")
        .run(0.15)
        .tap(1, "chop")
        .run(0.2)
        .tap(1, "seqrecord")
        .run(0.5);
    let at = f.count();
    f.mark("play").play(
        at,
        4,
        &[
            (0, 1, "play"),
            (0, 0, "pad1"),
            (30, 1, "pad2"),
            (40, 0, "pad3"),
            (60, 1, "pad1"),
            (80, 0, "pad5"),
            (110, 1, "pad6"),
            (120, 0, "pad7"),
            (140, 1, "pad8"),
            (151, 1, "chop"),
        ],
    );
    Some((f, at))
}

/// The chops kept in the first sequence.
fn chops_kept(f: &mut Film) -> usize {
    let events = &f.m().session.project.sequences[0].events;
    events
        .iter()
        .filter(|e| usize::from(e.pad) == TAKE_PAD)
        .count()
}

#[test]
fn workflow() {
    let Some((mut f, at)) = sampled_beat("workflow") else {
        return;
    };
    let mut hits: Vec<(usize, usize, &str)> = (0..16).map(|i| (i * 10, 1, "pad3")).collect();
    hits.extend([0, 50, 80, 115, 130].map(|t| (t, 0, "pad1")));
    hits.extend([20, 60, 100, 140].map(|t| (t, 0, "pad2")));
    hits.sort_unstable();
    while f.count() < at + 160 {
        f.frames(1);
    }
    f.mark("drums").play(at + 160, 4, &hits);
    while f.count() < at + 320 {
        f.frames(1);
    }
    f.mark("loop").frames(6).tap(1, "seqrecord");
    while f.count() < at + 430 {
        f.frames(1);
    }
    f.tap(0, "padfx");
    while f.count() < at + 480 {
        f.frames(1);
    }
    f.mark("effect")
        .press(1, "pad10")
        .frames(6)
        .tap(0, "b1")
        .lift(1);
    while f.count() < at + 640 {
        f.frames(1);
    }
    f.tap(0, "stop").mark("stop").run(2.0);
    f.finish();
    let kept = chops_kept(&mut f);
    assert_eq!(kept, 8, "chops in the sequence");
    let events = &f.m().session.project.sequences[0].events;
    assert!(events.len() >= 30, "{} events kept", events.len());
}

/// The same beat played out for a minute: drums layered in, live chops over the loop, the
/// drums muted and brought back through Pad FX, a drum fill and an ending. Two bars are 160
/// frames.
#[test]
fn jam() {
    let Some((mut f, at)) = sampled_beat("jam") else {
        return;
    };
    const T: usize = 4;
    // two bars of kick and snare, then two of hats
    let mut drums: Vec<(usize, usize, &str, usize)> = Vec::new();
    drums.extend([0, 50, 80, 115, 130].map(|t| (t, 0, "pad1", T)));
    drums.extend([20, 60, 100, 140].map(|t| (t, 1, "pad2", T)));
    f.mark("drums").score(at + 160, &drums);
    let mut hats: Vec<(usize, usize, &str, usize)> =
        (0..16).map(|i| (i * 10, 1, "pad3", T)).collect();
    hats.extend([35, 75, 115, 155].map(|t| (t, 0, "pad3", T)));
    f.score(at + 320, &hats[..]);
    f.score(at + 480, &[(6, 1, "seqrecord", T)]);
    f.log_at("loop", at + 480);
    let kept = chops_kept(&mut f);
    assert_eq!(kept, 8, "chops in the sequence");
    let events = f.m().session.project.sequences[0].events.len();
    assert!(events >= 8 + 9 + 18, "{events} events kept");

    // live chops over the loop: an answer in each bar, busier each time
    let live = [
        (0, 1, "pad3", 8),
        (15, 1, "pad3", 8),
        (30, 0, "pad5", 8),
        (50, 1, "pad8", 8),
        (60, 0, "pad6", 12),
        (80, 0, "pad1", 8),
        (95, 0, "pad1", 8),
        (110, 1, "pad7", 8),
        (120, 0, "pad5", 8),
        (130, 1, "pad8", 8),
        (140, 0, "pad5", 8),
        (150, 1, "pad3", 5),
        (160, 0, "pad1", 4),
        (165, 1, "pad3", 4),
        (170, 0, "pad1", 4),
        (180, 1, "pad8", 10),
        (200, 0, "pad5", 8),
        (215, 1, "pad7", 8),
        (230, 0, "pad6", 8),
        (240, 1, "pad4", 8),
        (250, 1, "pad4", 8),
        (260, 0, "pad2", 8),
        (270, 1, "pad3", 8),
        (280, 0, "pad1", 4),
        (285, 1, "pad3", 4),
        (290, 0, "pad1", 4),
        (295, 1, "pad3", 4),
    ];
    // CHOP opens the selected pad: SAMPLE held, the take's pad picks it without a sound
    f.score(
        at + 480,
        &[
            (104, 0, "sample", 16),
            (111, 1, "pad13", T),
            (128, 1, "chop", T),
        ],
    );
    let chopping = |f: &mut Film| {
        let m = f.m();
        m.sel == TAKE_PAD && m.screen == ScreenId::Chop && !m.t().recording
    };
    assert!(chopping(&mut f), "live chops are the take's");
    f.log_at("live", at + 640);
    f.score(at + 640, &live);

    // the breakdown: drums out, a filter, hats back, a stutter, then everything
    f.score(
        at + 940,
        &[
            (0, 1, "mute", T),
            (7, 0, "pad1", T),
            (11, 1, "pad2", T),
            (16, 0, "pad3", T),
        ],
    );
    f.log_at("breakdown", at + 960);
    let muted = |f: &mut Film| [KICK, SNARE, HAT].map(|p| f.m().kit.pads[p].mute);
    assert_eq!(muted(&mut f), [true; 3], "drums out");
    f.score(at + 960, &[(130, 0, "padfx", T)]);
    while f.count() < at + 1120 {
        f.frames(1);
    }
    // the low-pass closes as the finger leans in, and opens again as it lets go
    f.squeeze(0, 5, 112, |x| 0.62 * (std::f32::consts::PI * x).sin());
    f.score(
        at + 960,
        &[
            (286, 0, "sample", T),
            (298, 1, "pad3", T),
            (330, 0, "padfx", T),
            (360, 1, "pad13", 52),
            (416, 0, "sample", T),
            (424, 0, "pad2", T),
            (431, 1, "pad1", T),
            (446, 1, "mute", T),
        ],
    );
    f.log_at("drop", at + 1440);
    assert_eq!(muted(&mut f), [false; 3], "drums back");

    // the last drop: chops again, then drums by hand, a roll, and the guitar left alone
    let again: Vec<_> = live
        .iter()
        .filter(|n| n.0 >= 80 && n.0 < 300)
        .map(|n| (n.0, n.1, n.2, n.3))
        .collect();
    f.score(
        at + 1440,
        &[
            (36, 0, "sample", 16),
            (43, 1, "pad13", T),
            (62, 1, "chop", T),
        ],
    );
    assert!(chopping(&mut f), "and again after the drop");
    f.score(at + 1440, &again);
    f.score(at + 1440, &[(306, 1, "sample", T)]);
    f.log_at("fill", at + 1760);
    f.score(
        at + 1760,
        &[
            (20, 1, "pad4", T),
            (35, 0, "pad1", T),
            (60, 1, "pad4", T),
            (75, 0, "pad1", T),
            (100, 1, "pad4", T),
            (110, 0, "pad1", T),
            (120, 0, "pad1", T),
            (140, 1, "pad4", T),
            (145, 0, "pad2", T),
            (150, 1, "pad4", T),
            (155, 0, "pad2", T),
            (180, 1, "pad4", T),
            (195, 0, "pad1", T),
            (220, 1, "pad4", T),
            (230, 1, "noterepeat", T),
            (240, 0, "pad2", 66),
            (309, 1, "noterepeat", T),
            (320, 1, "stop", T),
            (320, 0, "pad13", 90),
        ],
    );
    f.log_at("stop", at + 2080);
    assert!(!f.m().t().playing, "stopped");
    assert_eq!(chops_kept(&mut f), 8, "nothing played live was recorded");
    f.finish();
}

/// One touch of a score: (frame, finger, control, frames held). Finger 0 is the left hand.
type Note = (usize, usize, &'static str, usize);

const PAD: [&str; 16] = [
    "pad1", "pad2", "pad3", "pad4", "pad5", "pad6", "pad7", "pad8", "pad9", "pad10", "pad11",
    "pad12", "pad13", "pad14", "pad15", "pad16",
];

/// Frames to the `step`th sixteenth at 124 BPM, filmed at 60 frames a second.
fn at_step(step: usize) -> usize {
    (step as f64 * 60.0 * 15.0 / 124.0).round() as usize
}

/// Pads (1 to 16) at their sixteenths: the two left columns are the left hand's.
fn hits(steps: &[(usize, usize)]) -> Vec<Note> {
    let mut v: Vec<Note> = steps
        .iter()
        .map(|&(s, p)| (at_step(s), usize::from((p - 1) % 4 > 1), PAD[p - 1], 5))
        .collect();
    v.sort_unstable();
    v
}

/// A whole beat made by two hands from one song, for an animated film and for someone to follow:
/// the hook sampled, four bars of music sampled and chopped by the beat, the chops, drums and
/// hook played into a two-bar sequence, then a build and a drop. Needs `MPC_FILM_SONG`, a
/// folder with `hook.f32` and `music.f32` (stereo, 48 kHz, 32-bit float) and a project in `kit`.
#[test]
fn remix() {
    let (Some(root), Ok(song)) = (root(), std::env::var("MPC_FILM_SONG")) else {
        return;
    };
    const L: usize = 0;
    const R: usize = 1;
    const T: usize = 5;
    const HOOK: usize = 12;
    const MUSIC: usize = 13;
    let two_bars = at_step(32);
    let scale = std::env::var("MPC_FILM_SCALE").map_or(2.0, |s| s.parse().unwrap());
    let song = std::path::PathBuf::from(song);
    let dir = folder("remix", "Anything Now");
    std::fs::create_dir_all(dir.join("samples")).unwrap();
    let kit = song.join("kit");
    std::fs::copy(kit.join("project.json"), dir.join("project.json")).unwrap();
    for e in std::fs::read_dir(kit.join("samples")).unwrap().flatten() {
        std::fs::copy(e.path(), dir.join("samples").join(e.file_name())).unwrap();
    }
    let (mut session, kit) = Session::open(&dir).unwrap();
    session.project.bpm = 124.0;
    session.project.rec_quantize = true;
    session.project.sequences[0].bars = 2;
    let (r, ctl) = line_in_of(Rig::with(session, kit, true), 2);
    let mut f = Film::sized(&root, "remix", r, 60.0, scale);
    f.run(0.3).roll();
    f.run(1.0);

    // two takes: the hook on pad 13, the music on pad 14
    for (name, pad) in [("hook", HOOK), ("music", MUSIC)] {
        let sound = mono_f32(song.join(format!("{name}.f32")).to_str().unwrap());
        let seconds = sound.len() as f64 / 96_000.0;
        f.tap(R, "samplerecord").wait(3.0, input_open).run(0.45);
        assert!(input_open(f.m()), "the input is open");
        f.mark(name).press(L, PAD[pad]);
        f.sing_stereo(ctl.clone(), sound).frames(T).lift(L);
        let from = f.t;
        f.until(from + seconds - 0.05);
        f.tap(R, "samplerecord").mark(&format!("{name}-end"));
        f.wait(5.0, |m| m.kit.pads[pad].sample.is_some()).run(0.7);
        f.m().session.project.pads[pad].params.mono = true;
        f.m().flush();
    }
    let points = |f: &mut Film, pad: usize| {
        let chop = &f.m().session.project.pads[pad].chop;
        assert!(chop.on, "{chop:?}");
        chop.points.len()
    };

    // the music in sixteen, a beat each
    f.mark("chop").tap(R, "chop").run(0.5);
    f.twist(R, "k3", 3, 14).run(0.5);
    assert_eq!(points(&mut f, MUSIC), 16, "slices of music");
    let at = f.count();
    f.score(
        at,
        &[(0, L, "pad13", T), (34, L, "pad5", T), (68, L, "pad1", T)],
    );
    f.run(0.6).tap(R, "seqrecord").run(0.5);

    // the flip, kick and clap, hats: two bars each
    let at = f.count();
    f.log_at("play", at);
    let mut first = vec![(0, R, "play", T)];
    first.extend(hits(&FLIP));
    f.score(at, &first);
    f.score(at + two_bars - 8, &[(0, R, "chop", T)]);
    f.log_at("kick", at + two_bars);
    let kick: Vec<(usize, usize)> = (0..8).map(|i| (i * 4, 1)).collect();
    f.score(at + two_bars, &hits(&kick));
    let drums = at + 2 * two_bars;
    f.log_at("clap", drums);
    let clap = [4, 12, 20, 28].map(|s| (s, 3));
    f.score(drums, &hits(&clap));
    f.log_at("hats", drums + two_bars);
    let mut hats: Vec<(usize, usize)> = (0..8).map(|i| (i * 4 + 2, 4)).collect();
    hats.extend([3, 11, 15, 19, 27, 31].map(|s| (s, 2)));
    f.score(drums + two_bars, &hits(&hats));
    let played = FLIP.len() + kick.len() + clap.len() + hats.len();
    let events = |f: &mut Film| f.m().session.project.sequences[0].events.len();
    assert_eq!(events(&mut f), played, "everything played was kept");

    // recording off; the hook's pad picked without a sound, and cut at its words
    let pick = drums + 2 * two_bars;
    f.log_at("pick", pick);
    f.score(
        pick,
        &[
            (10, R, "seqrecord", T),
            (at_step(6), L, "sample", at_step(5)),
            (at_step(9), R, "pad13", T),
            (at_step(14), R, "chop", T),
        ],
    );
    let chopping = |f: &mut Film| {
        let m = f.m();
        m.sel == HOOK && m.screen == ScreenId::Chop
    };
    assert!(chopping(&mut f), "the hook is open in Chop");
    f.frames(12).press(L, "shift").frames(10);
    f.twist_with(R, "k3", 5, 9, true).lift(L).frames(1);
    assert_eq!(points(&mut f, HOOK), 4, "You, can, build anything, now");

    // the hook recorded over it all, then doubled by hand with the recording off
    f.score(pick + at_step(27), &[(0, R, "seqrecord", T)]);
    let sing = pick + two_bars;
    f.log_at("sing", sing);
    f.score(sing, &hits(&HOOK_PART));
    assert_eq!(
        events(&mut f),
        played + HOOK_PART.len(),
        "the hook was kept"
    );
    let live = sing + two_bars;
    f.log_at("live", live);
    f.score(live, &[(10, R, "seqrecord", T)]);
    let part = |from: usize, to: usize, more: &[(usize, usize)]| {
        let mut v: Vec<(usize, usize)> = HOOK_PART.into_iter().chain(more.to_vec()).collect();
        v.retain(|h| (from..to).contains(&h.0));
        hits(&v)
    };
    f.score(live, &part(8, 25, &LIVE_A));

    // the build: kick out, a high-pass rising for two bars, then a clap roll
    let build = live + two_bars;
    f.log_at("build", build);
    f.score(
        build - 26,
        &[
            (0, R, "mute", T),
            (28, L, "pad1", T),
            (50, R, "mute", T),
            (60, L, "padfx", T),
        ],
    );
    f.frames(14);
    let left = build + two_bars - f.count() - at_step(2);
    f.squeeze(R, 6, left, |x| 0.15 + 0.60 * x);
    let roll = build + two_bars;
    f.log_at("roll", roll);
    f.score(
        roll - 6,
        &[
            (0, L, "sample", T),
            (14, L, "noterepeat", T),
            (22, R, "pad3", at_step(21)),
            (at_step(24), L, "noterepeat", T),
            (at_step(26) + 6, R, "mute", T),
            (at_step(29) + 6, L, "pad1", T),
            (at_step(31) + 4, R, "mute", T),
        ],
    );
    let drop = roll + two_bars;
    f.log_at("drop", drop);
    assert!(!f.m().kit.pads[0].mute, "the kick is back");
    f.score(
        drop,
        &[
            (at_step(3), L, "sample", at_step(8)),
            (at_step(8), R, "pad13", T),
            (at_step(16), R, "chop", T),
        ],
    );
    assert!(chopping(&mut f), "and again after the drop");
    f.score(drop, &part(22, 32, &[]));
    f.score(drop + two_bars, &part(0, 32, &LIVE_B));
    f.score(drop + 2 * two_bars, &part(0, 32, &LIVE_A));
    f.score(drop + 3 * two_bars, &part(0, 32, &LIVE_B));
    let stop = drop + 4 * two_bars;
    f.log_at("stop", stop);
    f.score(stop, &[(0, R, "stop", T), (2, L, "pad1", 3 * T)]);
    f.run(2.2);
    assert!(!f.m().t().playing, "stopped");
    let all = played + HOOK_PART.len();
    assert_eq!(events(&mut f), all, "nothing played live was recorded");
    f.finish();
}

/// "You can build anything now, can build anything now": the hook's four slices over two bars, then
/// two ways of doubling it by hand.
const HOOK_PART: [(usize, usize); 7] =
    [(0, 1), (8, 2), (10, 3), (16, 4), (22, 2), (24, 3), (30, 4)];
const LIVE_A: [(usize, usize); 2] = [(18, 2), (20, 2)];
const LIVE_B: [(usize, usize); 8] = [
    (4, 2),
    (5, 2),
    (6, 2),
    (7, 2),
    (12, 3),
    (14, 3),
    (18, 2),
    (20, 2),
];

/// The music's slices as (sixteenth, pad): F, E minor and A minor, as the song never plays them.
const FLIP: [(usize, usize); 8] = [
    (0, 13),
    (4, 14),
    (8, 5),
    (12, 6),
    (16, 1),
    (20, 2),
    (24, 3),
    (28, 4),
];

/// [`sampling`] with an input named as a desk's line input would be.
fn line_in(r: Rig) -> (Rig, mpc_audio::fake::FakeControl) {
    line_in_of(r, 1)
}

fn line_in_of(mut r: Rig, channels: u16) -> (Rig, mpc_audio::fake::FakeControl) {
    let (host, ctl) = mpc_audio::fake::FakeInputs::new(&["Line In"], None, 48_000, channels);
    let mut s = crate::capture::Sampling::new(Box::new(host), Default::default());
    s.select(&mpc_audio::InputSpec::Index(0)).unwrap();
    r.m = r.m.with_sampling(s);
    (r, ctl)
}
