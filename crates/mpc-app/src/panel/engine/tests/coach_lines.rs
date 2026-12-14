//! Every coach message through the model, each short enough for the smallest window, and
//! every page left with on-panel controls.

use egui::{Context, LayerId, RawInput, Rect, pos2, vec2};

use super::record_ui::fake;
use super::{Rig, scratch};
use crate::panel::engine::coach::line;
use crate::panel::engine::screen::ScreenId;
use crate::panel::engine::settings;
use crate::panel::model::{PanelAction, RowAction};
use crate::session::Session;

fn demo() -> Rig {
    let (s, kit) = Session::bundled().unwrap();
    Rig::with(s, kit, false)
}

fn says(r: &Rig) -> String {
    line(&r.m).expect("the coach is on by default")
}

/// (what was done, what the coach says) for every message.
fn every_message() -> Vec<(&'static str, String)> {
    let mut out = Vec::new();
    let mut note = |what, r: &Rig| out.push((what, says(r)));

    let mut r = demo();
    note("sample mode", &r);
    r.tap("play");
    r.run(0.2);
    note("sample mode playing", &r);
    r.tap("stop");
    r.tap("seq");
    r.run(0.05);
    note("sequence mode", &r);
    r.tap("play");
    r.run(0.2);
    note("sequence playing", &r);
    r.hit(1, 100);
    r.run(0.05);
    note("sequence queued", &r);
    r.tap("stop");
    r.run(0.05);
    r.m.session.project.count_in = true;
    r.m.configure();
    r.tap("seqrecord");
    r.run(0.02);
    note("seq rec armed", &r);
    r.tap("play");
    r.run(0.2);
    note("count-in", &r);
    r.run(2.2);
    note("recording", &r);
    r.tap("stop");
    r.run(0.05);
    r.tap("seqrecord");
    r.run(0.02);
    r.press("erase");
    note("erase held while armed", &r);
    r.hit(1, 100);
    r.release("erase");
    note("erase events asks", &r);
    r.tap("b1");
    r.tap("seqrecord");
    r.run(0.02);

    let mut r = demo();
    r.press("erase");
    note("erase held", &r);
    r.hit(2, 100);
    r.release("erase");
    note("sample erased", &r);
    r.tap("coach");
    r.press("shift");
    note("shift held", &r);
    r.press("erase");
    r.hit(3, 100);
    note("copying", &r);
    r.release("erase");
    r.release("shift");
    r.tap("shift");
    note("shift latched", &r);
    r.tap("shift");
    r.m.ui.erase_auto = Some((0, mpc_core::project::AutoParam::Volume));
    note("erase automation asks", &r);
    r.tap("b1");
    r.tap("chop");
    r.press("erase");
    note("erase held in chop", &r);
    r.release("erase");
    r.tap("seq");
    r.press("erase");
    note("erase held in sequence mode", &r);
    r.release("erase");
    r.tap("play");
    r.run(0.1);
    r.tap("sample");
    r.press("erase");
    note("erase held while playing", &r);
    r.release("erase");
    r.tap("stop");

    r.tap("sampleselect");
    note("sample select", &r);
    r.tap("sample");
    r.shift_pad(10);
    note("resample", &r);
    r.tap("sample");
    r.tap("help");
    note("menu", &r);
    r.tap("help");
    r.shift_pad(11);
    note("song (a page)", &r);
    r.tap("inputpick");
    note("settings (a menu page)", &r);
    r.tap("sample");

    let (sampling, _ctl) = fake(48_000, 1);
    r.m = r.m.with_sampling(sampling);
    r.tap("samplerecord");
    note("sample record", &r);
    r.turn("k3", 66);
    note("sample record with a threshold", &r);
    r.hit(13, 100);
    r.run(0.05);
    note("sample armed", &r);
    r.tap("stop");
    r.m.ui.record.target = Some(12);
    note("take on a pad", &r);
    r.tap("sample");

    let mut p = Rig::project(&scratch("coach-lines"), false);
    p.shift_tap("sampleselect");
    note("name entry", &p);
    p.tap("b1");
    p.tap("help");
    let i = crate::panel::engine::menu::ENTRIES
        .iter()
        .position(|e| e.name.contains("Resample pads"))
        .unwrap();
    crate::panel::engine::menu::run(&mut p.m, i);
    note("resample pads 1", &p);
    p.hit(0, 100);
    p.tap("b3");
    note("resample pads 2", &p);
    p.tap("b3");
    note("resample pads 3", &p);
    out
}

#[test]
fn each_state_has_its_own_message() {
    let all = every_message();
    let expect = [
        (
            "sample mode",
            "Tap pads to play; PLAY plays SEQ 1; MENU lists all",
        ),
        (
            "sample mode playing",
            "Playing SEQ 1 - tap pads along; STOP stops",
        ),
        (
            "sequence mode",
            "Sequence 1 (SEQ 1): PLAY plays it; pads pick another (dim = empty)",
        ),
        (
            "sequence playing",
            "Tap a pad to queue a sequence; STOP stops",
        ),
        ("sequence queued", "SEQ 2 queued - starts when SEQ 1 ends"),
        (
            "seq rec armed",
            "SEQ REC armed - press PLAY to record (count-in first)",
        ),
        ("count-in", "Count-in 1/4 - recording starts at bar 1"),
        (
            "recording",
            "Recording SEQ 1 - tap pads; SEQ REC stops recording",
        ),
        (
            "erase held while armed",
            "ERASE: tap a pad to erase its events (asks)",
        ),
        (
            "erase events asks",
            "Erase pad A02's events? B3 Do It, B1 Cancel",
        ),
        ("erase held", "ERASE: tap a pad to erase its sample"),
        (
            "sample erased",
            "Pad A03 erased - tap here (or SHIFT + -) to undo",
        ),
        (
            "shift held",
            "SHIFT held - tap a pad or button for its red name",
        ),
        (
            "copying",
            "COPY A01, sample only (B2 + events): tap the pads to copy to, then let go",
        ),
        (
            "shift latched",
            "SHIFT latched - next pad or button does its red name",
        ),
        (
            "erase automation asks",
            "Erase this automation? B3 Do It, B1 Cancel",
        ),
        ("erase held in chop", "ERASE: tap a pad to remove its slice"),
        (
            "erase held in sequence mode",
            "ERASE: tap a pad to erase that sequence (for one pad's notes, SEQ REC first)",
        ),
        (
            "erase held while playing",
            "ERASE: hold pads to erase notes as the playhead passes",
        ),
        (
            "sample select",
            "Turn or tap a row; push or tap again loads it on A01",
        ),
        (
            "resample",
            "Tap the pad to put SEQ 1 on; B2 resamples one pad; B1 cancels",
        ),
        (
            "menu",
            "Tap an entry to go there; CLOSE, MENU or Esc closes",
        ),
        (
            "song (a page)",
            "Song: tap a pad for its sequence, B3 INSERT adds it; PLAY plays the song",
        ),
        (
            "settings (a menu page)",
            "Settings: SAMPLE or Esc leaves; MENU lists all",
        ),
        (
            "sample record",
            "Tap the pad to record onto; K1 picks the source",
        ),
        (
            "sample record with a threshold",
            "Tap a pad to arm; recording starts when sound passes K3",
        ),
        (
            "sample armed",
            "Armed: recording starts above -30 dB - STOP cancels",
        ),
        (
            "take on a pad",
            "Take on A13 - SAMPLE, tap it to hear; K1 START, K2 END trim it",
        ),
        (
            "name entry",
            "Turn for a letter, push for the next; B3 Do It, B1 Cancel",
        ),
        (
            "resample pads 1",
            "1/3: tap the pads to keep (others muted), B3 NEXT",
        ),
        (
            "resample pads 2",
            "2/3: turn the encoder for an effect, B3 NEXT",
        ),
        (
            "resample pads 3",
            "3/3: tap the pad to record onto; B2 swaps their events",
        ),
    ];
    assert_eq!(all.len(), expect.len());
    for ((what, got), (name, want)) in all.iter().zip(expect) {
        assert_eq!(*what, name);
        assert_eq!(got, want, "{what}");
    }
}

#[test]
fn every_message_fits_the_smallest_window_and_the_hardware_layout() {
    let ctx = Context::default();
    let mut all = every_message();
    all.push((
        "recording a take",
        "Recording 0:12 to A13 - tap it, STOP or SAMPLE REC to end".into(),
    ));
    for (what, text) in [
        (
            "resample one pad, a full bank",
            "No empty pad in this bank: PAD BANK for another, tap a pad twice to replace it, or B3 replaces A13",
        ),
        (
            "project page",
            "Push or B3 does LOAD untitled-12; turn or tap a row for another; SAMPLE leaves",
        ),
        (
            "new project asks",
            "Start a new project? B3 Do It, B1 Cancel (this one is saved first)",
        ),
        (
            "a take waits for the loop's end",
            "Waiting for the loop's end to record A13 - tap it or STOP to cancel",
        ),
        (
            "erase mutes asks",
            "Erase the recorded mutes? B3 Do It, B1 Cancel",
        ),
    ] {
        all.push((what, text.into()));
    }
    for word in [
        "LOAD", "OPEN", "SELECT", "GO", "CHOOSE", "INSERT", "- or +", "B3",
    ] {
        all.push((
            "a big list",
            format!("Pads under the list don't play. Tap a row, then {word}; PADS hides it"),
        ));
    }
    let mut r = demo();
    r.m.ui.big.setting = Some(true);
    r.tap("sampleselect");
    let said = says(&r);
    assert!(all.iter().any(|(_, t)| *t == said), "{said}");
    all.push((
        "a hidden big list",
        "Pads play - tap here to show the big list again".into(),
    ));
    let mut misfits = Vec::new();
    let mut out = ctx.run_ui(RawInput::default(), |_| {
        let painter = ctx.layer_painter(LayerId::background());
        for (w, h) in [(1280.0, 800.0), (400.0, 860.0), (800.0, 1280.0)] {
            let screen = Rect::from_min_size(pos2(0.0, 0.0), vec2(w, h));
            let l = crate::panel::layout::Layout::new(screen);
            let r = l.get("coach").expect("the coach line is placed").rect;
            for (what, text) in &all {
                match crate::panel::strip::coach_lines(&painter, r, text) {
                    Some((font, _)) if w > h || font.size >= 11.0 => {}
                    _ => misfits.push(format!("{what} at {w}x{h}: {text}")),
                }
            }
        }
    });
    out.textures_delta.clear();
    assert!(misfits.is_empty(), "{misfits:#?}");
}

#[test]
fn the_coach_line_is_turned_off_and_on_in_settings() {
    let mut r = demo();
    r.tap("inputpick");
    let rows = settings::rows(&r.m);
    let k = rows.iter().position(|(l, _)| l == "Coach Line").unwrap();
    assert_eq!(rows[k].1, "ON");
    let tap = PanelAction::Row(RowAction::Tap(k));
    r.act(tap.clone());
    r.act(tap.clone());
    assert_eq!(settings::rows(&r.m)[k].1, "OFF");
    assert_eq!(line(&r.m), None);
    assert_eq!(r.view().coach, None);
    r.act(tap);
    assert!(line(&r.m).is_some());
}

const ALL: [ScreenId; 21] = [
    ScreenId::Sample,
    ScreenId::Chop,
    ScreenId::Seq,
    ScreenId::StepEdit,
    ScreenId::TimeCorrect,
    ScreenId::PadFx,
    ScreenId::FlexBeat,
    ScreenId::FxSelect,
    ScreenId::Compressor,
    ScreenId::Song,
    ScreenId::Project,
    ScreenId::Record,
    ScreenId::Resample,
    ScreenId::Fader,
    ScreenId::MidiConfig,
    ScreenId::InputConfig,
    ScreenId::Browser,
    ScreenId::Name,
    ScreenId::Settings,
    ScreenId::Menu,
    ScreenId::ResamplePads,
];

#[test]
fn every_page_reaches_sample_mode_with_the_sample_button() {
    for s in ALL {
        let mut r = demo();
        if s == ScreenId::Name {
            let hint = String::new();
            crate::panel::engine::name::open(&mut r.m, "NAME", "x", hint, Default::default());
        } else {
            r.m.set_screen(s);
        }
        assert_eq!(r.m.screen, s);
        let title = crate::panel::engine::screen::get(s).title(&r.m);
        assert!(!title.trim().is_empty(), "{s:?} names itself");
        r.tap("sample");
        assert_eq!(r.m.screen, ScreenId::Sample, "{s:?}: SAMPLE goes back");
    }
}

#[test]
fn pages_with_a_b1_cancel_or_back_leave_through_b1() {
    for s in [
        ScreenId::Menu,
        ScreenId::ResamplePads,
        ScreenId::Browser,
        ScreenId::Name,
        ScreenId::Resample,
    ] {
        let mut r = demo();
        if s == ScreenId::Name {
            let hint = String::new();
            crate::panel::engine::name::open(&mut r.m, "NAME", "x", hint, Default::default());
        } else {
            r.m.set_screen(s);
        }
        let mut presses = 0;
        while r.m.screen == s || r.m.screen == ScreenId::ResamplePads {
            r.tap("b1");
            presses += 1;
            assert!(presses <= 3, "{s:?}: B1 does not leave");
        }
        assert_eq!(r.m.screen, ScreenId::Sample, "{s:?}");
    }
    let mut r = demo();
    r.tap("seqrecord");
    r.run(0.02);
    r.press("erase");
    r.hit(0, 100);
    r.release("erase");
    assert!(r.m.ui.erase_events.is_some());
    r.tap("b1");
    assert!(r.m.ui.erase_events.is_none(), "B1 cancels the pop-up");
}

#[test]
fn every_live_control_says_what_it_does() {
    use crate::panel::model::Light;
    for s in ALL {
        let mut r = demo();
        if s == ScreenId::Name {
            let hint = String::new();
            crate::panel::engine::name::open(&mut r.m, "NAME", "x", hint, Default::default());
        } else {
            r.m.set_screen(s);
        }
        let v = r.view();
        for k in ["k1", "k2", "k3"] {
            if v.light(k) != Light::Dead {
                assert!(!v.dials[k].label.is_empty(), "{s:?} {k} has a label");
            }
        }
        if v.light("encoder") != Light::Dead {
            assert!(!v.dials["encoder"].label.is_empty(), "{s:?} encoder");
        }
        for b in 0..3 {
            if v.light(["b1", "b2", "b3"][b]) != Light::Dead {
                let label = crate::panel::engine::screen::button_for(&r.m, b, false)
                    .map(|x| x.label)
                    .unwrap_or_default();
                assert!(!label.trim().is_empty(), "{s:?} B{} has a label", b + 1);
            }
        }
    }
}

#[test]
fn an_empty_bank_and_a_fresh_take_say_what_comes_next_until_it_is_done() {
    let mut r = Rig::bundled();
    let says = |r: &Rig| crate::panel::engine::coach::line(&r.m).unwrap();
    r.tap("padbank");
    assert_eq!(r.m.bank, 1);
    assert!(
        says(&r).starts_with("No sounds on bank B yet"),
        "{}",
        says(&r)
    );
    r.shift_tap("padbank");
    assert!(says(&r).starts_with("Tap pads to play"), "{}", says(&r));
    r.m.ui.record.target = Some(0);
    assert!(says(&r).starts_with("Your take is on A01"), "{}", says(&r));
    r.turn("k1", 2);
    assert!(
        says(&r).starts_with("Tap pads to play"),
        "trimmed: {}",
        says(&r)
    );
}
