//! MENU and the big lists through the real input layer: window touches, the mouse and the
//! touchscreen read directly. Rects are asserted as laid out at 1280x800 and 400x860. With
//! `MPC_SHEET_PNG_DIR=<dir>` the sheets are also drawn to PNGs.

use egui::{Event, Pos2, Rect, TouchDeviceId, TouchId, TouchPhase, vec2};

use super::Rig;
use crate::panel::PanelInput;
use crate::panel::engine::menu::ENTRIES;
use crate::panel::engine::screen::ScreenId;
use crate::panel::layout::{Layout, MIN_TARGET};
use crate::panel::model::{PanelAction, PanelModel, PanelView, RowAction, SheetKind};
use crate::panel::sheet::{self, Hit};
use crate::touch::Hand;

pub const SIZES: [[f32; 2]; 2] = [[1280.0, 800.0], [400.0, 860.0]];

pub struct Frozen(pub PanelView);

impl PanelModel for Frozen {
    fn view(&self) -> PanelView {
        self.0.clone()
    }

    fn act(&mut self, _action: PanelAction) {}
}

/// A rig whose lists open big, and the panel's input over a window of `size`.
pub struct Hands {
    pub r: Rig,
    pub input: PanelInput,
    pub layout: Layout,
    next: u64,
}

impl Hands {
    pub fn new(size: [f32; 2]) -> Hands {
        let mut r = Rig::bundled();
        r.m.ui.big.setting = Some(true);
        Hands::with(r, size)
    }

    pub fn with(r: Rig, size: [f32; 2]) -> Hands {
        Hands {
            r,
            input: PanelInput::default(),
            layout: Layout::new(Rect::from_min_size(Pos2::ZERO, vec2(size[0], size[1]))),
            next: 1,
        }
    }

    /// The view as the panel reads it, its sheet scrolled as last drawn.
    pub fn view(&mut self) -> PanelView {
        let v = self.r.view();
        self.input.follow_sheet(&self.layout, &v);
        v
    }

    fn feed(&mut self, events: &[Event]) -> Vec<PanelAction> {
        let v = self.view();
        let out: Vec<PanelAction> = self
            .input
            .handle(events, &self.layout, &v)
            .into_iter()
            .filter(|a| !matches!(a, PanelAction::Pressure { .. }))
            .collect();
        for a in &out {
            self.r.act(a.clone());
        }
        out
    }

    fn touch(&self, id: u64, phase: TouchPhase, pos: Pos2) -> Event {
        Event::Touch {
            device_id: TouchDeviceId(1),
            id: TouchId(id),
            phase,
            pos,
            force: None,
        }
    }

    /// A window touch down and up at `pos`, one frame each.
    pub fn tap(&mut self, pos: Pos2) -> Vec<PanelAction> {
        let id = self.next;
        self.next += 1;
        let mut out = self.feed(&[self.touch(id, TouchPhase::Start, pos)]);
        out.extend(self.feed(&[self.touch(id, TouchPhase::End, pos)]));
        out
    }

    /// A finger on the touchscreen read directly, down and up at `pos`.
    pub fn direct_tap(&mut self, pos: Pos2) -> Vec<PanelAction> {
        let id = self.next;
        self.next += 1;
        let mut out = Vec::new();
        for hand in [
            Hand::Down {
                id,
                pos,
                force: None,
                area: None,
            },
            Hand::Up { id },
        ] {
            let v = self.view();
            self.input.direct(&[hand], &self.layout, &v);
            let got: Vec<PanelAction> = self
                .input
                .handle(&[], &self.layout, &v)
                .into_iter()
                .filter(|a| !matches!(a, PanelAction::Pressure { .. }))
                .collect();
            for a in &got {
                self.r.act(a.clone());
            }
            out.extend(got);
        }
        out
    }

    /// A window touch dragged from `from` by `dy` points.
    pub fn drag(&mut self, from: Pos2, dy: f32) -> Vec<PanelAction> {
        let id = self.next;
        self.next += 1;
        let mut out = self.feed(&[self.touch(id, TouchPhase::Start, from)]);
        for k in 1..=8 {
            let p = from + vec2(0.0, dy * k as f32 / 8.0);
            out.extend(self.feed(&[self.touch(id, TouchPhase::Move, p)]));
        }
        out.extend(self.feed(&[self.touch(id, TouchPhase::End, from + vec2(0.0, dy))]));
        out
    }

    pub fn placed(&mut self) -> sheet::Placed {
        let v = self.view();
        let s = v.sheet.expect("a sheet is shown");
        sheet::place(&self.layout, &s, self.input.sheet_offset())
    }

    /// Row `row` of the sheet, dragged into full view by touch alone.
    pub fn reach(&mut self, row: usize) -> Rect {
        for _ in 0..40 {
            let p = self.placed();
            let r = p.row(row).expect("the row is placed");
            if p.body.contains_rect(r) {
                return r;
            }
            let dy = if r.top() < p.body.top() {
                120.0
            } else {
                -120.0
            };
            let got = self.drag(p.body.center(), dy);
            assert!(got.is_empty(), "a drag is not a tap: {got:?}");
        }
        panic!("row {row} never came into view");
    }

    pub fn hit(&mut self, h: Hit) -> Rect {
        let p = self.placed();
        p.buttons
            .iter()
            .map(|(x, r, _)| (*x, *r))
            .chain(p.tools.iter().copied())
            .find(|(x, _)| *x == h)
            .map(|(_, r)| r)
            .unwrap_or_else(|| panic!("{h:?} is not on the sheet"))
    }
}

fn menu_row(name: &str) -> usize {
    ENTRIES
        .iter()
        .position(|e| e.name == name)
        .expect("a MENU entry")
}

#[test]
fn every_menu_entry_is_one_tap_away_and_lands_where_its_buttons_go() {
    for size in SIZES {
        for direct in [false, true] {
            for (i, e) in ENTRIES.iter().enumerate() {
                let mut h = Hands::new(size);
                h.r.m.ui.big.setting = Some(false);
                h.r.tap("help");
                assert_eq!(h.r.m.screen, ScreenId::Menu);
                let at = h.reach(i).center();
                let got = if direct { h.direct_tap(at) } else { h.tap(at) };
                assert_eq!(
                    got,
                    vec![PanelAction::Row(RowAction::Go(i))],
                    "{} at {size:?}",
                    e.name
                );
                match e.lands {
                    Some(s) => assert_eq!(h.r.m.screen, s, "{} at {size:?}", e.name),
                    None => assert_ne!(h.r.m.screen, ScreenId::Menu, "{}", e.name),
                }
            }
        }
    }
}

#[test]
fn menu_closes_with_its_close_button_b1_escape_and_menu_and_still_answers_the_encoder() {
    for size in SIZES {
        let mut h = Hands::new(size);
        h.r.tap("help");
        let close = h.hit(Hit::Close).center();
        assert_eq!(h.tap(close), vec![PanelAction::Row(RowAction::Back)]);
        assert_eq!(h.r.m.screen, ScreenId::Sample);
        for how in ["b1", "back", "help"] {
            h.r.tap("help");
            assert_eq!(h.r.m.screen, ScreenId::Menu);
            h.r.tap(how);
            assert_eq!(h.r.m.screen, ScreenId::Sample, "{how} closes MENU");
        }
        h.r.tap("help");
        let song = menu_row("Song");
        h.r.turn("encoder", song as i32);
        let p = h.placed();
        assert!(
            p.body.contains_rect(p.row(song).unwrap()),
            "the encoder's row is scrolled into view at {size:?}"
        );
        h.r.tap("encoder");
        assert_eq!(h.r.m.screen, ScreenId::Song);
    }
}

#[test]
fn every_target_on_the_sheets_is_at_least_44_points_square_in_both_layouts() {
    for size in SIZES {
        let mut h = Hands::new(size);
        h.r.tap("help");
        let p = h.placed();
        let check = |what: &str, r: Rect| {
            assert!(
                r.width() >= MIN_TARGET - 0.01 && r.height() >= MIN_TARGET - 0.01,
                "{what} is {r:?} at {size:?}"
            );
        };
        for (hit, r, _) in &p.buttons {
            check(&format!("{hit:?}"), *r);
        }
        for (_, row, r) in &p.items {
            if row.is_some() {
                check("a MENU row", *r);
            }
        }
        let enc = h.layout.get("encoder").unwrap().rect;
        assert!(
            !p.area.intersects(enc),
            "MENU leaves the encoder at {size:?}"
        );
        assert!(p.area.contains_rect(h.layout.pad_rect(0)), "MENU is big");
        h.r.tap("b1");

        h.r.tap("sampleselect");
        let p = h.placed();
        for (hit, r, _) in &p.buttons {
            check(&format!("{hit:?}"), *r);
        }
        for (_, row, r) in p.items.iter().filter(|(_, _, r)| p.body.contains_rect(*r)) {
            if row.is_some() {
                check("a list row", *r);
            }
        }
        for (hit, r) in &p.tools {
            check(&format!("{hit:?}"), *r);
        }
        assert!(
            sheet::list_capacity(p.area.height()) >= 6,
            "room for six rows or more at {size:?}"
        );
        if size[0] > size[1] {
            for i in 0..4 {
                assert!(
                    !p.area.intersects(h.layout.pad_rect(i)),
                    "pad {} still plays at {size:?}",
                    i + 1
                );
            }
        }
        h.r.tap("inputpick");
        let p = h.placed();
        assert!(p.tools.iter().any(|(t, _)| *t == Hit::Plus));
        for (hit, r) in &p.tools {
            check(&format!("{hit:?}"), *r);
        }
    }
}

#[test]
fn a_big_list_loads_with_a_tap_and_its_button_and_the_pads_come_back_with_one_tap() {
    for size in SIZES {
        let mut h = Hands::new(size);
        h.r.tap("sampleselect");
        let v = h.view();
        let s = v.sheet.clone().expect("the browser opens big");
        assert_eq!(s.kind, SheetKind::List);
        let start = s.selected.unwrap();
        let target = if start == 0 { 1 } else { 0 };
        let label = match &s.items[target] {
            crate::panel::model::SheetItem::Row { label, .. } => label.clone(),
            _ => unreachable!(),
        };
        let before = h.r.m.kit.pads[h.r.m.sel].sample;
        let at = h.reach(target).center();
        assert_eq!(h.tap(at), vec![PanelAction::Row(RowAction::Select(target))]);
        assert_eq!(h.view().sheet.unwrap().selected, Some(target));
        assert_eq!(
            h.r.m.kit.pads[h.r.m.sel].sample, before,
            "a tap only highlights"
        );
        assert_eq!(h.tap(at), vec![PanelAction::Row(RowAction::Select(target))]);
        assert_eq!(h.r.m.kit.pads[h.r.m.sel].sample, before, "and again");
        let load = h.hit(Hit::Use(target)).center();
        assert_eq!(
            h.direct_tap(load),
            vec![PanelAction::Row(RowAction::Go(target))]
        );
        assert_eq!(h.r.m.sample_name(h.r.m.sel), Some(label.as_str()));

        let pad = h.layout.pad_rect(9).center();
        let got = h.tap(pad);
        assert!(
            got.iter()
                .all(|a| !matches!(a, PanelAction::PadDown { .. })),
            "a covered pad does not play at {size:?}"
        );
        let pads = h.hit(Hit::Pads).center();
        h.tap(pads);
        assert!(h.view().sheet.is_none(), "PADS moves the list off");
        assert_eq!(h.r.m.screen, ScreenId::Browser, "the page stays");
        assert!(h.r.view().coach.unwrap().contains("tap here"));
        let got = h.tap(pad);
        assert!(
            got.iter()
                .any(|a| matches!(a, PanelAction::PadDown { pad: 9, .. }))
        );
        let coach = h.layout.get("coach").unwrap().rect.center();
        h.tap(coach);
        assert!(h.view().sheet.is_some(), "the coach line brings it back");
        h.r.tap("sample");
        h.r.tap("sampleselect");
        assert!(h.view().sheet.is_some(), "a page opens big again");
    }
}

#[test]
fn big_settings_rows_step_with_minus_and_plus_and_the_mode_is_a_setting() {
    let mut h = Hands::new([1280.0, 800.0]);
    h.r.tap("inputpick");
    let rows = crate::panel::engine::settings::rows(&h.r.m);
    let k = rows.iter().position(|(l, _)| l == "Coach Line").unwrap();
    let at = h.reach(k).center();
    assert_eq!(h.tap(at), vec![PanelAction::Row(RowAction::Select(k))]);
    let minus = h.hit(Hit::Minus).center();
    h.tap(minus);
    assert!(h.r.m.ui.coach_off);
    let plus = h.hit(Hit::Plus).center();
    h.tap(plus);
    assert!(!h.r.m.ui.coach_off);
    let k = rows.iter().position(|(l, _)| l == "Big Lists").unwrap();
    let at = h.reach(k).center();
    h.tap(at);
    let minus = h.hit(Hit::Minus).center();
    h.tap(minus);
    assert_eq!(h.r.m.ui.big.setting, Some(false));
    assert!(
        h.view().sheet.is_none(),
        "off: the display alone shows the list"
    );

    let mut r = Rig::bundled();
    assert!(
        !crate::panel::engine::big::on(&r.m),
        "no touch: small lists"
    );
    r.m.touch_seen();
    assert!(crate::panel::engine::big::on(&r.m), "touch seen: big lists");
}

#[test]
fn every_menu_name_and_its_buttons_fit_their_row_in_both_layouts() {
    let ctx = egui::Context::default();
    for size in SIZES {
        let screen = Rect::from_min_size(Pos2::ZERO, vec2(size[0], size[1]));
        let raw = || egui::RawInput {
            screen_rect: Some(screen),
            ..egui::RawInput::default()
        };
        ctx.run_ui(raw(), |_| {}).drop_without_applying_deltas();
        let mut h = Hands::new(size);
        h.r.tap("help");
        let p = h.placed();
        let v = h.view();
        let s = v.sheet.unwrap();
        ctx.run_ui(raw(), |ui| {
            let painter = ui.painter();
            for (i, row, r) in &p.items {
                let (Some(_), crate::panel::model::SheetItem::Row { label, detail, .. }) =
                    (row, &s.items[*i])
                else {
                    continue;
                };
                let w = sheet::name_width(painter, *r, detail);
                let g = sheet::name_galley(painter, label, w, egui::Color32::WHITE)
                    .unwrap_or_else(|| panic!("{label:?} needs three lines at {size:?}"));
                assert!(g.size().y <= r.height() - 4.0, "{label:?} at {size:?}");
                let fits = crate::panel::draw::fit(
                    painter,
                    detail,
                    egui::FontFamily::Proportional,
                    12.0,
                    r.width() * 0.45,
                );
                assert!(fits.is_some(), "{detail:?} at {size:?}");
            }
        })
        .drop_without_applying_deltas();
    }
}

#[test]
fn write_sheet_pngs() {
    let Ok(dir) = std::env::var("MPC_SHEET_PNG_DIR") else {
        return;
    };
    let dir = std::path::Path::new(&dir);
    std::fs::create_dir_all(dir).unwrap();
    for size in SIZES {
        let tag = format!("{}x{}", size[0], size[1]);
        let mut h = Hands::new(size);
        h.r.tap("help");
        let menu = h.view();
        h.r.tap("help");
        h.r.tap("sampleselect");
        h.r.turn("encoder", 2);
        let browser = h.view();
        h.r.tap("inputpick");
        h.r.turn("encoder", 12);
        let settings = h.view();
        for (name, mut v) in [
            ("menu", menu),
            ("browser-big", browser),
            ("settings-big", settings),
        ] {
            v.blink = true;
            let mut panel = crate::panel::Panel::new(Frozen(v));
            let (canvas, _) = crate::panel::render::render(&mut panel, size, 1.0, &[]);
            canvas.write_png(&dir.join(format!("{name}-{tag}.png")));
        }
    }
}
