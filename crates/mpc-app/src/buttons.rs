use std::collections::BTreeMap;

use egui::{Event, PointerButton, Rect, TouchPhase};

/// A press or let-go on one of the on-screen buttons, by index.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Press {
    Down(usize),
    Up(usize),
}

/// Hit-tests raw touches and the mouse against button rectangles. Each finger presses its own
/// button and holds it until lifted; the mouse egui emulates from the first finger is ignored,
/// as on the pads.
#[derive(Debug, Default)]
pub struct Buttons {
    touches: BTreeMap<u64, Option<usize>>,
    mouse: Option<usize>,
}

impl Buttons {
    pub fn handle(&mut self, events: &[Event], rects: &[Rect]) -> Vec<Press> {
        let mut out = Vec::new();
        let mut touched = false;
        let hit = |pos| rects.iter().position(|r: &Rect| r.contains(pos));
        for event in events {
            match event {
                Event::Touch { id, phase, pos, .. } => {
                    touched = true;
                    match phase {
                        TouchPhase::Start => {
                            let b = hit(*pos);
                            if let Some(b) = b {
                                out.push(Press::Down(b));
                            }
                            self.touches.insert(id.0, b);
                        }
                        TouchPhase::End | TouchPhase::Cancel => {
                            if let Some(Some(b)) = self.touches.remove(&id.0) {
                                out.push(Press::Up(b));
                            }
                        }
                        TouchPhase::Move => {}
                    }
                }
                Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    ..
                } => {
                    if *pressed {
                        if touched || !self.touches.is_empty() {
                            continue;
                        }
                        self.mouse = hit(*pos);
                        if let Some(b) = self.mouse {
                            out.push(Press::Down(b));
                        }
                    } else if let Some(b) = self.mouse.take() {
                        out.push(Press::Up(b));
                    }
                }
                _ => {}
            }
        }
        out
    }
}

/// `n` buttons side by side across `area`, with `gap` between them.
pub fn row(area: Rect, n: usize, gap: f32) -> Vec<Rect> {
    if n == 0 {
        return Vec::new();
    }
    let w = ((area.width() - gap * (n - 1) as f32) / n as f32).max(0.0);
    (0..n)
        .map(|i| {
            let x = area.left() + i as f32 * (w + gap);
            Rect::from_min_max(egui::pos2(x, area.top()), egui::pos2(x + w, area.bottom()))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Modifiers, TouchDeviceId, TouchId, pos2, vec2};

    fn touch(id: u64, phase: TouchPhase, x: f32) -> Event {
        Event::Touch {
            device_id: TouchDeviceId(1),
            id: TouchId(id),
            phase,
            pos: pos2(x, 10.0),
            force: None,
        }
    }

    fn mouse(x: f32, pressed: bool) -> Event {
        Event::PointerButton {
            pos: pos2(x, 10.0),
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        }
    }

    #[test]
    fn fingers_and_the_mouse_press_and_hold_buttons() {
        let rects = row(
            Rect::from_min_size(pos2(0.0, 0.0), vec2(300.0, 20.0)),
            3,
            0.0,
        );
        let mut b = Buttons::default();
        let got = b.handle(
            &[
                touch(1, TouchPhase::Start, 50.0),
                mouse(50.0, true),
                touch(2, TouchPhase::Start, 250.0),
            ],
            &rects,
        );
        assert_eq!(
            got,
            vec![Press::Down(0), Press::Down(2)],
            "emulated mouse ignored"
        );
        let got = b.handle(
            &[
                touch(1, TouchPhase::End, 50.0),
                mouse(50.0, false),
                touch(2, TouchPhase::Cancel, 250.0),
            ],
            &rects,
        );
        assert_eq!(got, vec![Press::Up(0), Press::Up(2)]);
        let got = b.handle(&[mouse(150.0, true)], &rects);
        assert_eq!(got, vec![Press::Down(1)]);
        assert_eq!(b.handle(&[mouse(10.0, false)], &rects), vec![Press::Up(1)]);
        assert!(
            b.handle(&[mouse(150.0, true), mouse(150.0, false)], &[])
                .is_empty()
        );
    }
}
