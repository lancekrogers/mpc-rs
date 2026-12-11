//! Song browsing, SHIFT+PLAY and a song turned into a long sequence.

use super::Rig;
use crate::panel::engine::screen::ScreenId;

fn take(r: &mut Rig, pad: usize) {
    r.tap("seqrecord");
    r.tap("play");
    r.run(0.3);
    r.hit(pad, 110);
    r.run(1.6);
    r.tap("stop");
    r.run(0.05);
}

fn song_of(r: &mut Rig, parts: &[usize]) {
    r.shift_pad(11);
    assert_eq!(r.m.screen, ScreenId::Song);
    for &p in parts {
        r.hit(p, 100);
        r.tap("b3");
    }
    assert_eq!(r.m.session.project.song, parts);
}

fn song_pos(r: &Rig) -> Option<usize> {
    r.m.controller().unwrap().status().song_pos()
}

#[test]
fn the_encoder_browses_the_song_entries() {
    let mut r = Rig::bundled();
    take(&mut r, 0);
    song_of(&mut r, &[0, 1, 2]);
    assert_eq!(r.m.ui.song.cursor, 2, "the last insert is highlighted");
    r.turn("encoder", -1);
    assert_eq!(r.m.ui.song.cursor, 1);
    assert!(r.status().contains("entry 2/3: SEQ 2"), "{}", r.status());
    r.turn("encoder", -5);
    assert_eq!(r.m.ui.song.cursor, 0, "stops at the first entry");
    assert!(r.status().contains("entry 1/3: SEQ 1"), "{}", r.status());
    r.turn("encoder", 2);
    assert_eq!(r.m.ui.song.cursor, 2);
    assert!(r.status().contains("entry 3/3: SEQ 3"), "{}", r.status());
    r.turn("encoder", 4);
    assert_eq!(r.m.ui.song.cursor, 2, "stops at the last entry");
    r.turn("encoder", -2);
    r.tap("b2");
    assert_eq!(
        r.m.session.project.song,
        vec![1, 2],
        "B2 removes the entry the encoder highlighted"
    );
    assert_eq!(r.m.session.project.song.len(), 2);
}

#[test]
fn the_encoder_on_an_empty_song_says_so() {
    let mut r = Rig::bundled();
    r.shift_pad(11);
    r.turn("encoder", 1);
    assert_eq!(r.m.ui.song.cursor, 0);
    assert!(r.status().contains("empty"), "{}", r.status());
}

#[test]
fn shift_play_starts_the_song_from_the_highlighted_entry() {
    let mut r = Rig::bundled();
    take(&mut r, 0);
    r.tap("seq");
    r.hit(1, 100);
    r.run(0.02);
    take(&mut r, 1);
    song_of(&mut r, &[0, 1, 0]);
    r.turn("encoder", -1);
    assert_eq!(r.m.ui.song.cursor, 1);
    r.shift_tap("play");
    r.run(0.1);
    assert!(r.m.t().playing, "{}", r.status());
    assert_eq!(song_pos(&r), Some(1), "starts at the highlight");
    assert!(r.status().contains("from entry 2"), "{}", r.status());
    assert!(r.view().transport.sequence.contains("Song 2"));
    r.run(2.0);
    assert_eq!(song_pos(&r), Some(2), "and goes on to the next");
    r.tap("stop");
    r.run(0.1);
    r.tap("play");
    r.run(0.1);
    assert_eq!(song_pos(&r), Some(0), "plain PLAY starts at the top");
    assert!(r.status().contains("from entry 1"), "{}", r.status());
    r.tap("stop");
    r.run(0.05);
    r.turn("encoder", 5);
    r.shift_tap("play");
    r.run(0.1);
    assert_eq!(song_pos(&r), Some(2), "the last entry");
    r.healthy();
}

#[test]
fn a_song_over_128_bars_becomes_a_sequence_with_a_fixed_length() {
    let mut r = Rig::bundled();
    r.tap("seq");
    r.turn("k1", 10);
    assert_eq!(r.m.session.project.sequences[0].bars, 128);
    song_of(&mut r, &[0, 0]);
    assert_eq!(mpc_core::song::song_bars(&r.m.session.project), 256);
    r.tap("b1");
    r.tap("b3");
    let made = (1..16)
        .find(|&i| r.m.session.project.sequences[i].bars > 128)
        .expect("a new sequence was made");
    assert_eq!(r.m.session.project.sequences[made].bars, 256);
    assert!(r.status().contains("length fixed"), "{}", r.status());
    assert!(
        r.status().contains(&format!("SEQ {}", made + 1)),
        "{}",
        r.status()
    );

    r.tap("seq");
    r.hit(made, 100);
    r.run(0.02);
    assert_eq!(r.m.t().sequence, made);
    let bars = r.m.session.project.sequences[made].bars;
    r.turn("k1", -1);
    assert_eq!(r.m.session.project.sequences[made].bars, bars);
    assert!(r.status().contains("stays"), "{}", r.status());
    r.act(crate::panel::model::PanelAction::Turn {
        control: "k1",
        steps: 1,
        shift: true,
    });
    assert_eq!(
        r.m.session.project.sequences[made].bars, bars,
        "SHIFT+K1 cannot change it either"
    );
    r.hit(0, 100);
    r.run(0.02);
    r.turn("k1", -1);
    assert_eq!(
        r.m.session.project.sequences[0].bars, 64,
        "an ordinary sequence still can"
    );
}

#[test]
fn a_song_of_128_bars_or_fewer_keeps_an_editable_length() {
    let mut r = Rig::bundled();
    r.tap("seq");
    r.turn("k1", 10);
    song_of(&mut r, &[0]);
    r.tap("b1");
    r.tap("b3");
    let made = (1..16)
        .find(|&i| r.m.session.project.sequences[i].bars == 128)
        .expect("a new sequence was made");
    assert!(!r.status().contains("length fixed"), "{}", r.status());
    r.tap("seq");
    r.hit(made, 100);
    r.run(0.02);
    r.turn("k1", -1);
    assert_eq!(r.m.session.project.sequences[made].bars, 64);
}
