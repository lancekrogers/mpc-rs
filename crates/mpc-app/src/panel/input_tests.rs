use egui::{
    Event, Key, Modifiers, MouseWheelSource, MouseWheelUnit, PointerButton, Pos2, Rect,
    TouchDeviceId, TouchId, TouchPhase, pos2, vec2,
};

use super::input::PanelInput;
use super::layout::Layout;
use super::model::{Contact, Light, PanelAction, PanelView};

/// The actions, without the pressure readings that go with each pad press.
fn plain(input: &mut PanelInput, events: &[Event], l: &Layout, v: &PanelView) -> Vec<PanelAction> {
    input
        .handle(events, l, v)
        .into_iter()
        .filter(|a| !matches!(a, PanelAction::Pressure { .. }))
        .collect()
}

fn layout() -> Layout {
    Layout::new(Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 800.0)))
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

fn click(pos: Pos2, pressed: bool) -> Event {
    Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    }
}

fn key(key: Key, pressed: bool, shift: bool) -> Event {
    Event::Key {
        key,
        physical_key: Some(key),
        pressed,
        repeat: false,
        modifiers: Modifiers {
            shift,
            ..Modifiers::NONE
        },
    }
}

fn at(l: &Layout, id: &str) -> Pos2 {
    l.get(id).unwrap().rect.center()
}

#[test]
fn two_fingers_on_two_pads_each_get_their_own_hit_and_release() {
    let l = layout();
    let v = PanelView::default();
    let mut input = PanelInput::default();
    let (a, b) = (l.pad_rect(0).center(), l.pad_rect(15).center());
    let got = plain(
        &mut input,
        &[
            touch(1, TouchPhase::Start, a),
            click(a, true),
            touch(2, TouchPhase::Start, b),
        ],
        &l,
        &v,
    );
    assert!(
        matches!(
            got[0],
            PanelAction::PadDown {
                pad: 0,
                contact: Contact::Touch(1),
                ..
            }
        ),
        "{got:?}"
    );
    assert!(
        matches!(
            got[1],
            PanelAction::PadDown {
                pad: 15,
                contact: Contact::Touch(2),
                ..
            }
        ),
        "{got:?}"
    );
    assert_eq!(
        got.len(),
        2,
        "the mouse emulated from the first finger is ignored"
    );
    assert!(input.pad_held(0) && input.pad_held(15));
    let got = plain(
        &mut input,
        &[
            touch(2, TouchPhase::End, b),
            click(a, false),
            touch(1, TouchPhase::Cancel, a),
        ],
        &l,
        &v,
    );
    assert_eq!(
        got,
        vec![
            PanelAction::PadUp {
                pad: 15,
                contact: Contact::Touch(2)
            },
            PanelAction::PadUp {
                pad: 0,
                contact: Contact::Touch(1)
            },
        ]
    );
    assert!(!input.pad_held(0));
}

#[test]
fn two_fingers_on_one_pad_are_two_hits_and_two_releases() {
    let l = layout();
    let v = PanelView::default();
    let mut input = PanelInput::default();
    input
        .expr
        .set_touch(mpc_core::expression::TouchVelocity::Position);
    let r = l.pad_rect(4);
    let (top, bottom) = (
        pos2(r.center().x, r.top() + 2.0),
        pos2(r.center().x, r.bottom() - 2.0),
    );
    let got = plain(
        &mut input,
        &[
            touch(1, TouchPhase::Start, top),
            touch(2, TouchPhase::Start, bottom),
        ],
        &l,
        &v,
    );
    let vel: Vec<u8> = got
        .iter()
        .map(|a| match a {
            PanelAction::PadDown {
                pad: 4, velocity, ..
            } => *velocity,
            other => panic!("{other:?}"),
        })
        .collect();
    assert!(
        vel[0] > 120 && vel[1] < 50,
        "velocity from where the finger lands: {vel:?}"
    );
    let got = plain(&mut input, &[touch(1, TouchPhase::End, top)], &l, &v);
    assert_eq!(
        got,
        vec![PanelAction::PadUp {
            pad: 4,
            contact: Contact::Touch(1)
        }]
    );
    assert!(input.pad_held(4), "the second finger still holds it");
    let got = plain(&mut input, &[touch(2, TouchPhase::Cancel, bottom)], &l, &v);
    assert_eq!(
        got,
        vec![PanelAction::PadUp {
            pad: 4,
            contact: Contact::Touch(2)
        }]
    );
}

#[test]
fn two_fingers_on_one_button_press_once_and_release_with_the_last() {
    let l = layout();
    let v = PanelView::default();
    let mut input = PanelInput::default();
    let p = at(&l, "erase");
    let got = plain(
        &mut input,
        &[
            touch(1, TouchPhase::Start, p),
            touch(2, TouchPhase::Start, p + vec2(3.0, 0.0)),
        ],
        &l,
        &v,
    );
    assert_eq!(
        got,
        vec![PanelAction::Press {
            control: "erase",
            contact: Contact::Touch(1),
            shift: false
        }]
    );
    assert!(plain(&mut input, &[touch(1, TouchPhase::End, p)], &l, &v).is_empty());
    assert!(input.held("erase"));
    let got = plain(&mut input, &[touch(2, TouchPhase::Cancel, p)], &l, &v);
    assert_eq!(
        got,
        vec![PanelAction::Release {
            control: "erase",
            contact: Contact::Touch(2)
        }]
    );
    assert!(!input.held("erase"));
}

#[test]
fn sliding_off_a_pad_does_not_trigger_another_and_still_releases_the_first() {
    let l = layout();
    let v = PanelView::default();
    let mut input = PanelInput::default();
    let (a, b) = (l.pad_rect(0).center(), l.pad_rect(1).center());
    plain(&mut input, &[touch(1, TouchPhase::Start, a)], &l, &v);
    assert!(plain(&mut input, &[touch(1, TouchPhase::Move, b)], &l, &v).is_empty());
    let got = plain(&mut input, &[touch(1, TouchPhase::End, b)], &l, &v);
    assert_eq!(
        got,
        vec![PanelAction::PadUp {
            pad: 0,
            contact: Contact::Touch(1)
        }]
    );
}

#[test]
fn losing_focus_releases_everything_held() {
    let l = layout();
    let v = PanelView::default();
    let mut input = PanelInput::default();
    plain(
        &mut input,
        &[
            touch(1, TouchPhase::Start, l.pad_rect(2).center()),
            key(Key::Z, true, false),
            click(at(&l, "stop"), true),
        ],
        &l,
        &v,
    );
    let got = plain(&mut input, &[Event::WindowFocused(false)], &l, &v);
    assert_eq!(got.len(), 2, "{got:?}");
    assert!(got.contains(&PanelAction::PadUp {
        pad: 2,
        contact: Contact::Touch(1)
    }));
    assert!(got.contains(&PanelAction::PadUp {
        pad: 0,
        contact: Contact::Key(Key::Z)
    }));
    assert!(
        plain(
            &mut input,
            &[touch(1, TouchPhase::End, l.pad_rect(2).center())],
            &l,
            &v
        )
        .is_empty()
    );
}

#[test]
fn the_mouse_presses_drags_knobs_and_sets_the_fader() {
    let l = layout();
    let v = PanelView::default();
    let mut input = PanelInput::default();
    let k = at(&l, "k2");
    plain(&mut input, &[click(k, true)], &l, &v);
    let got = plain(
        &mut input,
        &[Event::PointerMoved(k - vec2(0.0, 22.0))],
        &l,
        &v,
    );
    assert_eq!(
        got,
        vec![PanelAction::Set {
            control: "k2",
            value: 0.1
        }],
        "a knob drag is an absolute position, 220 points end to end"
    );
    let got = plain(
        &mut input,
        &[Event::PointerMoved(k + vec2(0.0, 300.0)), click(k, false)],
        &l,
        &v,
    );
    assert_eq!(
        got[0],
        PanelAction::Set {
            control: "k2",
            value: 0.0
        },
        "stops at the end of its travel"
    );
    let f = l.get("fader").unwrap().rect;
    let got = plain(
        &mut input,
        &[click(pos2(f.center().x, f.top() + f.height() * 0.25), true)],
        &l,
        &v,
    );
    assert!(
        matches!(got[0], PanelAction::Set { control: "fader", value } if (value - 0.75).abs() < 0.01),
        "{got:?}"
    );
    let got = plain(
        &mut input,
        &[Event::PointerMoved(pos2(f.center().x, f.bottom() + 50.0))],
        &l,
        &v,
    );
    assert_eq!(
        got,
        vec![PanelAction::Set {
            control: "fader",
            value: 0.0
        }]
    );
}

#[test]
fn a_touch_on_the_encoder_pushes_it_and_a_drag_turns_it() {
    let l = layout();
    let v = PanelView::default();
    let mut input = PanelInput::default();
    let e = at(&l, "encoder");
    plain(&mut input, &[touch(4, TouchPhase::Start, e)], &l, &v);
    let got = plain(&mut input, &[touch(4, TouchPhase::End, e)], &l, &v);
    assert_eq!(
        got,
        vec![
            PanelAction::Press {
                control: "encoder",
                contact: Contact::Touch(4),
                shift: false
            },
            PanelAction::Release {
                control: "encoder",
                contact: Contact::Touch(4)
            },
        ]
    );
    plain(&mut input, &[touch(5, TouchPhase::Start, e)], &l, &v);
    let got = plain(
        &mut input,
        &[
            touch(5, TouchPhase::Move, e + vec2(30.0, 0.0)),
            touch(5, TouchPhase::End, e),
        ],
        &l,
        &v,
    );
    assert_eq!(
        got[0],
        PanelAction::Turn {
            control: "encoder",
            steps: 2,
            shift: false
        }
    );
    assert!(
        !got.iter().any(|a| matches!(a, PanelAction::Press { .. })),
        "a turn is not a push"
    );
}

#[test]
fn the_wheel_scrolls_a_list_like_the_arrows_and_raises_a_value_on_scroll_up() {
    let l = layout();
    let wheel_up = Event::MouseWheel {
        unit: MouseWheelUnit::Line,
        delta: vec2(0.0, 1.0),
        phase: TouchPhase::Move,
        source: MouseWheelSource::Unknown,
        modifiers: Modifiers::NONE,
    };
    let up = |list: bool| {
        let v = PanelView {
            rows: list.then_some(super::model::RowKind::Pick),
            ..PanelView::default()
        };
        plain(
            &mut PanelInput::default(),
            &[Event::PointerMoved(at(&l, "encoder")), wheel_up.clone()],
            &l,
            &v,
        )
    };
    let turn = |steps| {
        vec![PanelAction::Turn {
            control: "encoder",
            steps,
            shift: false,
        }]
    };
    assert_eq!(up(false), turn(1), "scroll up raises a value");
    assert_eq!(up(true), turn(-1), "scroll up moves up a list");
    let over_knob_fx = plain(
        &mut PanelInput::default(),
        &[Event::PointerMoved(at(&l, "knobfx")), wheel_up.clone()],
        &l,
        &PanelView::default(),
    );
    let step = vec![PanelAction::Turn {
        control: "knobfx",
        steps: 1,
        shift: false,
    }];
    assert_eq!(
        over_knob_fx, step,
        "the wheel over KNOB FX steps the effect"
    );
}

#[test]
fn the_wheel_turns_what_is_under_the_pointer() {
    let l = layout();
    let v = PanelView::default();
    let mut input = PanelInput::default();
    let wheel = |y: f32| Event::MouseWheel {
        unit: MouseWheelUnit::Line,
        delta: vec2(0.0, y),
        phase: TouchPhase::Move,
        source: MouseWheelSource::Unknown,
        modifiers: Modifiers::NONE,
    };
    let got = plain(
        &mut input,
        &[
            Event::PointerMoved(at(&l, "mainvolume")),
            wheel(2.0),
            wheel(-1.0),
        ],
        &l,
        &v,
    );
    assert_eq!(
        got,
        vec![
            PanelAction::Turn {
                control: "mainvolume",
                steps: 2,
                shift: false
            },
            PanelAction::Turn {
                control: "mainvolume",
                steps: -1,
                shift: false
            },
        ]
    );
    assert!(
        plain(
            &mut input,
            &[Event::PointerMoved(at(&l, "stop")), wheel(3.0)],
            &l,
            &v
        )
        .is_empty()
    );
}

#[test]
fn dead_controls_only_say_so_and_hold_nothing() {
    let l = layout();
    let mut v = PanelView::default();
    v.lights.insert("chop", Light::Dead);
    v.lights.insert("pad3", Light::Dead);
    v.shift = true;
    let mut input = PanelInput::default();
    let got = plain(
        &mut input,
        &[
            touch(1, TouchPhase::Start, at(&l, "chop")),
            touch(2, TouchPhase::Start, l.pad_rect(2).center()),
            key(Key::Num5, true, false),
        ],
        &l,
        &v,
    );
    assert_eq!(
        got,
        vec![
            PanelAction::Dead {
                control: "chop",
                shift: true
            },
            PanelAction::Dead {
                control: "pad3",
                shift: true
            },
            PanelAction::Dead {
                control: "chop",
                shift: true
            },
        ]
    );
    let got = plain(
        &mut input,
        &[
            touch(1, TouchPhase::End, at(&l, "chop")),
            touch(2, TouchPhase::End, l.pad_rect(2).center()),
            key(Key::Num5, false, false),
        ],
        &l,
        &v,
    );
    assert!(got.is_empty(), "{got:?}");
}

#[test]
fn keys_press_and_release_by_key_whatever_shift_does_in_between() {
    let l = layout();
    let v = PanelView::default();
    let mut input = PanelInput::default();
    let got = plain(&mut input, &[key(Key::Z, true, true)], &l, &v);
    assert_eq!(
        got,
        vec![PanelAction::PadDown {
            pad: 0,
            velocity: 100,
            contact: Contact::Key(Key::Z),
            shift: true
        }]
    );
    let got = plain(&mut input, &[key(Key::Z, false, false)], &l, &v);
    assert_eq!(
        got,
        vec![PanelAction::PadUp {
            pad: 0,
            contact: Contact::Key(Key::Z)
        }]
    );
    let mut repeat = key(Key::Z, true, false);
    let got = plain(
        &mut input,
        &[key(Key::Z, true, false), repeat.clone()],
        &l,
        &v,
    );
    assert_eq!(got.len(), 1, "a held key does not hit again");
    if let Event::Key { repeat: r, .. } = &mut repeat {
        *r = true;
    }
    assert!(plain(&mut input, &[repeat], &l, &v).is_empty());
    let got = plain(
        &mut input,
        &[
            key(Key::F10, true, false),
            key(Key::Num1, true, true),
            key(Key::Tab, true, false),
        ],
        &l,
        &v,
    );
    assert_eq!(
        got[0],
        PanelAction::Press {
            control: "seqrecord",
            contact: Contact::Key(Key::F10),
            shift: false
        }
    );
    assert_eq!(
        got[1],
        PanelAction::PadDown {
            pad: 12,
            velocity: 100,
            contact: Contact::Key(Key::Num1),
            shift: true
        }
    );
    assert_eq!(
        got[2],
        PanelAction::Press {
            control: "shift",
            contact: Contact::Key(Key::Tab),
            shift: false
        }
    );
    let got = plain(
        &mut input,
        &[
            key(Key::Y, true, false),
            key(Key::ArrowLeft, true, true),
            key(Key::OpenBracket, true, false),
        ],
        &l,
        &v,
    );
    assert_eq!(
        got,
        vec![
            PanelAction::Turn {
                control: "k1",
                steps: 1,
                shift: false
            },
            PanelAction::Turn {
                control: "encoder",
                steps: -1,
                shift: true
            },
            PanelAction::Turn {
                control: "mainvolume",
                steps: -1,
                shift: false
            },
        ]
    );
}

#[test]
fn sticky_shift_from_the_model_shifts_touches_and_keys() {
    let l = layout();
    let v = PanelView {
        shift: true,
        ..PanelView::default()
    };
    let mut input = PanelInput::default();
    let got = plain(
        &mut input,
        &[
            touch(1, TouchPhase::Start, l.pad_rect(8).center()),
            key(Key::G, true, false),
        ],
        &l,
        &v,
    );
    assert!(matches!(
        got[0],
        PanelAction::PadDown {
            pad: 8,
            shift: true,
            ..
        }
    ));
    assert!(matches!(
        got[1],
        PanelAction::Press {
            control: "loop",
            shift: true,
            ..
        }
    ));
}

#[test]
fn copy_from_the_window_system_is_ctrl_c() {
    let l = layout();
    let mut input = PanelInput::default();
    let got = plain(&mut input, &[Event::Copy], &l, &PanelView::default());
    assert!(
        matches!(
            got[0],
            PanelAction::Press {
                control: "quit",
                ..
            }
        ),
        "{got:?}"
    );
    assert!(
        matches!(
            got[1],
            PanelAction::Release {
                control: "quit",
                ..
            }
        ),
        "{got:?}"
    );
}

#[test]
fn a_push_under_shift_is_a_shifted_push() {
    let l = layout();
    let v = PanelView {
        shift: true,
        ..PanelView::default()
    };
    let mut input = PanelInput::default();
    let e = at(&l, "encoder");
    plain(&mut input, &[touch(1, TouchPhase::Start, e)], &l, &v);
    let got = plain(
        &mut input,
        &[touch(1, TouchPhase::End, e)],
        &l,
        &PanelView::default(),
    );
    assert!(
        matches!(
            got[0],
            PanelAction::Press {
                control: "encoder",
                shift: true,
                ..
            }
        ),
        "{got:?}"
    );
}

#[test]
fn a_pressed_pad_reports_its_pressure_first_and_while_the_mouse_slides_up() {
    let l = layout();
    let v = PanelView::default();
    let mut input = PanelInput::default();
    let r = l.pad_rect(5);
    input.tick(1.0);
    let got = input.handle(&[click(r.center_bottom() - vec2(0.0, 1.0), true)], &l, &v);
    assert!(
        matches!(
            got[..],
            [
                PanelAction::Pressure { pad: 5, .. },
                PanelAction::PadDown { pad: 5, .. }
            ]
        ),
        "{got:?}"
    );
    input.tick(1.1);
    let got = input.handle(&[Event::PointerMoved(r.center_top())], &l, &v);
    assert_eq!(
        got,
        vec![PanelAction::Pressure {
            pad: 5,
            pressure: 1.0
        }]
    );
    let got = input.handle(&[click(r.center_top(), false)], &l, &v);
    assert!(
        matches!(got[..], [PanelAction::PadUp { pad: 5, .. }]),
        "{got:?}"
    );
    input.tick(1.2);
    assert!(
        input
            .handle(&[Event::PointerMoved(r.center())], &l, &v)
            .is_empty(),
        "released"
    );
}

#[test]
fn a_four_finger_chord_and_a_knob_together_on_an_ipad() {
    let l = Layout::new(Rect::from_min_max(pos2(0.0, 32.0), pos2(1210.0, 809.0)));
    let v = PanelView::default();
    let mut input = PanelInput::default();
    let knob = at(&l, "k1");
    let mut down: Vec<Event> = (0..4)
        .map(|p| touch(p + 1, TouchPhase::Start, l.pad_rect(p as usize).center()))
        .collect();
    down.push(touch(9, TouchPhase::Start, knob));
    let got = plain(&mut input, &down, &l, &v);
    let pads = |got: &[PanelAction], want_down: bool| -> Vec<usize> {
        got.iter()
            .filter_map(|a| match a {
                PanelAction::PadDown { pad, .. } if want_down => Some(*pad),
                PanelAction::PadUp { pad, .. } if !want_down => Some(*pad),
                _ => None,
            })
            .collect()
    };
    assert_eq!(pads(&got, true), [0, 1, 2, 3], "{got:?}");
    let drag = [touch(9, TouchPhase::Move, knob - vec2(0.0, 40.0))];
    let got = plain(&mut input, &drag, &l, &v);
    assert!(!got.is_empty(), "the knob turns under a held chord");
    assert!(pads(&got, false).is_empty(), "{got:?}");
    let up: Vec<Event> = (0..4)
        .map(|p| touch(p + 1, TouchPhase::End, l.pad_rect(p as usize).center()))
        .collect();
    let got = plain(&mut input, &up, &l, &v);
    assert_eq!(pads(&got, false), [0, 1, 2, 3], "{got:?}");
}
