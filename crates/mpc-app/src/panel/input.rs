//! Raw egui events to panel actions. Every finger, the mouse and every key holds what it
//! went down on until it lets go, so each down has exactly one up.
//!
//! Pads: each contact is its own hit (two fingers on one pad are two hits and two
//! releases). Buttons: held while any contact holds them; pressed by the first,
//! released by the last. Knobs, the encoder and the fader belong to the contact that
//! grabbed them until it lifts. The mouse egui emulates from the first finger is ignored.

use std::collections::BTreeMap;

use egui::{Event, Key, MouseWheelUnit, PointerButton, Pos2, TouchPhase};

use super::keys::{KeyIndex, Variant, base_key, spec_of};
use super::layout::{Kind, Layout, Target};
use super::model::{Contact, ControlId, Light, PanelAction, PanelView};
use super::table::{Group, pad_binding};
use crate::layout::{KEY_VELOCITY, velocity_at};

/// Points of drag per knob step.
const DIAL_STEP: f32 = 4.0;
/// Points of drag per encoder detent.
const ENCODER_STEP: f32 = 14.0;
/// An encoder touch that moves less than this is a push.
const TAP_SLOP: f32 = 8.0;
/// Points of smooth scrolling per step.
const WHEEL_STEP: f32 = 24.0;

#[derive(Debug, Clone, Copy, PartialEq)]
enum Grab {
    Nothing,
    Pad(usize),
    Button(ControlId),
    Drag(Drag),
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Drag {
    id: ControlId,
    kind: Kind,
    last: Pos2,
    acc: f32,
    travel: f32,
    shift: bool,
}

#[derive(Debug)]
pub struct PanelInput {
    keys: KeyIndex,
    touches: BTreeMap<u64, Grab>,
    mouse: Option<Grab>,
    hover: Option<Pos2>,
    held: BTreeMap<ControlId, usize>,
    key_grabs: BTreeMap<Key, Grab>,
    wheel: BTreeMap<ControlId, f32>,
    out: Vec<PanelAction>,
}

impl Default for PanelInput {
    fn default() -> Self {
        Self {
            keys: KeyIndex::new(),
            touches: BTreeMap::new(),
            mouse: None,
            hover: None,
            held: BTreeMap::new(),
            key_grabs: BTreeMap::new(),
            wheel: BTreeMap::new(),
            out: Vec::new(),
        }
    }
}

impl PanelInput {
    /// Buttons held down now, by any contact.
    pub fn held(&self, id: &str) -> bool {
        self.held.contains_key(id)
            || self
                .grabs()
                .any(|g| matches!(g, Grab::Drag(d) if d.id == id))
    }

    /// Pads held down now.
    pub fn pad_held(&self, pad: usize) -> bool {
        self.grabs().any(|g| *g == Grab::Pad(pad))
    }

    fn grabs(&self) -> impl Iterator<Item = &Grab> {
        self.touches
            .values()
            .chain(self.mouse.iter())
            .chain(self.key_grabs.values())
    }

    pub fn handle(
        &mut self,
        events: &[Event],
        layout: &Layout,
        view: &PanelView,
    ) -> Vec<PanelAction> {
        let mut touched = false;
        for event in events {
            match event {
                Event::Touch { id, phase, pos, .. } => {
                    touched = true;
                    let contact = Contact::Touch(id.0);
                    match phase {
                        TouchPhase::Start => {
                            if let Some(old) = self.touches.remove(&id.0) {
                                self.release(old, contact);
                            }
                            let g = self.start(*pos, contact, layout, view);
                            self.touches.insert(id.0, g);
                        }
                        TouchPhase::Move => {
                            if let Some(Grab::Drag(d)) = self.touches.get(&id.0).copied() {
                                let d = self.drag(d, *pos, layout, view);
                                self.touches.insert(id.0, Grab::Drag(d));
                            }
                        }
                        TouchPhase::End | TouchPhase::Cancel => {
                            if let Some(g) = self.touches.remove(&id.0) {
                                self.release(g, contact);
                            }
                        }
                    }
                }
                Event::PointerMoved(pos) => {
                    self.hover = Some(*pos);
                    if let Some(Grab::Drag(d)) = self.mouse {
                        self.mouse = Some(Grab::Drag(self.drag(d, *pos, layout, view)));
                    }
                }
                Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    ..
                } => {
                    if *pressed {
                        if touched || !self.touches.is_empty() || self.mouse.is_some() {
                            continue;
                        }
                        self.hover = Some(*pos);
                        self.mouse = Some(self.start(*pos, Contact::Mouse, layout, view));
                    } else if let Some(g) = self.mouse.take() {
                        self.release(g, Contact::Mouse);
                    }
                }
                Event::PointerGone => {
                    self.hover = None;
                    if let Some(g) = self.mouse.take() {
                        self.release(g, Contact::Mouse);
                    }
                }
                Event::MouseWheel { unit, delta, .. } => {
                    let steps = match unit {
                        MouseWheelUnit::Point => delta.y / WHEEL_STEP,
                        MouseWheelUnit::Line => delta.y,
                        MouseWheelUnit::Page => delta.y * 5.0,
                    };
                    if let Some(pos) = self.hover {
                        self.wheel_at(pos, steps, layout, view);
                    }
                }
                Event::Key {
                    key,
                    physical_key,
                    pressed,
                    repeat,
                    modifiers,
                } => {
                    let (base, _) = base_key(*key, *physical_key);
                    if !*pressed {
                        if let Some(g) = self.key_grabs.remove(&base) {
                            self.release(g, Contact::Key(base));
                        }
                    } else if let Some(spec) = spec_of(*key, *physical_key, *modifiers) {
                        self.key(&spec, base, *repeat, view);
                    }
                }
                Event::Copy => {
                    self.key("ctrl+c", Key::C, false, view);
                    if let Some(g) = self.key_grabs.remove(&Key::C) {
                        self.release(g, Contact::Key(Key::C));
                    }
                }
                Event::WindowFocused(false) => self.release_all(),
                _ => {}
            }
        }
        std::mem::take(&mut self.out)
    }

    /// Lets go of everything held: focus lost, or the panel is closing.
    pub fn release_all(&mut self) {
        for (id, g) in std::mem::take(&mut self.touches) {
            self.release(g, Contact::Touch(id));
        }
        if let Some(g) = self.mouse.take() {
            self.release(g, Contact::Mouse);
        }
        for (k, g) in std::mem::take(&mut self.key_grabs) {
            self.release(g, Contact::Key(k));
        }
    }

    fn dead(&mut self, id: ControlId, view: &PanelView) -> bool {
        if view.light(id) == Light::Dead {
            self.out.push(PanelAction::Dead {
                control: id,
                shift: view.shift,
            });
            return true;
        }
        false
    }

    fn press_button(&mut self, id: ControlId, contact: Contact, shift: bool) -> Grab {
        let n = self.held.entry(id).or_insert(0);
        *n += 1;
        if *n == 1 {
            self.out.push(PanelAction::Press {
                control: id,
                contact,
                shift,
            });
        }
        Grab::Button(id)
    }

    fn start(&mut self, pos: Pos2, contact: Contact, layout: &Layout, view: &PanelView) -> Grab {
        let Some((target, placed)) = layout.target(pos) else {
            return Grab::Nothing;
        };
        if self.dead(placed.id, view) {
            return Grab::Nothing;
        }
        match (target, placed.kind) {
            (Target::Pad(pad), _) => {
                self.out.push(PanelAction::PadDown {
                    pad,
                    velocity: velocity_at(placed.rect, pos),
                    contact,
                    shift: view.shift,
                });
                Grab::Pad(pad)
            }
            (Target::Control(id), Kind::Button) => self.press_button(id, contact, view.shift),
            (Target::Control(id), kind) => {
                let d = Drag {
                    id,
                    kind,
                    last: pos,
                    acc: 0.0,
                    travel: 0.0,
                    shift: view.shift,
                };
                if kind == Kind::Fader {
                    self.set_fader(id, pos, layout);
                }
                Grab::Drag(d)
            }
        }
    }

    fn set_fader(&mut self, id: ControlId, pos: Pos2, layout: &Layout) {
        if let Some(p) = layout.get(id) {
            let r = p.rect;
            let value = if r.width() > r.height() {
                (pos.x - r.left()) / r.width()
            } else {
                (r.bottom() - pos.y) / r.height()
            };
            self.out.push(PanelAction::Set {
                control: id,
                value: value.clamp(0.0, 1.0),
            });
        }
    }

    fn drag(&mut self, mut d: Drag, pos: Pos2, layout: &Layout, view: &PanelView) -> Drag {
        let delta = pos - d.last;
        d.last = pos;
        d.travel += delta.length();
        match d.kind {
            Kind::Fader => self.set_fader(d.id, pos, layout),
            Kind::Encoder => {
                d.acc += (delta.x - delta.y) / ENCODER_STEP;
                self.emit_steps(d.id, &mut d.acc, view.shift);
            }
            _ => {
                d.acc += -delta.y / DIAL_STEP;
                self.emit_steps(d.id, &mut d.acc, view.shift);
            }
        }
        d
    }

    fn emit_steps(&mut self, id: ControlId, acc: &mut f32, shift: bool) {
        let steps = acc.trunc();
        if steps != 0.0 {
            *acc -= steps;
            self.out.push(PanelAction::Turn {
                control: id,
                steps: steps as i32,
                shift,
            });
        }
    }

    fn wheel_at(&mut self, pos: Pos2, steps: f32, layout: &Layout, view: &PanelView) {
        let Some(p) = layout.hit(pos) else { return };
        if !matches!(p.kind, Kind::Dial | Kind::Encoder | Kind::Fader) || self.dead(p.id, view) {
            return;
        }
        let mut acc = self.wheel.get(p.id).copied().unwrap_or(0.0) + steps;
        self.emit_steps(p.id, &mut acc, view.shift);
        self.wheel.insert(p.id, acc);
    }

    fn release(&mut self, g: Grab, contact: Contact) {
        match g {
            Grab::Nothing => {}
            Grab::Pad(pad) => self.out.push(PanelAction::PadUp { pad, contact }),
            Grab::Button(id) => {
                if let Some(n) = self.held.get_mut(id) {
                    *n -= 1;
                    if *n == 0 {
                        self.held.remove(id);
                        self.out.push(PanelAction::Release {
                            control: id,
                            contact,
                        });
                    }
                }
            }
            Grab::Drag(d) => {
                if d.kind == Kind::Encoder && d.travel < TAP_SLOP {
                    self.out.push(PanelAction::Press {
                        control: d.id,
                        contact,
                        shift: d.shift,
                    });
                    self.out.push(PanelAction::Release {
                        control: d.id,
                        contact,
                    });
                }
            }
        }
    }

    fn key(&mut self, spec: &str, base: Key, repeat: bool, view: &PanelView) {
        let Some((b, variant)) = self.keys.get(spec) else {
            return;
        };
        let shift = view.shift || variant.shifted();
        let contact = Contact::Key(base);
        match variant {
            Variant::Press | Variant::Shift => {
                if repeat || self.key_grabs.contains_key(&base) || self.dead(b.id, view) {
                    return;
                }
                let g = if b.group == Group::Pad {
                    let pad = usize::from(b.arg.unwrap_or(0));
                    debug_assert_eq!(pad_binding(pad).id, b.id);
                    self.out.push(PanelAction::PadDown {
                        pad,
                        velocity: KEY_VELOCITY,
                        contact,
                        shift,
                    });
                    Grab::Pad(pad)
                } else {
                    self.press_button(b.id, contact, shift)
                };
                self.key_grabs.insert(base, g);
            }
            Variant::Up | Variant::ShiftUp | Variant::Down | Variant::ShiftDown => {
                if !repeat && self.dead(b.id, view) {
                    return;
                }
                if view.light(b.id) == Light::Dead {
                    return;
                }
                let steps = if matches!(variant, Variant::Up | Variant::ShiftUp) {
                    1
                } else {
                    -1
                };
                self.out.push(PanelAction::Turn {
                    control: b.id,
                    steps,
                    shift,
                });
            }
        }
    }
}
