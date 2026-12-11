//! Every screen, page and SHIFT state fits the display and draws only glyphs the panel font has.

use super::Rig;
use crate::panel::model::PanelAction;

fn check(r: &Rig, what: &str) {
    for shift in [false, true] {
        let v = r.view();
        let d = &v.display;
        assert_eq!(d.lines.len(), d.rows, "{what}: rows");
        for (i, l) in d.lines.iter().enumerate() {
            let n: usize = l.0.iter().map(|s| s.text.chars().count()).sum();
            assert!(
                n <= d.cols,
                "{what} shift {shift} line {i} is {n} wide: {:?}",
                l.0.iter().map(|s| s.text.as_str()).collect::<String>()
            );
            for s in &l.0 {
                assert!(
                    s.text
                        .chars()
                        .all(|c| c.is_ascii() && !c.is_ascii_control()),
                    "{what}: glyph in {:?}",
                    s.text
                );
            }
        }
        for t in &d.tabs {
            assert!(t.label.chars().count() <= 14, "{what}: tab {:?}", t.label);
        }
        let _ = shift;
    }
}

#[test]
fn every_screen_fits_the_display() {
    let mut r = Rig::bundled();
    r.hit(0, 100);
    type Step = Box<dyn Fn(&mut Rig)>;
    let screens: Vec<(&str, Step)> = vec![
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
        ("project", Box::new(|r: &mut Rig| r.shift_pad(15))),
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
    ];
    for (name, go) in &screens {
        go(&mut r);
        check(&r, name);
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
