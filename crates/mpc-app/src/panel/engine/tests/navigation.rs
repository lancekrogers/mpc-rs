use super::Rig;

use crate::panel::engine::coach;
use crate::panel::engine::menu::{self, ENTRIES};
use crate::panel::engine::screen::{self, ScreenId};
use crate::panel::model::{Light, RowAction};

fn open_menu(r: &mut Rig) {
    r.tap("help");
    assert_eq!(r.m.screen, ScreenId::Menu);
}

fn back_to_main(r: &mut Rig) -> usize {
    let mut steps = 0;
    while r.m.screen != ScreenId::Sample {
        r.tap("back");
        steps += 1;
        assert!(steps <= 3, "no way back from {:?}", r.m.screen);
    }
    steps
}

#[test]
fn every_menu_entry_lands_where_its_buttons_do_and_back_returns() {
    for (i, e) in ENTRIES.iter().enumerate() {
        let mut r = Rig::bundled();
        open_menu(&mut r);
        r.act(crate::panel::model::PanelAction::Row(RowAction::Tap(i)));
        if r.m.screen != ScreenId::Lessons {
            r.act(crate::panel::model::PanelAction::Row(RowAction::Tap(i)));
        }
        if let Some(lands) = e.lands {
            assert_eq!(r.m.screen, lands, "{}", e.name);
        } else {
            assert_ne!(r.m.screen, ScreenId::Menu, "{} closes the menu", e.name);
        }
        back_to_main(&mut r);
    }
}

#[test]
fn a_menu_entry_does_what_the_buttons_do() {
    for (i, e) in ENTRIES.iter().enumerate() {
        let Some(lands) = e.lands else { continue };
        if matches!(
            e.via,
            menu::Via::Import | menu::Via::Share | menu::Via::ResamplePads
        ) {
            continue;
        }
        let mut by_hand = Rig::bundled();
        match e.via {
            menu::Via::Press(id) => by_hand.tap(id),
            menu::Via::Shift(id) => by_hand.shift_tap(id),
            menu::Via::ShiftPad(p) => by_hand.shift_pad(p),
            menu::Via::Learn => by_hand.tap("guide"),
            menu::Via::Import | menu::Via::Share | menu::Via::ResamplePads => unreachable!(),
        }
        assert_eq!(by_hand.m.screen, lands, "{} by hand: {}", e.name, e.combo);
        let mut by_menu = Rig::bundled();
        open_menu(&mut by_menu);
        menu::run(&mut by_menu.m, i);
        assert_eq!(by_menu.m.screen, by_hand.m.screen, "{}", e.name);
    }
}

#[test]
fn every_screen_names_itself_and_reaches_sample_mode_in_three_steps() {
    for (i, e) in ENTRIES.iter().enumerate() {
        let mut r = Rig::bundled();
        open_menu(&mut r);
        menu::run(&mut r.m, i);
        let title = screen::get(r.m.screen).title(&r.m);
        assert!(!title.trim().is_empty(), "{} has a name", e.name);
        let line = coach::line(&r.m).unwrap_or_default();
        assert!(!line.is_empty(), "{} has a coach line", e.name);
        back_to_main(&mut r);
    }
}

#[test]
fn menu_toggles_with_its_button_and_escape_and_shows_the_device_buttons() {
    let mut r = Rig::bundled();
    open_menu(&mut r);
    let rows = menu::rows(&r.m);
    assert_eq!(rows.len(), ENTRIES.len());
    assert!(
        rows.iter()
            .any(|(l, c)| l.contains("Trim") && c == "SHIFT + PAD 13")
    );
    assert!(rows.iter().all(|(_, c)| !c.is_empty()));
    for task in [
        "Play",
        "Record a sample",
        "Edit a sample",
        "Record a sequence",
        "Edit a sequence",
        "Effects",
        "Song",
        "Project & files",
        "Settings",
    ] {
        assert!(rows.iter().any(|(l, _)| l.starts_with(task)), "{task}");
    }
    r.tap("help");
    assert_eq!(r.m.screen, ScreenId::Sample, "MENU again closes it");
    open_menu(&mut r);
    r.tap("back");
    assert_eq!(r.m.screen, ScreenId::Sample, "ESC closes it");
    open_menu(&mut r);
    r.tap("b1");
    assert_eq!(r.m.screen, ScreenId::Sample, "B1 CLOSE");
}

#[test]
fn the_coach_line_follows_sequence_recording_from_armed_to_recording() {
    let mut r = Rig::bundled();
    r.m.session.project.count_in = true;
    r.m.configure();
    let says = |r: &Rig| coach::line(&r.m).unwrap();
    assert!(says(&r).contains("Tap pads to play"), "{}", says(&r));
    r.tap("seq");
    assert!(
        says(&r).contains("PLAY plays it; pads pick"),
        "{}",
        says(&r)
    );
    r.tap("seqrecord");
    r.run(0.02);
    assert!(says(&r).contains("armed - press PLAY"), "{}", says(&r));
    assert!(says(&r).contains("count-in"), "{}", says(&r));
    r.tap("play");
    r.run(0.3);
    assert!(says(&r).starts_with("Count-in"), "{}", says(&r));
    r.run(2.0);
    assert!(says(&r).starts_with("Recording SEQ 1"), "{}", says(&r));
    r.tap("stop");
    r.run(0.05);
    assert!(!says(&r).contains("Recording"), "{}", says(&r));
}

#[test]
fn shift_held_or_latched_is_said_and_the_coach_can_be_turned_off() {
    let mut r = Rig::bundled();
    r.press("shift");
    assert!(coach::line(&r.m).unwrap().starts_with("SHIFT held"));
    r.release("shift");
    assert!(coach::line(&r.m).unwrap().starts_with("SHIFT latched"));
    r.tap("shift");
    r.m.ui.coach_off = true;
    assert_eq!(coach::line(&r.m), None);
    assert_eq!(r.view().coach, None, "nothing drawn");
}

#[test]
fn an_erased_sample_offers_undo_until_the_next_edit() {
    let mut r = Rig::bundled();
    assert!(r.m.kit.pads[2].sample.is_some());
    r.press("erase");
    let held = coach::line(&r.m).unwrap();
    assert!(
        held.starts_with("ERASE: tap a pad to erase its sample"),
        "{held}"
    );
    r.hit(2, 100);
    r.release("erase");
    assert!(
        r.m.kit.pads[2].sample.is_none(),
        "erased at once, as on the device"
    );
    let notice = coach::line(&r.m).unwrap();
    assert!(
        notice.contains("A03 erased") && notice.contains("undo"),
        "{notice}"
    );
    r.tap("coach");
    assert!(r.m.kit.pads[2].sample.is_some(), "the tap undoes it");
    assert!(!coach::line(&r.m).unwrap().contains("erased"));

    r.press("erase");
    r.hit(2, 100);
    r.release("erase");
    r.shift_tap("minus");
    assert!(r.m.kit.pads[2].sample.is_some(), "SHIFT + - still undoes");
    assert!(
        !coach::line(&r.m).unwrap().contains("erased"),
        "and clears it"
    );

    r.press("erase");
    r.hit(2, 100);
    r.release("erase");
    r.press("erase");
    r.hit(3, 100);
    r.release("erase");
    let notice = coach::line(&r.m).unwrap();
    assert!(notice.contains("A04 erased"), "the latest edit: {notice}");
}

#[test]
fn copy_and_erase_say_different_things_while_held() {
    let mut r = Rig::bundled();
    r.press("erase");
    let erase = coach::line(&r.m).unwrap();
    assert!(r.text().contains("ERASE"), "{}", r.text());
    r.release("erase");
    r.press("shift");
    r.press("erase");
    let copy = coach::line(&r.m).unwrap();
    assert_ne!(erase, copy);
    assert!(copy.contains("COPY"), "{copy}");
    r.release("erase");
    r.release("shift");
}

#[test]
fn erase_and_a_pad_while_armed_asks_before_erasing_its_events() {
    let mut r = Rig::bundled();
    r.tap("seqrecord");
    r.tap("play");
    r.run(0.1);
    r.hit(0, 100);
    r.hit(1, 100);
    r.run(0.3);
    r.tap("stop");
    r.run(0.05);
    let before = r.m.session.project.sequences[0].events.len();
    assert_eq!(before, 2);
    r.tap("seqrecord");
    r.run(0.02);
    r.press("erase");
    r.hit(0, 100);
    r.release("erase");
    assert_eq!(
        r.m.session.project.sequences[0].events.len(),
        2,
        "asks first"
    );
    assert_eq!(r.m.ui.erase_events, Some(0), "{}", r.status());
    assert!(
        r.text().contains("Erase Events") && r.text().contains("Pad A01?"),
        "{}",
        r.status()
    );
    assert_eq!(r.tab(0), "CANCEL");
    assert_eq!(r.tab(2), "DO IT");
    r.tap("b3");
    let ev = &r.m.session.project.sequences[0].events;
    assert_eq!(ev.len(), 1);
    assert_eq!(ev[0].pad, 1);
    r.shift_tap("minus");
    assert_eq!(r.m.session.project.sequences[0].events.len(), 2, "undoable");
}

#[test]
fn sample_record_blinks_while_waiting_and_stays_lit_while_recording() {
    use super::record_ui::{fake, feed, wait};
    use mpc_core::record::RecState;
    let (sampling, ctl) = fake(48_000, 1);
    let mut r = Rig::bundled();
    r.m = r.m.with_sampling(sampling);
    r.tap("samplerecord");
    r.turn("k3", 66);
    r.hit(12, 100);
    r.run(0.05);
    let state = |r: &Rig| r.m.sampling.as_ref().unwrap().state();
    assert_eq!(state(&r), RecState::Armed);
    assert_eq!(
        r.view().light("samplerecord"),
        Light::Blink,
        "waiting for sound"
    );
    assert!(
        coach::line(&r.m)
            .unwrap()
            .starts_with("Armed: recording starts above -30 dB")
    );
    assert!(
        r.view().pads[12].flash > 0.0,
        "the pad blinks while waiting"
    );
    feed(&ctl, 9_600, 0.5);
    wait(&mut r, |r| state(r) == RecState::Recording);
    assert_eq!(r.view().light("samplerecord"), Light::Lit, "recording");
    let line = coach::line(&r.m).unwrap();
    assert!(
        line.starts_with("Recording 0:") && line.contains("A13"),
        "{line}"
    );
}
