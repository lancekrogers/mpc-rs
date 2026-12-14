//! Raw egui events to panel actions. Every finger, the mouse and every key holds what it
//! went down on until it lets go, so each down has exactly one up.
//!
//! Pads: each contact is its own hit (two fingers on one pad are two hits and two
//! releases). Buttons: held while any contact holds them; pressed by the first,
//! released by the last. Knobs, the encoder and the fader belong to the contact that
//! grabbed them until it lifts. The mouse egui emulates from the first finger is ignored.
//!
//! Fingers read straight from the touchscreen ([`PanelInput::direct`]) act the same way. While
//! they own touch, window touches are only counted: they grab nothing and their cancel
//! releases nothing.
//!
//! When the display shows a list, a touch on its rows taps a row or, dragged, scrolls the
//! highlight; the wheel over the display and the arrow keys move along it too. A sheet (MENU,
//! a big list) takes every touch that lands on it.

use std::collections::{BTreeMap, BTreeSet};

use egui::{Event, Key, MouseWheelUnit, PointerButton, Pos2, TouchPhase};

use super::gfx::{self, ListRows};
use super::keys::{KeyIndex, Variant, base_key, spec_of};
use super::layout::{Kind, Layout, Target};
use super::model::{Contact, ControlId, Light, PanelAction, PanelView, RowAction, RowKind};
use super::table::{Group, pad_binding};
use crate::expressive::{DIRECT_DEVICE, PadExpression, key_key, mouse_key, touch_key};
use crate::layout::KEY_VELOCITY;
use crate::touch::Hand;
use crate::touch::log::Landed;
use mpc_core::expression::ContactKey;

/// Points of drag that turn a knob through its whole 270 degrees.
const DIAL_TRAVEL: f32 = 220.0;
/// Points of drag per encoder detent.
const ENCODER_STEP: f32 = 14.0;
/// An encoder touch that moves less than this is a push.
pub(super) const TAP_SLOP: f32 = 8.0;
#[path = "sheet_input.rs"]
mod sheet_input;

/// Points of smooth scrolling per step.
const WHEEL_STEP: f32 = 24.0;

#[derive(Debug, Clone, Copy, PartialEq)]
enum Grab {
    Nothing,
    Pad(usize),
    Button(ControlId),
    Drag(Drag),
    Rows(RowDrag),
    Sheet(sheet_input::SheetDrag),
}

/// A touch on the display's list: the row it landed on, and how far it has moved.
#[derive(Debug, Clone, Copy, PartialEq)]
struct RowDrag {
    row: Option<usize>,
    last: Pos2,
    travel: f32,
    acc: f32,
    row_h: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Drag {
    id: ControlId,
    kind: Kind,
    last: Pos2,
    acc: f32,
    travel: f32,
    shift: bool,
    /// A knob's absolute position, 0..1.
    at: f32,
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
    /// Velocity at each press and pressure while held, from touch, mouse and keys.
    pub expr: PadExpression,
    /// Which expression contact each touch is.
    touch_keys: BTreeMap<u64, ContactKey>,
    /// Fingers from the touchscreen read directly, by kernel tracking id.
    direct: BTreeMap<u64, Grab>,
    /// The direct path plays; window touches only calibrate.
    direct_owns: bool,
    /// Window touches down while the direct path plays.
    counted: BTreeSet<u64>,
    /// Pixels per point of the display drawn last, which places the list's rows.
    ppp: f32,
    sheet: sheet_input::SheetScroll,
    /// The direct fingers that went down in the last `direct` call, and what each landed on.
    pub direct_downs: Vec<(u64, Landed)>,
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
            expr: PadExpression::default(),
            touch_keys: BTreeMap::new(),
            direct: BTreeMap::new(),
            direct_owns: false,
            counted: BTreeSet::new(),
            ppp: 1.0,
            sheet: Default::default(),
            direct_downs: Vec::new(),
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

    /// Window touches down now, playing or only counted.
    pub fn window_touches(&self) -> usize {
        self.touches.len() + self.counted.len()
    }

    /// Whether window touches play (false) or only calibrate (true); set by the direct path
    /// once a frame, before `handle`.
    pub fn set_direct_owns(&mut self, owns: bool) {
        self.direct_owns = owns;
    }

    /// Once a frame, before `handle`: the display's pixels per point.
    pub fn set_ppp(&mut self, ppp: f32) {
        self.ppp = ppp;
    }

    fn grabs(&self) -> impl Iterator<Item = &Grab> {
        self.touches
            .values()
            .chain(self.direct.values())
            .chain(self.mouse.iter())
            .chain(self.key_grabs.values())
    }

    /// Once a frame, before `handle`: the clock the pressure readings are timed by.
    pub fn tick(&mut self, now: f64) {
        self.expr.tick(now);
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
                Event::Touch {
                    device_id,
                    id,
                    phase,
                    pos,
                    force,
                } => {
                    touched = true;
                    let contact = Contact::Touch(id.0);
                    let force = force.map(f64::from);
                    if self.counted.contains(&id.0)
                        || (self.direct_owns
                            && *phase == TouchPhase::Start
                            && !self.touches.contains_key(&id.0))
                    {
                        if matches!(phase, TouchPhase::End | TouchPhase::Cancel) {
                            self.counted.remove(&id.0);
                        } else {
                            self.counted.insert(id.0);
                        }
                        continue;
                    }
                    match phase {
                        TouchPhase::Start => {
                            if let Some(old) = self.touches.remove(&id.0) {
                                self.release(old, contact, false);
                            }
                            self.touch_keys.insert(id.0, touch_key(device_id.0, id.0));
                            let g = self.start(*pos, contact, (force, None), layout, view);
                            self.touches.insert(id.0, g);
                        }
                        TouchPhase::Move => match self.touches.get(&id.0).copied() {
                            Some(Grab::Drag(d)) => {
                                let d = self.drag(d, *pos, layout, view);
                                self.touches.insert(id.0, Grab::Drag(d));
                            }
                            Some(Grab::Rows(d)) => {
                                let d = self.row_drag(d, *pos);
                                self.touches.insert(id.0, Grab::Rows(d));
                            }
                            Some(Grab::Sheet(d)) => {
                                let d = self.sheet_drag(d, *pos, layout, view);
                                self.touches.insert(id.0, Grab::Sheet(d));
                            }
                            Some(Grab::Pad(_)) => {
                                if let Some(key) = self.touch_keys.get(&id.0) {
                                    self.expr.moved(*key, *pos, force, None);
                                }
                            }
                            _ => {}
                        },
                        TouchPhase::End | TouchPhase::Cancel => {
                            if let Some(g) = self.touches.remove(&id.0) {
                                self.release(g, contact, *phase == TouchPhase::Cancel);
                            }
                        }
                    }
                }
                Event::PointerMoved(pos) => {
                    self.hover = Some(*pos);
                    match self.mouse {
                        Some(Grab::Drag(d)) => {
                            self.mouse = Some(Grab::Drag(self.drag(d, *pos, layout, view)));
                        }
                        Some(Grab::Rows(d)) => {
                            self.mouse = Some(Grab::Rows(self.row_drag(d, *pos)))
                        }
                        Some(Grab::Sheet(d)) => {
                            let d = self.sheet_drag(d, *pos, layout, view);
                            self.mouse = Some(Grab::Sheet(d));
                        }
                        Some(Grab::Pad(_)) => self.expr.moved(mouse_key(), *pos, None, None),
                        _ => {}
                    }
                }
                Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    ..
                } => {
                    if *pressed {
                        if touched
                            || !self.touches.is_empty()
                            || !self.counted.is_empty()
                            || self.mouse.is_some()
                        {
                            continue;
                        }
                        self.hover = Some(*pos);
                        self.mouse =
                            Some(self.start(*pos, Contact::Mouse, (None, None), layout, view));
                    } else if let Some(g) = self.mouse.take() {
                        self.release(g, Contact::Mouse, false);
                    }
                }
                Event::PointerGone => {
                    self.hover = None;
                    if let Some(g) = self.mouse.take() {
                        self.release(g, Contact::Mouse, false);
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
                            self.release(g, Contact::Key(base), false);
                        }
                    } else if let Some(spec) = spec_of(*key, *physical_key, *modifiers) {
                        self.key(&spec, base, *repeat, view);
                    }
                }
                Event::Copy => {
                    self.key("ctrl+c", Key::C, false, view);
                    if let Some(g) = self.key_grabs.remove(&Key::C) {
                        self.release(g, Contact::Key(Key::C), false);
                    }
                }
                Event::WindowFocused(false) => self.release_all(),
                _ => {}
            }
        }
        for u in self.expr.take_pressure() {
            self.out.push(PanelAction::Pressure {
                pad: u.pad,
                pressure: u.pressure as f32,
            });
        }
        std::mem::take(&mut self.out)
    }

    /// This frame's fingers from the touchscreen read directly, before `handle`; their
    /// actions come out of `handle` first.
    pub fn direct(&mut self, hands: &[Hand], layout: &Layout, view: &PanelView) {
        self.direct_downs.clear();
        for hand in hands {
            match *hand {
                Hand::Down {
                    id,
                    pos,
                    force,
                    area,
                } => {
                    let contact = Contact::Direct(id);
                    if let Some(old) = self.direct.remove(&id) {
                        self.release(old, contact, true);
                    }
                    let g = self.start(pos, contact, (force, area), layout, view);
                    let landed = self.landed(g);
                    self.direct_downs.push((id, landed));
                    self.direct.insert(id, g);
                }
                Hand::Move {
                    id,
                    pos,
                    force,
                    area,
                } => match self.direct.get(&id).copied() {
                    Some(Grab::Drag(d)) => {
                        let d = self.drag(d, pos, layout, view);
                        self.direct.insert(id, Grab::Drag(d));
                    }
                    Some(Grab::Rows(d)) => {
                        let d = self.row_drag(d, pos);
                        self.direct.insert(id, Grab::Rows(d));
                    }
                    Some(Grab::Sheet(d)) => {
                        let d = self.sheet_drag(d, pos, layout, view);
                        self.direct.insert(id, Grab::Sheet(d));
                    }
                    Some(Grab::Pad(_)) => {
                        let key = self.key_of(Contact::Direct(id));
                        self.expr.moved(key, pos, force, area);
                    }
                    _ => {}
                },
                Hand::Up { id } => {
                    if let Some(g) = self.direct.remove(&id) {
                        self.release(g, Contact::Direct(id), false);
                    }
                }
                Hand::Abort { id } => {
                    if let Some(g) = self.direct.remove(&id) {
                        self.release(g, Contact::Direct(id), true);
                    }
                }
            }
        }
    }

    fn landed(&self, g: Grab) -> Landed {
        let hit = match g {
            Grab::Nothing => return Landed::default(),
            Grab::Pad(p) => format!("pad{}", p + 1),
            Grab::Button(id) => id.to_string(),
            Grab::Drag(d) => d.id.to_string(),
            Grab::Rows(_) => "list".into(),
            Grab::Sheet(_) => "sheet".into(),
        };
        let velocity = match (g, self.expr.engine.last) {
            (Grab::Pad(_), Some(r)) => Some((
                r.velocity,
                if r.fallback {
                    "position-fallback"
                } else {
                    r.source.label()
                },
            )),
            _ => None,
        };
        Landed { hit, velocity }
    }

    fn key_of(&self, contact: Contact) -> ContactKey {
        match contact {
            Contact::Direct(id) => touch_key(DIRECT_DEVICE, id),
            Contact::Touch(id) => self
                .touch_keys
                .get(&id)
                .copied()
                .unwrap_or_else(|| touch_key(0, id)),
            Contact::Mouse => mouse_key(),
            Contact::Key(k) => key_key(k),
        }
    }

    fn pad_down(
        &mut self,
        pad: usize,
        hit: mpc_core::expression::Hit,
        contact: Contact,
        shift: bool,
    ) {
        self.out.push(PanelAction::Pressure {
            pad,
            pressure: hit.pressure as f32,
        });
        self.out.push(PanelAction::PadDown {
            pad,
            velocity: hit.velocity,
            contact,
            shift,
        });
    }

    /// Lets go of everything held: focus lost, or the panel is closing. A gesture cut short
    /// does not finish (a touch on the encoder is not a push).
    pub fn release_all(&mut self) {
        for (id, g) in std::mem::take(&mut self.touches) {
            self.release(g, Contact::Touch(id), true);
        }
        for (id, g) in std::mem::take(&mut self.direct) {
            self.release(g, Contact::Direct(id), true);
        }
        self.counted.clear();
        if let Some(g) = self.mouse.take() {
            self.release(g, Contact::Mouse, true);
        }
        for (k, g) in std::mem::take(&mut self.key_grabs) {
            self.release(g, Contact::Key(k), true);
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

    fn start(
        &mut self,
        pos: Pos2,
        contact: Contact,
        (force, area): (Option<f64>, Option<f64>),
        layout: &Layout,
        view: &PanelView,
    ) -> Grab {
        if let Some(g) = self.sheet_start(pos, layout, view) {
            return g;
        }
        if let Some(g) = self.explain_at(pos, contact, layout, view) {
            return g;
        }
        if let Some(rows) = self.list_rows(layout, view)
            && rows.area.contains(pos)
        {
            return Grab::Rows(RowDrag {
                row: rows.at(pos),
                last: pos,
                travel: 0.0,
                acc: 0.0,
                row_h: rows.row_h,
            });
        }
        let Some((target, placed)) = layout.target(pos) else {
            return Grab::Nothing;
        };
        if self.dead(placed.id, view) {
            return Grab::Nothing;
        }
        match (target, placed.kind) {
            (Target::Pad(pad), _) => {
                let key = self.key_of(contact);
                let hit = self.expr.down(key, pad, placed.rect, pos, force, area);
                self.pad_down(pad, hit, contact, view.shift);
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
                    at: view.dial(id).value.clamp(0.0, 1.0),
                };
                if kind == Kind::Fader {
                    self.set_fader(id, pos, layout);
                }
                Grab::Drag(d)
            }
        }
    }

    /// "What is this?": while armed, a touch on a control asks what it is and does nothing
    /// else; while its card shows, a touch on the card closes it.
    fn explain_at(
        &mut self,
        pos: Pos2,
        contact: Contact,
        layout: &Layout,
        view: &PanelView,
    ) -> Option<Grab> {
        let learn = &view.learn;
        if learn.card.is_some() && !learn.armed && layout.display.contains(pos) {
            return Some(self.press_button("explain", contact, false));
        }
        if !learn.armed {
            return None;
        }
        let id = match layout.target(pos) {
            Some((_, p)) if p.id == "explain" => return None,
            Some((_, p)) => p.id,
            None if layout.display.contains(pos) => "display",
            None => return None,
        };
        self.out.push(PanelAction::Explain(id));
        Some(Grab::Nothing)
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
                d.at = (d.at - delta.y / DIAL_TRAVEL).clamp(0.0, 1.0);
                self.out.push(PanelAction::Set {
                    control: d.id,
                    value: d.at,
                });
            }
        }
        d
    }

    /// The list the display draws now, where it lies.
    fn list_rows(&self, layout: &Layout, view: &PanelView) -> Option<ListRows> {
        view.rows?;
        gfx::list_rows(layout.display, layout.unit, self.ppp, view.gfx.as_ref()?)
    }

    /// A finger dragged on the list moves the highlight a row per row height, the list
    /// following the finger: dragging down goes up the list.
    fn row_drag(&mut self, mut d: RowDrag, pos: Pos2) -> RowDrag {
        let delta = pos - d.last;
        d.last = pos;
        d.travel += delta.length();
        if d.row_h > 0.0 {
            d.acc -= delta.y / d.row_h;
        }
        if d.travel >= TAP_SLOP {
            let steps = (d.acc + d.acc.signum() * 1e-3).trunc();
            if steps != 0.0 {
                d.acc -= steps;
                self.out
                    .push(PanelAction::Row(RowAction::Move(steps as i32)));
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
        if self.sheet_wheel(pos, steps, layout, view) {
            return;
        }
        if view.rows.is_some() && layout.display.contains(pos) {
            let acc = self.wheel.entry("display").or_insert(0.0);
            *acc += steps;
            let whole = acc.trunc();
            if whole != 0.0 {
                *acc -= whole;
                self.out
                    .push(PanelAction::Row(RowAction::Move(-(whole as i32))));
            }
            return;
        }
        let Some(p) = layout.hit(pos) else { return };
        let steps_knob_fx = p.id == "knobfx";
        if !(steps_knob_fx || matches!(p.kind, Kind::Dial | Kind::Encoder | Kind::Fader))
            || self.dead(p.id, view)
        {
            return;
        }
        let steps = if p.kind == Kind::Encoder && view.rows.is_some() {
            -steps
        } else {
            steps
        };
        let mut acc = self.wheel.get(p.id).copied().unwrap_or(0.0) + steps;
        self.emit_steps(p.id, &mut acc, view.shift);
        self.wheel.insert(p.id, acc);
    }

    fn release(&mut self, g: Grab, contact: Contact, cut: bool) {
        match g {
            Grab::Nothing => {}
            Grab::Pad(pad) => {
                let key = self.key_of(contact);
                self.expr.up(key);
                if let Contact::Touch(id) = contact {
                    self.touch_keys.remove(&id);
                }
                self.out.push(PanelAction::PadUp { pad, contact });
            }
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
            Grab::Sheet(d) => self.sheet_release(d, cut),
            Grab::Rows(d) => {
                if let (Some(row), false) = (d.row, cut || d.travel >= TAP_SLOP) {
                    self.out.push(PanelAction::Row(RowAction::Tap(row)));
                }
            }
            Grab::Drag(d) => {
                if d.kind == Kind::Encoder && d.travel < TAP_SLOP && !cut {
                    self.out.push(PanelAction::Press {
                        control: d.id,
                        contact,
                        shift: d.shift,
                    });
                }
                if d.kind != Kind::Encoder || (d.travel < TAP_SLOP && !cut) {
                    self.out.push(PanelAction::Release {
                        control: d.id,
                        contact,
                    });
                }
            }
        }
    }

    fn key(&mut self, spec: &str, base: Key, repeat: bool, view: &PanelView) {
        if let Some(kind) = view.rows
            && let Some(a) = row_key(spec, kind)
        {
            if !(repeat && matches!(a, RowAction::Open | RowAction::Back)) {
                self.out.push(PanelAction::Row(a));
            }
            return;
        }
        let Some((b, variant)) = self.keys.get(spec) else {
            return;
        };
        let on_panel = b.panel || super::layout::PANEL_EXTRAS.contains(&b.id);
        if view.learn.armed && b.id != "explain" && on_panel {
            if !repeat {
                self.out.push(PanelAction::Explain(b.id));
            }
            return;
        }
        if view.learn.armed && b.id != "explain" && !repeat {
            let contact = Contact::Key(base);
            self.out.push(PanelAction::Press {
                control: "explain",
                contact,
                shift: false,
            });
            self.out.push(PanelAction::Release {
                control: "explain",
                contact,
            });
        }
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
                    let hit = self.expr.press(key_key(base), pad, KEY_VELOCITY);
                    self.pad_down(pad, hit, contact, shift);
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

/// The arrow keys on a list: Up and Down move the highlight; Left and Right step a setting's
/// value, or on a list to pick from open the highlighted row and go back.
fn row_key(spec: &str, kind: RowKind) -> Option<RowAction> {
    Some(match (spec, kind) {
        ("up", _) => RowAction::Move(-1),
        ("down", _) => RowAction::Move(1),
        ("right", RowKind::Values) => RowAction::Change(1),
        ("left", RowKind::Values) => RowAction::Change(-1),
        ("right", RowKind::Pick) => RowAction::Open,
        ("left", RowKind::Pick) => RowAction::Back,
        _ => return None,
    })
}
