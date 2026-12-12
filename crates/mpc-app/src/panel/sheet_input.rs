//! Touches, the mouse and the wheel on a sheet (MENU, a big list): a tap uses what it lands
//! on, a drag scrolls the sheet, and nothing reaches the pads or controls under it.

use egui::Pos2;

use super::super::layout::{Layout, MIN_TARGET};
use super::super::model::{PanelAction, PanelView, SheetKind};
use super::super::sheet::{self, Hit};
use super::{Grab, PanelInput, TAP_SLOP};

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct SheetDrag {
    hit: Option<Hit>,
    kind: SheetKind,
    last: Pos2,
    travel: f32,
}

/// How far the sheet is scrolled, and which sheet and highlight that was for.
#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct SheetScroll {
    offset: f32,
    key: Option<(SheetKind, String, usize)>,
    selected: Option<usize>,
}

impl PanelInput {
    /// Points the sheet is scrolled by, as last drawn.
    pub fn sheet_offset(&self) -> f32 {
        self.sheet.offset
    }

    /// Once a frame, before drawing: a new sheet starts at the top, and a highlight moved by
    /// keys or the encoder is scrolled into view.
    pub fn follow_sheet(&mut self, layout: &Layout, view: &PanelView) {
        let Some(s) = &view.sheet else {
            self.sheet = SheetScroll::default();
            return;
        };
        let key = Some((s.kind, s.title.clone(), s.items.len()));
        if self.sheet.key != key {
            self.sheet = SheetScroll {
                key,
                ..SheetScroll::default()
            };
        }
        if self.sheet.selected != s.selected {
            self.sheet.selected = s.selected;
            if let Some(row) = s.selected {
                self.sheet.offset = sheet::follow(layout, s, self.sheet.offset, row);
            }
        }
    }

    pub(super) fn sheet_start(
        &mut self,
        pos: Pos2,
        layout: &Layout,
        view: &PanelView,
    ) -> Option<Grab> {
        let s = view.sheet.as_ref()?;
        let p = sheet::place(layout, s, self.sheet.offset);
        p.area.contains(pos).then(|| {
            Grab::Sheet(SheetDrag {
                hit: p.hit(pos),
                kind: s.kind,
                last: pos,
                travel: 0.0,
            })
        })
    }

    pub(super) fn sheet_drag(
        &mut self,
        mut d: SheetDrag,
        pos: Pos2,
        layout: &Layout,
        view: &PanelView,
    ) -> SheetDrag {
        let delta = pos - d.last;
        d.last = pos;
        d.travel += delta.length();
        if d.travel >= TAP_SLOP
            && let Some(s) = &view.sheet
        {
            let p = sheet::place(layout, s, 0.0);
            self.sheet.offset = p.clamp(self.sheet.offset - delta.y);
        }
        d
    }

    pub(super) fn sheet_release(&mut self, d: SheetDrag, cut: bool) {
        if let (Some(hit), false) = (d.hit, cut || d.travel >= TAP_SLOP) {
            self.out.push(PanelAction::Row(hit.action(d.kind)));
        }
    }

    /// The wheel over a sheet scrolls it; false when it is not over one.
    pub(super) fn sheet_wheel(
        &mut self,
        pos: Pos2,
        steps: f32,
        layout: &Layout,
        view: &PanelView,
    ) -> bool {
        let Some(s) = &view.sheet else {
            return false;
        };
        let p = sheet::place(layout, s, 0.0);
        if !p.area.contains(pos) {
            return false;
        }
        self.sheet.offset = p.clamp(self.sheet.offset - steps * MIN_TARGET);
        true
    }
}
