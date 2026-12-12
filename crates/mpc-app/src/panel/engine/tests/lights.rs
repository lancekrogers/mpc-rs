//! Button lights, icons and the colours the panel draws from engine state.

use super::screen::ScreenId;
use super::tests::Rig;
use crate::panel::gfx;
use crate::panel::model::{Light, PanelAction, Tone};

fn sample_screen(r: &Rig) -> gfx::SampleScreen {
    match r.view().gfx {
        Some(gfx::Screen::Sample(s)) => s,
        other => panic!("{other:?}"),
    }
}

fn sequence_screen(r: &Rig) -> gfx::SequenceScreen {
    match r.view().gfx {
        Some(gfx::Screen::Sequence(s)) => s,
        other => panic!("{other:?}"),
    }
}

#[test]
fn buttons_with_nothing_to_do_are_dark_and_shift_shows_its_functions() {
    let mut r = Rig::bundled();
    r.tap("sample");
    let v = r.view();
    for id in ["chop", "loop", "16levels", "k1", "k2", "k3", "encoder"] {
        assert_ne!(v.light(id), Light::Dead, "{id} works in Sample Mode");
    }
    assert_eq!(v.light("sample"), Light::Lit);
    r.tap("seq");
    let v = r.view();
    for id in ["chop", "loop", "16levels"] {
        assert_eq!(v.light(id), Light::Dead, "{id} is dark outside Sample Mode");
    }
    assert_eq!(v.light("seq"), Light::Lit);
    assert_eq!(v.light("sample"), Light::On, "available, not in effect");
    r.shift_pad(7);
    assert_eq!(r.m.screen, ScreenId::MidiConfig);
    let v = r.view();
    let dark: Vec<_> = ["k1", "k2", "k3", "b1", "b2", "b3"]
        .into_iter()
        .filter(|id| v.light(id) == Light::Dead)
        .collect();
    assert!(
        !dark.is_empty(),
        "MIDI Config leaves controls without a job"
    );

    r.tap("sample");
    r.press("shift");
    let v = r.view();
    assert!(v.shift, "the panel draws SHIFT's functions");
    assert_eq!(v.light("shift"), Light::Lit);
    r.release("shift");
    assert!(r.view().shift, "a tap on its own latches SHIFT");
    r.tap("shift");
    assert!(!r.view().shift);
    assert_eq!(r.view().light("shift"), Light::On);
}

#[test]
fn the_knob_row_marks_pages_that_have_shift_parameters() {
    let mut r = Rig::bundled();
    r.tap("seq");
    let s = sequence_screen(&r);
    assert!(s.params.shift, "Sequence Mode has TIME SIG under SHIFT");
    r.tap("sample");
    let pages: Vec<bool> = (0..4)
        .map(|_| {
            let s = sample_screen(&r).params.shift;
            r.tap("b1");
            s
        })
        .collect();
    assert!(pages.contains(&true), "{pages:?}");
}

#[test]
fn the_16_levels_icon_follows_the_setting() {
    let mut r = Rig::bundled();
    r.tap("sample");
    assert!(!sample_screen(&r).icons.levels);
    r.tap("16levels");
    assert_eq!(r.view().light("16levels"), Light::Lit);
    r.tap("sample");
    assert!(sample_screen(&r).icons.levels, "on: the icon shows");
    r.tap("16levels");
    r.tap("sample");
    assert!(!sample_screen(&r).icons.levels);
}

#[test]
fn in_mute_mode_muted_pads_are_red_and_the_rest_yellow() {
    let mut r = Rig::bundled();
    r.tap("mute");
    r.hit(2, 100);
    let v = r.view();
    assert!(v.pads[2].muted);
    assert_eq!(v.pads[2].color, Tone::Red);
    for i in [0, 1, 3, 15] {
        assert_eq!(v.pads[i].color, Tone::Yellow, "pad {i}");
    }
    r.hit(2, 100);
    assert_eq!(r.view().pads[2].color, Tone::Yellow, "unmuted");
}

#[test]
fn the_sequence_display_shows_tempo_time_signature_metronome_and_count_in() {
    let mut r = Rig::bundled();
    r.tap("seq");
    let s = sequence_screen(&r);
    let p = &r.m.session.project;
    assert_eq!(s.time_sig, format!("{}/{}", p.time_sig[0], p.time_sig[1]));
    let (metronome, count_in, bpm) = (s.metronome.clone(), s.count_in, s.bpm);
    assert!(bpm > 0.0);

    r.act(PanelAction::Turn {
        control: "k2",
        steps: 1,
        shift: true,
    });
    let p = &r.m.session.project;
    let s = sequence_screen(&r);
    assert_eq!(s.time_sig, format!("{}/{}", p.time_sig[0], p.time_sig[1]));

    r.shift_tap("taptempo");
    r.tap("seq");
    assert_ne!(sequence_screen(&r).metronome, metronome, "SHIFT+TAP TEMPO");
    r.shift_pad(3);
    r.tap("seq");
    assert_eq!(
        sequence_screen(&r).count_in,
        !count_in,
        "SHIFT+pad 4: count-in"
    );
    assert_eq!(sequence_screen(&r).bpm, bpm);
    assert_eq!(bpm, r.m.session.project.bpm);
}

#[test]
fn the_pads_dim_while_a_pop_up_asks_and_stay_lit_while_they_are_the_answer() {
    let mut r = Rig::bundled();
    assert!(!r.view().pads_dim);
    r.tap("seqrecord");
    r.run(0.02);
    r.press("erase");
    r.hit(1, 100);
    r.release("erase");
    assert!(r.m.ui.erase_events.is_some(), "{}", r.status());
    let asking = r.view();
    assert!(asking.pads_dim, "Erase Events? dims the pads");
    r.tap("b1");
    assert!(!r.view().pads_dim, "answered: lit again");
    r.tap("seqrecord");
    r.press("erase");
    assert!(
        !r.view().pads_dim,
        "ERASE held: the pads are what it erases"
    );
    r.release("erase");
    r.press("taptempo");
    assert!(
        !r.view().pads_dim,
        "the tempo pop-up leaves the pads playable"
    );
    r.release("taptempo");

    let size = [1280.0, 800.0];
    let layout = crate::panel::layout::Layout::new(egui::Rect::from_min_size(
        egui::Pos2::ZERO,
        egui::vec2(size[0], size[1]),
    ));
    let pad = layout.pad_rect(10);
    let at = pad.left_top() + egui::vec2(pad.width() * 0.1, pad.height() * 0.45);
    let lum = |v: crate::panel::model::PanelView| {
        let mut panel = crate::panel::Panel::new(super::tests::sheets::Frozen(v));
        let (c, _) = crate::panel::render::render(&mut panel, size, 1.0, &[]);
        c.rgb(at.x as usize, at.y as usize)
            .iter()
            .map(|&x| u32::from(x))
            .sum::<u32>()
    };
    let mut lit = asking.clone();
    lit.pads_dim = false;
    assert!(lum(asking) * 2 < lum(lit), "drawn dim");
}
