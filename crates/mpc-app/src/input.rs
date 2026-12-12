use std::collections::BTreeMap;

use egui::{Event, PointerButton, Pos2, Rect, TouchPhase};
use mpc_core::PADS;
use mpc_core::expression::ContactKey;

use crate::expressive::{PadExpression, key_key, mouse_key, touch_key};
use crate::layout::{KEY_VELOCITY, key_pad, pad_at, velocity_at};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    Touch,
    Direct,
    Mouse,
    Key,
}

impl Source {
    pub fn label(self) -> &'static str {
        match self {
            Source::Touch => "touch",
            Source::Direct => "direct",
            Source::Mouse => "mouse",
            Source::Key => "key",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PadHit {
    pub pad: usize,
    pub velocity: u8,
    pub source: Source,
}

/// What the audio side should do, in the order the input arrived.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PadAction {
    Hit { pad: usize, velocity: u8 },
    Release { pad: usize },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LastPress {
    pub source: Source,
    pub touch_id: Option<u64>,
    pub pos: Option<Pos2>,
    pub pad: Option<usize>,
    pub velocity: Option<u8>,
}

/// Turns raw egui events into pad hits and keeps the touch probe's counters.
#[derive(Debug, Default)]
pub struct Probe {
    active: BTreeMap<u64, Pos2>,
    /// The pad each finger, the mouse and each key went down on, released when it lifts.
    held_touch: BTreeMap<u64, usize>,
    held_mouse: Option<usize>,
    actions: Vec<PadAction>,
    pub max_simultaneous: usize,
    pub touch_starts: u64,
    pub touch_cancels: u64,
    pub mouse_presses: u64,
    pub key_presses: u64,
    /// Pointer presses ignored because a finger was down (egui also reports the first finger as a mouse).
    pub pointer_ignored: u64,
    pub hits: u64,
    pub last: Option<LastPress>,
    pub last_touch: Option<LastPress>,
    /// Window touches only track and count; the touchscreen read directly plays the pads.
    pub direct_owns_touch: bool,
    pub expr: PadExpression,
}

impl Probe {
    pub fn with_touch(mode: mpc_core::expression::TouchVelocity) -> Probe {
        let mut p = Probe::default();
        p.expr.set_touch(mode);
        p
    }

    pub fn active_touches(&self) -> usize {
        self.active.len()
    }

    /// Hits and releases since the last call, in input order.
    pub fn take_actions(&mut self) -> Vec<PadAction> {
        std::mem::take(&mut self.actions)
    }

    pub fn active_positions(&self) -> impl Iterator<Item = (u64, Pos2)> + '_ {
        self.active.iter().map(|(id, p)| (*id, *p))
    }

    pub fn handle(&mut self, events: &[Event], rects: &[Rect; PADS]) -> Vec<PadHit> {
        let mut hits = Vec::new();
        let mut touched_this_frame = false;
        for event in events {
            match event {
                Event::Touch {
                    device_id,
                    id,
                    phase,
                    pos,
                    force,
                } => {
                    touched_this_frame = true;
                    let key = touch_key(device_id.0, id.0);
                    let force = force.map(f64::from);
                    match phase {
                        TouchPhase::Start => {
                            self.active.insert(id.0, *pos);
                            self.touch_starts += 1;
                            self.max_simultaneous = self.max_simultaneous.max(self.active.len());
                            let press = self.press(
                                Source::Touch,
                                Some(id.0),
                                (key, force),
                                *pos,
                                rects,
                                &mut hits,
                            );
                            if let Some(pad) = press.pad
                                && !self.direct_owns_touch
                            {
                                self.held_touch.insert(id.0, pad);
                            }
                            self.last_touch = Some(press);
                        }
                        TouchPhase::Move => {
                            if let Some(p) = self.active.get_mut(&id.0) {
                                *p = *pos;
                            }
                            self.expr.moved(key, *pos, force, None);
                        }
                        TouchPhase::End | TouchPhase::Cancel => {
                            self.active.remove(&id.0);
                            self.expr.up(key);
                            if let Some(pad) = self.held_touch.remove(&id.0) {
                                self.actions.push(PadAction::Release { pad });
                            }
                            if *phase == TouchPhase::Cancel {
                                self.touch_cancels += 1;
                            }
                        }
                    }
                }
                Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed: true,
                    ..
                } => {
                    if touched_this_frame || !self.active.is_empty() {
                        self.pointer_ignored += 1;
                    } else {
                        self.mouse_presses += 1;
                        let press = self.press(
                            Source::Mouse,
                            None,
                            (mouse_key(), None),
                            *pos,
                            rects,
                            &mut hits,
                        );
                        self.held_mouse = press.pad;
                    }
                }
                Event::PointerButton {
                    button: PointerButton::Primary,
                    pressed: false,
                    ..
                } => {
                    self.expr.up(mouse_key());
                    if let Some(pad) = self.held_mouse.take() {
                        self.actions.push(PadAction::Release { pad });
                    }
                }
                Event::PointerMoved(pos) if self.held_mouse.is_some() => {
                    self.expr.moved(mouse_key(), *pos, None, None);
                }
                Event::Key {
                    key,
                    pressed: false,
                    ..
                } => {
                    if let Some(pad) = key_pad(*key) {
                        self.expr.up(key_key(*key));
                        self.actions.push(PadAction::Release { pad });
                    }
                }
                Event::Key {
                    key,
                    pressed: true,
                    repeat: false,
                    modifiers,
                    ..
                } if !modifiers.command
                    && !modifiers.ctrl
                    && !modifiers.alt
                    && !modifiers.shift =>
                {
                    if let Some(pad) = key_pad(*key) {
                        self.key_presses += 1;
                        let velocity = self.expr.press(key_key(*key), pad, KEY_VELOCITY).velocity;
                        self.record(LastPress {
                            source: Source::Key,
                            touch_id: None,
                            pos: None,
                            pad: Some(pad),
                            velocity: Some(velocity),
                        });
                        hits.push(PadHit {
                            pad,
                            velocity,
                            source: Source::Key,
                        });
                        self.actions.push(PadAction::Hit { pad, velocity });
                    }
                }
                _ => {}
            }
        }
        self.hits += hits.len() as u64;
        hits
    }

    fn press(
        &mut self,
        source: Source,
        touch_id: Option<u64>,
        (key, force): (ContactKey, Option<f64>),
        pos: Pos2,
        rects: &[Rect; PADS],
        hits: &mut Vec<PadHit>,
    ) -> LastPress {
        let pad = pad_at(rects, pos);
        let plays = !(source == Source::Touch && self.direct_owns_touch);
        let velocity = pad.map(|p| {
            if plays {
                self.expr.down(key, p, rects[p], pos, force, None).velocity
            } else {
                velocity_at(rects[p], pos)
            }
        });
        if let (Some(pad), Some(velocity)) = (pad, velocity)
            && plays
        {
            hits.push(PadHit {
                pad,
                velocity,
                source,
            });
            self.actions.push(PadAction::Hit { pad, velocity });
        }
        let press = LastPress {
            source,
            touch_id,
            pos: Some(pos),
            pad,
            velocity,
        };
        self.record(press);
        press
    }

    fn record(&mut self, press: LastPress) {
        self.last = Some(press);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::pad_rects;
    use egui::{Key, Modifiers, TouchDeviceId, TouchId, pos2, vec2};

    fn rects() -> [Rect; PADS] {
        pad_rects(Rect::from_min_size(pos2(0.0, 0.0), vec2(400.0, 400.0)), 0.0)
    }

    fn touch(id: u64, phase: TouchPhase, pos: Pos2) -> Event {
        Event::Touch {
            device_id: TouchDeviceId(1),
            id: TouchId(id),
            phase,
            pos,
            force: None,
        }
    }

    fn button(pos: Pos2, pressed: bool) -> Event {
        Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        }
    }

    fn releases(p: &mut Probe) -> Vec<usize> {
        p.take_actions()
            .into_iter()
            .filter_map(|a| match a {
                PadAction::Release { pad } => Some(pad),
                PadAction::Hit { .. } => None,
            })
            .collect()
    }

    fn key(key: Key, repeat: bool) -> Event {
        Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat,
            modifiers: Modifiers::NONE,
        }
    }

    #[test]
    fn each_finger_hits_its_own_pad_and_the_emulated_mouse_is_ignored() {
        let mut p = Probe::default();
        p.expr
            .set_touch(mpc_core::expression::TouchVelocity::Position);
        let a = pos2(50.0, 380.0);
        let b = pos2(350.0, 20.0);
        let hits = p.handle(
            &[
                touch(7, TouchPhase::Start, a),
                Event::PointerMoved(a),
                button(a, true),
                touch(9, TouchPhase::Start, b),
            ],
            &rects(),
        );
        assert_eq!(hits.len(), 2);
        assert_eq!((hits[0].pad, hits[0].source), (0, Source::Touch));
        assert_eq!((hits[1].pad, hits[1].source), (15, Source::Touch));
        assert!(hits[1].velocity > 100 && hits[0].velocity < 60);
        assert_eq!(p.active_touches(), 2);
        assert_eq!(p.max_simultaneous, 2);
        assert_eq!(p.pointer_ignored, 1);
        assert_eq!(p.mouse_presses, 0);
        let last = p.last_touch.unwrap();
        assert_eq!((last.touch_id, last.pad), (Some(9), Some(15)));

        let hits = p.handle(
            &[
                touch(7, TouchPhase::End, a),
                button(a, false),
                touch(9, TouchPhase::Cancel, b),
            ],
            &rects(),
        );
        assert!(hits.is_empty());
        assert_eq!(
            releases(&mut p),
            vec![0, 15],
            "each finger lets go of its pad"
        );
        assert_eq!(p.active_touches(), 0);
        assert_eq!(p.touch_cancels, 1);
        assert_eq!(p.max_simultaneous, 2);
    }

    #[test]
    fn a_mouse_click_hits_when_no_finger_is_down() {
        let mut p = Probe::default();
        let hits = p.handle(
            &[
                button(pos2(150.0, 250.0), true),
                button(pos2(150.0, 250.0), false),
            ],
            &rects(),
        );
        assert_eq!(
            hits,
            vec![PadHit {
                pad: 5,
                velocity: hits[0].velocity,
                source: Source::Mouse
            }]
        );
        assert_eq!(p.last.unwrap().source, Source::Mouse);
        assert_eq!(releases(&mut p), vec![5]);
        assert!(
            p.handle(&[button(pos2(-10.0, 0.0), true)], &rects())
                .is_empty()
        );
        assert_eq!(p.last.unwrap().pad, None);
    }

    #[test]
    fn keys_hit_on_press_and_not_on_repeat() {
        let mut p = Probe::default();
        let hits = p.handle(
            &[
                key(Key::Z, false),
                key(Key::Z, true),
                key(Key::Num4, false),
                key(Key::P, false),
            ],
            &rects(),
        );
        assert_eq!(hits.iter().map(|h| h.pad).collect::<Vec<_>>(), vec![0, 15]);
        assert!(
            hits.iter()
                .all(|h| h.velocity == KEY_VELOCITY && h.source == Source::Key)
        );
        assert_eq!(p.key_presses, 2);
        let up = Event::Key {
            key: Key::Z,
            physical_key: None,
            pressed: false,
            repeat: false,
            modifiers: Modifiers::NONE,
        };
        p.handle(&[up], &rects());
        assert_eq!(releases(&mut p), vec![0]);
    }

    #[test]
    fn a_tap_that_starts_and_ends_in_one_frame_still_counts_once() {
        let mut p = Probe::default();
        let a = pos2(150.0, 150.0);
        let hits = p.handle(
            &[
                touch(1, TouchPhase::Start, a),
                button(a, true),
                touch(1, TouchPhase::End, a),
                button(a, false),
            ],
            &rects(),
        );
        assert_eq!(hits.len(), 1);
        assert_eq!(
            releases(&mut p),
            vec![hits[0].pad],
            "the emulated mouse release is not a second one"
        );
        assert_eq!(p.active_touches(), 0);
        assert_eq!(p.max_simultaneous, 1);
    }

    #[test]
    fn a_release_and_a_new_hit_on_one_pad_keep_their_order() {
        let mut p = Probe::default();
        let a = pos2(150.0, 150.0);
        p.handle(&[touch(1, TouchPhase::Start, a)], &rects());
        p.take_actions();
        p.handle(
            &[touch(1, TouchPhase::End, a), touch(2, TouchPhase::Start, a)],
            &rects(),
        );
        let actions = p.take_actions();
        assert!(matches!(actions[0], PadAction::Release { .. }));
        assert!(matches!(actions[1], PadAction::Hit { .. }));
        assert_eq!(actions.len(), 2);
    }
}
