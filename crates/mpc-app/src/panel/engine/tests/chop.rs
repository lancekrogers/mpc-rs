use super::{Rig, peak};
use crate::panel::engine::screen::ScreenId;
use crate::panel::gfx;

#[test]
fn chop_slices_the_pad_and_pads_play_and_edit_slices() {
    let mut r = Rig::bundled();
    r.hit(0, 100);
    r.tap("chop");
    assert_eq!(r.m.screen, ScreenId::Chop);
    r.turn("k3", 2);
    let pts = r.m.session.project.pads[0].chop.points.clone();
    assert_eq!(pts.len(), 8, "Regions 8: {pts:?}");
    assert!(r.view().pads[7].lit && !r.view().pads[8].lit);
    r.run(0.5);
    r.hit(3, 120);
    assert!(peak(&r.run(0.05)) > 0.0001, "slice 4 plays");
    assert_eq!(r.m.ui.chop.slice, 3);
    let before = r.m.session.project.pads[0].chop.points[3];
    r.turn("k1", 5);
    assert!(r.m.session.project.pads[0].chop.points[3] > before);
    assert_eq!(
        r.m.session.project.pads[0].chop.kind,
        mpc_core::project::ChopType::Manual,
        "editing makes it Manual"
    );
    r.press("shift");
    r.tap("b2");
    r.release("shift");
    assert_eq!(r.m.session.project.pads[0].chop.points.len(), 9, "split");
    r.press("shift");
    r.tap("b3");
    r.release("shift");
    assert_eq!(r.m.session.project.pads[0].chop.points.len(), 8, "merge");
    r.press("erase");
    r.hit(5, 100);
    r.release("erase");
    assert_eq!(
        r.m.session.project.pads[0].chop.points.len(),
        7,
        "ERASE + pad"
    );
    r.press("shift");
    r.tap("b1");
    r.release("shift");
    assert!(r.status().contains("extracted"), "{}", r.status());
    r.run(0.05);
    let Some(gfx::Screen::Sample(s)) = r.view().gfx else {
        panic!("Chop draws the waveform");
    };
    assert_eq!(s.slices.len(), 7);
    assert!(s.wave.is_some() && s.slice_label.is_some());
    r.healthy();
}
