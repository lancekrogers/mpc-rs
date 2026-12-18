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
    let sound: Vec<f32> = std::fs::read(file)
        .unwrap()
        .as_chunks::<4>()
        .0
        .iter()
        .map(|b| f32::from_le_bytes(*b))
        .collect();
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

/// [`sampling`] with an input named as a desk's line input would be.
fn line_in(mut r: Rig) -> (Rig, mpc_audio::fake::FakeControl) {
    let (host, ctl) = mpc_audio::fake::FakeInputs::new(&["Line In"], None, 48_000, 1);
    let mut s = crate::capture::Sampling::new(Box::new(host), Default::default());
    s.select(&mpc_audio::InputSpec::Index(0)).unwrap();
    r.m = r.m.with_sampling(s);
    (r, ctl)
}
