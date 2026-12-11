use super::{RATE, Rig, peak, scratch};
use crate::panel::engine::screen::ScreenId;
use crate::session::Session;
use mpc_core::export::{RenderOptions, render};
use mpc_core::sample_file::encode_wav24;

fn take(r: &mut Rig, hits: &[(usize, u8, f64)]) {
    r.tap("seqrecord");
    r.tap("play");
    let mut at = 0.0;
    for &(pad, vel, when) in hits {
        r.run(when - at);
        at = when;
        r.hit(pad, vel);
    }
    r.run(2.0 - at - 0.03);
    r.tap("stop");
    r.run(0.05);
}

#[test]
fn make_a_song_from_pads_and_export_it_as_the_core_renders_it() {
    let dir = scratch("make-a-song");
    let mut r = Rig::project(&dir, true);
    take(
        &mut r,
        &[(0, 120, 0.0), (1, 100, 0.5), (0, 90, 1.0), (1, 127, 1.5)],
    );
    r.tap("seq");
    r.hit(1, 100);
    r.run(0.02);
    assert_eq!(r.m.t().sequence, 1);
    take(&mut r, &[(2, 110, 0.25), (3, 80, 0.75), (2, 100, 1.25)]);
    assert_eq!(r.m.session.project.sequences[0].events.len(), 4);
    assert_eq!(r.m.session.project.sequences[1].events.len(), 3);

    r.shift_pad(11);
    assert_eq!(r.m.screen, ScreenId::Song);
    for pad in [0, 1, 0] {
        r.hit(pad, 100);
        r.tap("b3");
    }
    assert_eq!(r.m.session.project.song, vec![0, 1, 0]);
    assert!(r.view().pads[0].lit && r.view().pads[1].lit && !r.view().pads[2].lit);
    r.tap("minus");
    r.tap("b2");
    assert_eq!(
        r.m.session.project.song,
        vec![0, 0],
        "B2 removes the highlight"
    );
    r.shift_tap("minus");
    assert_eq!(r.m.session.project.song, vec![0, 1, 0], "undo");

    r.tap("play");
    r.run(0.1);
    assert_eq!(r.m.controller().unwrap().status().song_pos(), Some(0));
    let playing = r.run(2.5);
    assert!(peak(&playing) > 0.05);
    assert_eq!(r.m.controller().unwrap().status().song_pos(), Some(1));
    r.tap("stop");
    r.run(0.05);

    r.tap("b1");
    assert!(r.text().contains("audio mixdown"), "{}", r.text());
    r.tap("b1");
    assert!(r.status().contains("cancelled"));
    r.tap("b1");
    r.tap("b2");
    assert_eq!(r.m.screen, ScreenId::Name);
    r.press("shift");
    r.tap("b2");
    r.release("shift");
    for _ in 0..13 {
        r.turn("encoder", 1);
    }
    r.tap("encoder");
    r.turn("encoder", -13);
    r.tap("b3");
    assert_eq!(r.m.screen, ScreenId::Song);
    r.finish_export();
    assert!(r.status().contains("song exported"), "{}", r.status());
    let path = r.m.ui.song.exported.clone().unwrap();
    assert_eq!(
        path,
        dir.join("recordings/m0.wav"),
        "name typed with the encoder"
    );
    let written = std::fs::read(&path).unwrap();

    r.m.closing();
    assert!(!r.m.session.dirty);
    let (again, kit) = Session::open(&dir).unwrap();
    assert_eq!(again.project.song, vec![0, 1, 0]);
    assert_eq!(
        again.project.sequences[1].events,
        r.m.session.project.sequences[1].events
    );
    let out = render(kit, &again.project, RenderOptions::song(), RATE, None);
    assert_eq!(
        written,
        encode_wav24(RATE, &out.l, &out.r),
        "the export is the core's render of the saved project"
    );
    r.healthy();
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn song_to_sequence_and_an_empty_song_says_why() {
    let mut r = Rig::bundled();
    r.shift_pad(11);
    r.tap("play");
    assert!(r.status().contains("song is empty"), "{}", r.status());
    r.tap("b1");
    assert!(r.status().contains("nothing to export"));
    r.tap("sample");
    take(&mut r, &[(0, 100, 0.2)]);
    r.shift_pad(11);
    r.hit(0, 100);
    r.tap("b3");
    r.tap("b3");
    r.tap("b1");
    r.tap("b3");
    let s = &r.m.session.project.sequences[1];
    assert_eq!(s.bars, 2, "{}", r.status());
    assert_eq!(s.events.len(), 2);
    r.tap("b1");
    r.tap("b2");
    assert!(
        r.status().contains("needs a project folder"),
        "{}",
        r.status()
    );
}
