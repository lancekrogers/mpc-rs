//! A pad hit that cannot sound says why on the status line, once per cause.

use super::Rig;
use crate::panel::PanelModel;

fn empty_pad(r: &mut Rig) -> usize {
    r.m.kit.pads[15].sample = None;
    15
}

fn sounding_pad(r: &Rig) -> usize {
    (0..16).find(|&p| r.m.kit.pads[p].sample.is_some()).unwrap()
}

#[test]
fn each_cause_is_said_once_until_a_hit_sounds() {
    let mut r = Rig::bundled();
    let empty = empty_pad(&mut r);
    r.hit(empty, 100);
    assert!(r.status().contains("is empty"), "{}", r.status());
    r.m.session.message.clear();
    r.hit(empty, 100);
    assert_eq!(r.status(), "", "said once");

    let pad = sounding_pad(&r);
    r.hit(pad, 100);
    assert!(r.status().contains("vel 100"), "{}", r.status());
    r.hit(empty, 100);
    assert!(
        r.status().contains("is empty"),
        "said again after a hit sounded"
    );

    r.m.session.project.main_volume = 0.0;
    r.hit(pad, 100);
    assert!(r.status().contains("MAIN VOLUME"), "{}", r.status());

    r.m.session.project.main_volume = 1.0;
    r.m.edit_pad(pad, |p| p.mute = true);
    r.hit(pad, 100);
    assert!(r.status().contains("is muted"), "{}", r.status());
}

#[test]
fn an_output_that_stopped_pulling_audio_is_named() {
    let mut r = Rig::bundled();
    let pad = sounding_pad(&r);
    r.run(0.05);
    r.hit(pad, 100);
    assert!(r.status().contains("vel 100"), "{}", r.status());
    r.now += 2.0;
    r.m.tick(r.now);
    r.hit(pad, 100);
    assert!(
        r.status().contains("audio output stopped"),
        "{}",
        r.status()
    );
    r.run(0.05);
    r.hit(pad, 100);
    assert!(
        r.status().contains("vel 100"),
        "running again: {}",
        r.status()
    );
}
