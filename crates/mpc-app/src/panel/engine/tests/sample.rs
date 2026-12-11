use super::{Rig, peak, scratch};
use crate::panel::gfx;
use crate::panel::model::{Light, PanelAction};

#[test]
fn sample_pages_cycle_on_b_buttons_and_knobs_edit_the_pad_live() {
    let mut r = Rig::bundled();
    r.hit(0, 100);
    let loud = peak(&r.run(0.1));
    assert_eq!(r.tab(0), "TRIM");
    r.tap("b1");
    assert_eq!(r.tab(0), "MIX");
    r.turn("k1", -20);
    assert_eq!(r.m.pad(0).volume_db, -20.0);
    assert_eq!(
        r.m.session.project.pads[0].params.volume_db, -20.0,
        "saved with the project"
    );
    r.run(0.3);
    r.hit(0, 100);
    let quiet = peak(&r.run(0.1));
    assert!(quiet < loud * 0.2, "{quiet} vs {loud}");
    r.press("shift");
    assert_eq!(r.view().dials["k2"].label, "KIT VOL");
    r.now += 1.0;
    r.release("shift");
    assert!(!r.view().shift, "a long hold does not latch");
    r.tap("b2");
    assert_eq!(r.tab(1), "TUNE");
    r.turn("k3", 1);
    assert_eq!(
        r.m.pad(0).warp,
        mpc_core::Warp::Percent(50.0),
        "{} {:?}",
        r.status(),
        r.m.ui.sample
    );
    r.turn("k1", 3);
    assert_eq!(r.m.pad(0).semi, 3.0);
    r.tap("b2");
    assert_eq!(r.tab(1), "PLAY");
    r.tap("b3");
    r.turn("k1", -40);
    assert_eq!(r.m.pad(0).cutoff, 87.0);
    r.tap("encoder");
    r.tap("plus");
    assert_eq!(r.m.pad(0).reso, 1.0, "push picks K2; + nudges it");
    r.healthy();
}

#[test]
fn trim_page_moves_start_end_with_loop_lock_and_zoom() {
    let mut r = Rig::bundled();
    r.hit(1, 100);
    r.turn("k1", 10);
    let p = r.m.pad(1).clone();
    assert!(p.start > 0.09 && p.start < 0.11, "{}", p.start);
    assert!(p.loop_lock, "Loop Lock is on for a new pad");
    assert_eq!(p.loop_point, p.start, "the loop follows Start");
    r.press("shift");
    r.tap("b1");
    r.turn("k1", 10);
    r.release("shift");
    assert!(!r.m.pad(1).loop_lock);
    assert_eq!(r.m.ui.sample.zoom[0], 20.0);
    let Some(gfx::Screen::Sample(s)) = r.view().gfx else {
        panic!("Sample Mode draws the waveform");
    };
    assert_eq!(s.zoom[0], 20.0);
    assert!(!s.icons.looped);
    assert_eq!(s.start, r.m.pad(1).start);
    r.turn("k2", -30);
    assert!(r.m.pad(1).end < 0.75);
    r.tap("loop");
    assert!(r.m.pad(1).looping);
    assert_eq!(r.view().light("loop"), Light::Lit);
    assert!(r.text().contains("looped: true"), "{}", r.text());
}

#[test]
fn trim_sample_writes_a_new_file_and_main_volume_scales_the_output() {
    let dir = scratch("trim");
    let mut r = Rig::project(&dir, false);
    r.hit(0, 100);
    r.turn("k1", 20);
    r.shift_pad(12);
    assert!(r.status().contains("TRIM SAMPLE"), "{}", r.status());
    let p = r.m.pad(0);
    assert_eq!((p.start, p.end), (0.0, 1.0));
    assert!(
        std::fs::read_dir(dir.join("samples")).unwrap().any(|e| e
            .unwrap()
            .file_name()
            .to_string_lossy()
            .contains("trim"))
    );
    r.run(0.3);
    r.hit(0, 127);
    let full = peak(&r.run(0.1));
    r.act(PanelAction::Set {
        control: "mainvolume",
        value: 0.25,
    });
    r.run(0.3);
    r.hit(0, 127);
    let quarter = peak(&r.run(0.1));
    assert!(quarter < full * 0.5 && quarter > 0.0, "{quarter} vs {full}");
    assert_eq!(r.m.session.project.main_volume, 0.25);
    r.healthy();
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn sixteen_levels_and_full_level_play_the_selected_pad() {
    let mut r = Rig::bundled();
    r.hit(2, 100);
    r.tap("16levels");
    assert_eq!(r.view().light("16levels"), Light::Lit);
    assert_eq!(
        r.view().pads[9].name,
        r.view().pads[0].name,
        "every pad plays the source"
    );
    r.hit(0, 127);
    let low = peak(&r.run(0.1));
    r.run(0.4);
    r.hit(15, 127);
    let high = peak(&r.run(0.1));
    assert!(high > low * 1.5, "velocity levels: {low} {high}");
    r.tap("16levels");
    r.shift_pad(0);
    r.run(0.4);
    r.hit(2, 10);
    assert!(peak(&r.run(0.1)) > 0.05, "full level ignores velocity");
}

#[test]
fn meters_follow_the_output_and_hold_the_peak() {
    let mut r = Rig::bundled();
    assert_eq!(r.view().meters.left, 0.0);
    r.hit(0, 127);
    r.run(0.05);
    let v = r.view().meters;
    assert!(v.left > 0.1 && v.right > 0.1, "{v:?}");
    r.run(1.0);
    let later = r.view().meters;
    assert!(later.left < v.left, "decays");
    assert!(later.hold_left >= later.left);
}
