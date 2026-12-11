//! Every screen, page and SHIFT state is drawn graphically, with words the display font has.

use super::Rig;
use crate::panel::engine::name::NameFor;
use crate::panel::engine::screen::ScreenId;
use crate::panel::model::PanelAction;

fn check(r: &Rig, what: &str) {
    let v = r.view();
    let screen = v.gfx.expect("every screen is drawn");
    let words = format!("{screen:?}");
    assert!(
        words.chars().all(|c| c.is_ascii() && !c.is_ascii_control()),
        "{what}: a glyph the display font may not have in {words}"
    );
    for b in 0..3 {
        assert!(r.tab(b).chars().count() <= 14, "{what}: tab {:?}", r.tab(b));
    }
}

type Step = Box<dyn Fn(&mut Rig)>;

fn screens() -> Vec<(&'static str, Step)> {
    vec![
        ("sample", Box::new(|r: &mut Rig| r.tap("sample"))),
        ("mix", Box::new(|r: &mut Rig| r.tap("b1"))),
        ("amp", Box::new(|r: &mut Rig| r.tap("b1"))),
        ("tune", Box::new(|r: &mut Rig| r.tap("b2"))),
        ("play", Box::new(|r: &mut Rig| r.tap("b2"))),
        ("filter", Box::new(|r: &mut Rig| r.tap("b3"))),
        ("fenv", Box::new(|r: &mut Rig| r.tap("b3"))),
        ("chop", Box::new(|r: &mut Rig| r.tap("chop"))),
        ("seq", Box::new(|r: &mut Rig| r.tap("seq"))),
        ("bpm", Box::new(|r: &mut Rig| r.press("b1"))),
        ("seq2", Box::new(|r: &mut Rig| r.release("b1"))),
        ("step", Box::new(|r: &mut Rig| r.shift_tap("seq"))),
        ("tc", Box::new(|r: &mut Rig| r.shift_pad(13))),
        ("padfx", Box::new(|r: &mut Rig| r.tap("padfx"))),
        ("flex", Box::new(|r: &mut Rig| r.shift_tap("padfx"))),
        ("fxselect", Box::new(|r: &mut Rig| r.shift_tap("knobfx"))),
        ("comp", Box::new(|r: &mut Rig| r.shift_pad(4))),
        ("song", Box::new(|r: &mut Rig| r.shift_pad(11))),
        (
            "export",
            Box::new(|r: &mut Rig| {
                r.hit(0, 1);
                r.tap("b3");
                r.tap("b1");
            }),
        ),
        (
            "name",
            Box::new(|r: &mut Rig| {
                let hint = "to recordings/<name>.wav".to_string();
                crate::panel::engine::name::open(
                    &mut r.m,
                    "EXPORT SONG",
                    "song",
                    hint,
                    NameFor::SongAudio,
                );
            }),
        ),
        (
            "project",
            Box::new(|r: &mut Rig| {
                r.tap("b1");
                r.shift_pad(15);
            }),
        ),
        ("record", Box::new(|r: &mut Rig| r.tap("samplerecord"))),
        ("input", Box::new(|r: &mut Rig| r.shift_tap("sample"))),
        ("resample", Box::new(|r: &mut Rig| r.shift_pad(10))),
        ("fader", Box::new(|r: &mut Rig| r.shift_pad(8))),
        ("midi", Box::new(|r: &mut Rig| r.shift_pad(7))),
        ("browser", Box::new(|r: &mut Rig| r.tap("sampleselect"))),
        ("noterepeat", Box::new(|r: &mut Rig| r.tap("noterepeat"))),
        (
            "mute",
            Box::new(|r: &mut Rig| {
                r.tap("noterepeat");
                r.tap("mute");
            }),
        ),
    ]
}

#[test]
fn every_screen_fits_the_display() {
    let mut r = Rig::bundled();
    r.hit(0, 100);
    for (name, go) in &screens() {
        go(&mut r);
        check(&r, name);
        if *name == "name" {
            assert_eq!(r.m.screen, ScreenId::Name);
        }
        r.press("shift");
        check(&r, name);
        r.release("shift");
        r.act(PanelAction::Dead {
            control: "k1",
            shift: false,
        });
        assert!(
            r.status().contains("does nothing"),
            "{name}: {}",
            r.status()
        );
    }
}

/// Each screen drawn on the real panel, offscreen; `MPC_ENGINE_PNG_DIR=<dir>` keeps the PNGs.
#[test]
fn every_screen_renders_on_the_panel() {
    let dir = std::env::var("MPC_ENGINE_PNG_DIR").ok();
    let all = screens();
    let only = if dir.is_some() { all.len() } else { 3 };
    for n in 0..only {
        let mut r = Rig::bundled();
        r.hit(0, 100);
        r.run(0.05);
        for (_, go) in &all[..=n] {
            go(&mut r);
        }
        let name = all[n].0;
        let mut panel = crate::panel::Panel::new(r.m);
        let (canvas, _) = crate::panel::render::render(&mut panel, [1280.0, 800.0], 1.0, &[]);
        if let Some(d) = &dir {
            std::fs::create_dir_all(d).unwrap();
            canvas.write_png(&std::path::Path::new(d).join(format!("{n:02}-{name}.png")));
        }
    }
}
