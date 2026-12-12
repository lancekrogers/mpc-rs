//! Lists on the display through the panel's own input: the arrow keys, the wheel over the
//! display, taps and drags on the rows, against the engine model, in both layouts.

use egui::{
    Event, Key, Modifiers, MouseWheelSource, MouseWheelUnit, Pos2, Rect, TouchDeviceId, TouchId,
    TouchPhase, pos2, vec2,
};
use mpc_audio::InputSpec;
use mpc_audio::fake::{FakeControl, FakeInputs};
use mpc_core::record::RecConfig;

use super::screen::ScreenId;
use super::tests::Rig;
use super::{EngineModel, midi_config, settings};
use crate::capture::Sampling;
use crate::panel::gfx::{self, ListRows};
use crate::panel::layout::Layout;
use crate::panel::model::{Contact, PanelAction, PanelModel, RowAction};
use crate::panel::{Panel, render};

pub const LANDSCAPE: [f32; 2] = [1280.0, 800.0];
pub const PORTRAIT: [f32; 2] = [400.0, 860.0];

/// The panel over the engine model, fed events a frame at a time as the window feeds them.
pub struct Nav {
    pub p: Panel<EngineModel>,
    pub layout: Layout,
    now: f64,
}

impl Nav {
    pub fn new(r: Rig, size: [f32; 2]) -> Nav {
        let Rig { m, now, .. } = r;
        Nav {
            p: Panel::new(m),
            layout: Layout::new(Rect::from_min_size(Pos2::ZERO, vec2(size[0], size[1]))),
            now,
        }
    }

    pub fn m(&self) -> &EngineModel {
        &self.p.model
    }

    pub fn frame(&mut self, events: &[Event]) -> Vec<PanelAction> {
        self.now += 0.016;
        self.p.model.begin(self.now);
        let before = self.p.input_view();
        self.p.input.set_ppp(1.0);
        let actions = self.p.input.handle(events, &self.layout, &before);
        for a in &actions {
            self.p.model.act(a.clone());
        }
        self.p.model.tick(self.now);
        self.p.drawn_view(&self.layout, 1.0);
        actions
    }

    pub fn press(&mut self, control: &'static str) {
        for a in [
            PanelAction::Press {
                control,
                contact: Contact::Mouse,
                shift: false,
            },
            PanelAction::Release {
                control,
                contact: Contact::Mouse,
            },
        ] {
            self.p.model.act(a);
        }
        self.frame(&[]);
    }

    pub fn key(&mut self, k: Key) -> Vec<PanelAction> {
        let ev = |pressed| Event::Key {
            key: k,
            physical_key: Some(k),
            pressed,
            repeat: false,
            modifiers: Modifiers::NONE,
        };
        self.frame(&[ev(true), ev(false)])
    }

    /// The wheel over the display: `lines` up when positive.
    pub fn wheel(&mut self, lines: f32) {
        let at = self.layout.display.center();
        self.frame(&[
            Event::PointerMoved(at),
            Event::MouseWheel {
                unit: MouseWheelUnit::Line,
                delta: vec2(0.0, lines),
                phase: TouchPhase::Move,
                source: MouseWheelSource::Unknown,
                modifiers: Modifiers::NONE,
            },
        ]);
    }

    pub fn touch(&mut self, id: u64, phase: TouchPhase, pos: Pos2) -> Vec<PanelAction> {
        self.frame(&[touch(id, phase, pos)])
    }

    pub fn tap_at(&mut self, pos: Pos2) -> Vec<PanelAction> {
        let mut out = self.touch(1, TouchPhase::Start, pos);
        out.extend(self.touch(1, TouchPhase::End, pos));
        out
    }

    /// Where the list is drawn now.
    pub fn rows(&self) -> ListRows {
        let v = self.p.input_view();
        gfx::list_rows(
            self.layout.display,
            self.layout.unit,
            1.0,
            v.gfx.as_ref().unwrap(),
        )
        .expect("a list")
    }

    pub fn row_rect(&self, i: usize) -> Option<Rect> {
        self.rows()
            .shown
            .into_iter()
            .find(|(j, _)| *j == i)
            .map(|(_, r)| r)
    }

    pub fn status(&self) -> String {
        self.p.model.view().status
    }

    /// The highlighted row is drawn inside the display, its glass and its list area.
    pub fn assert_highlight_shown(&self, at: usize, what: &str) {
        let r = self
            .row_rect(at)
            .unwrap_or_else(|| panic!("{what}: row {at} is not drawn"));
        let lcd = gfx::lcd_rect(self.layout.display, self.layout.unit);
        assert!(
            lcd.contains_rect(r),
            "{what}: row {at} {r:?} outside {lcd:?}"
        );
        assert!(self.rows().area.contains_rect(r), "{what}: row {at}");
    }
}

pub fn touch(id: u64, phase: TouchPhase, pos: Pos2) -> Event {
    Event::Touch {
        device_id: TouchDeviceId(1),
        id: TouchId(id),
        phase,
        pos,
        force: None,
    }
}

/// Settings over three fake inputs with the middle one chosen; nothing is opened.
fn settings_nav(size: [f32; 2]) -> (Nav, FakeControl) {
    let (host, ctl) = FakeInputs::new(&[], Some("in:b"), 48_000, 2);
    ctl.set_listing(&[
        ("in:a", "Input A"),
        ("in:b", "Input B"),
        ("in:c", "Input C"),
    ]);
    let mut s = Sampling::new(Box::new(host), RecConfig::default());
    s.select(&InputSpec::Id {
        id: "in:b".into(),
        label: None,
    })
    .unwrap();
    let mut r = Rig::bundled();
    r.m = r.m.with_sampling(s);
    let mut n = Nav::new(r, size);
    n.press("inputpick");
    assert_eq!(n.m().screen, ScreenId::Settings);
    (n, ctl)
}

fn input_id(n: &Nav) -> Option<String> {
    n.m()
        .sampling
        .as_ref()
        .and_then(|s| s.selected_device())
        .map(|d| d.id)
}

const SETTINGS_ROWS: usize = 13;

#[test]
fn settings_down_and_the_wheel_reach_every_row_and_leave_the_input_alone() {
    for size in [LANDSCAPE, PORTRAIT] {
        let (mut n, ctl) = settings_nav(size);
        assert_eq!(settings::selected(n.m()), 0);
        for i in 1..SETTINGS_ROWS {
            n.key(Key::ArrowDown);
            assert_eq!(settings::selected(n.m()), i, "Down {i} at {size:?}");
            assert_eq!(input_id(&n).as_deref(), Some("in:b"), "Down {i}");
            n.assert_highlight_shown(i, &format!("Down at {size:?}"));
        }
        n.key(Key::ArrowDown);
        assert_eq!(
            settings::selected(n.m()),
            SETTINGS_ROWS - 1,
            "the end holds"
        );
        for i in (0..SETTINGS_ROWS - 1).rev() {
            n.wheel(1.0);
            assert_eq!(settings::selected(n.m()), i, "wheel up to {i} at {size:?}");
            assert_eq!(input_id(&n).as_deref(), Some("in:b"));
            n.assert_highlight_shown(i, &format!("wheel at {size:?}"));
        }
        for i in 1..SETTINGS_ROWS {
            n.wheel(-1.0);
            assert_eq!(settings::selected(n.m()), i, "wheel down to {i}");
        }
        for i in (0..SETTINGS_ROWS - 1).rev() {
            n.key(Key::ArrowUp);
            assert_eq!(settings::selected(n.m()), i, "Up to {i}");
        }
        assert_eq!(input_id(&n).as_deref(), Some("in:b"));
        assert!(ctl.opened().is_empty(), "moving opens nothing");
    }
}

#[test]
fn settings_left_and_right_change_only_the_highlighted_row() {
    let (mut n, _ctl) = settings_nav(LANDSCAPE);
    for _ in 0..4 {
        n.key(Key::ArrowDown);
    }
    let before = settings::rows(n.m());
    assert_eq!(before[4].0, "Rec Gain");
    n.key(Key::ArrowRight);
    let after = settings::rows(n.m());
    assert_ne!(after[4].1, before[4].1, "Right raises REC GAIN");
    for i in (0..SETTINGS_ROWS).filter(|&i| i != 4) {
        assert_eq!(after[i], before[i], "row {i} untouched");
    }
    n.key(Key::ArrowLeft);
    assert_eq!(settings::rows(n.m())[4], before[4], "Left lowers it back");
    assert_eq!(settings::selected(n.m()), 4, "and the highlight stays");
    for _ in 0..4 {
        n.key(Key::ArrowUp);
    }
    n.key(Key::ArrowRight);
    assert_eq!(
        input_id(&n).as_deref(),
        Some("in:c"),
        "Right steps the input"
    );
    n.key(Key::ArrowLeft);
    assert_eq!(input_id(&n).as_deref(), Some("in:b"));
}

#[test]
fn tapping_a_settings_row_highlights_it_and_a_second_tap_uses_it() {
    for size in [LANDSCAPE, PORTRAIT] {
        let (mut n, ctl) = settings_nav(size);
        for _ in 0..SETTINGS_ROWS {
            n.key(Key::ArrowDown);
        }
        let top = n.rows().top;
        let k = 8;
        assert_eq!(settings::rows(n.m())[k].0, "Knob FX Takeover");
        let at = n.row_rect(k).expect("Knob FX Takeover shown").center();
        let mode = settings::rows(n.m())[k].1.clone();
        let got = n.tap_at(at);
        assert_eq!(got, vec![PanelAction::Row(RowAction::Tap(k))], "{size:?}");
        assert_eq!(settings::selected(n.m()), k);
        assert_eq!(
            settings::rows(n.m())[k].1,
            mode,
            "the first tap only highlights"
        );
        assert_eq!(n.rows().top, top, "the list does not jump under the finger");
        n.tap_at(at);
        assert_eq!(settings::selected(n.m()), k, "the same row again");
        assert_ne!(settings::rows(n.m())[k].1, mode, "the second tap steps it");
        for _ in 0..2 {
            n.tap_at(at);
        }
        assert_eq!(
            settings::rows(n.m())[k].1,
            mode,
            "and goes round the three modes"
        );

        while n.row_rect(5).is_none() {
            n.key(Key::ArrowUp);
        }
        let out = n.row_rect(5).unwrap().center();
        n.tap_at(out);
        n.tap_at(out);
        assert_eq!(
            settings::selected(n.m()),
            5,
            "a read-only row is passed over"
        );
        assert!(n.status().contains("read-only"), "{}", n.status());
        assert_eq!(input_id(&n).as_deref(), Some("in:b"));
        assert!(ctl.opened().is_empty());
    }
}

#[test]
fn a_drag_on_the_display_scrolls_the_highlight_and_is_not_a_tap() {
    for size in [LANDSCAPE, PORTRAIT] {
        let (mut n, _ctl) = settings_nav(size);
        let rows = n.rows();
        let from = rows.shown[1].1.center();
        let mut got = n.touch(1, TouchPhase::Start, from);
        for step in 1..=6 {
            let y = from.y - rows.row_h * 0.5 * step as f32;
            got.extend(n.touch(1, TouchPhase::Move, pos2(from.x, y)));
        }
        got.extend(n.touch(1, TouchPhase::End, pos2(from.x, from.y - rows.row_h * 3.0)));
        assert_eq!(
            settings::selected(n.m()),
            3,
            "dragging up three rows goes down three"
        );
        assert!(!got.contains(&PanelAction::Row(RowAction::Tap(1))));
        let from = n.layout.display.center();
        n.touch(2, TouchPhase::Start, from);
        n.touch(2, TouchPhase::Move, from + vec2(0.0, rows.row_h * 2.2));
        n.touch(2, TouchPhase::End, from + vec2(0.0, rows.row_h * 2.2));
        assert_eq!(settings::selected(n.m()), 1, "dragging down goes up");
        assert_eq!(input_id(&n).as_deref(), Some("in:b"));
    }
}

#[test]
fn a_pad_chord_plays_while_a_finger_rests_on_the_display() {
    let (mut n, _ctl) = settings_nav(LANDSCAPE);
    let row = n.row_rect(2).unwrap().center();
    n.touch(1, TouchPhase::Start, row);
    let (p5, p6) = (n.layout.pad_rect(4).center(), n.layout.pad_rect(5).center());
    let got = n.frame(&[
        touch(2, TouchPhase::Start, p5),
        touch(3, TouchPhase::Start, p6),
    ]);
    let downs: Vec<usize> = got
        .iter()
        .filter_map(|a| match a {
            PanelAction::PadDown { pad, .. } => Some(*pad),
            _ => None,
        })
        .collect();
    assert_eq!(downs, vec![4, 5]);
    let got = n.frame(&[touch(2, TouchPhase::End, p5), touch(3, TouchPhase::End, p6)]);
    let ups = got
        .iter()
        .filter(|a| matches!(a, PanelAction::PadUp { .. }))
        .count();
    assert_eq!(ups, 2);
    assert_eq!(
        settings::selected(n.m()),
        0,
        "the resting finger moved nothing"
    );
    assert_eq!(
        n.touch(1, TouchPhase::End, row),
        vec![PanelAction::Row(RowAction::Tap(2))]
    );
    assert_eq!(settings::selected(n.m()), 2);
}

#[test]
fn the_input_picker_opens_with_right_and_closes_with_left() {
    let (mut n, ctl) = settings_nav(LANDSCAPE);
    let at = n.row_rect(0).unwrap().center();
    n.tap_at(at);
    assert_eq!(n.m().ui.settings.picking, Some(1), "the current input");
    n.key(Key::ArrowDown);
    assert_eq!(n.m().ui.settings.picking, Some(2));
    n.key(Key::ArrowLeft);
    assert_eq!(n.m().ui.settings.picking, None, "Left cancels");
    assert_eq!(input_id(&n).as_deref(), Some("in:b"));
    assert_eq!(n.m().screen, ScreenId::Settings);
    n.tap_at(at);
    n.key(Key::ArrowUp);
    n.key(Key::ArrowRight);
    assert_eq!(n.m().ui.settings.picking, None, "Right chooses");
    assert_eq!(input_id(&n).as_deref(), Some("in:a"));
    assert!(ctl.opened().is_empty());
}

fn midi_nav(size: [f32; 2]) -> Nav {
    let mut r = Rig::bundled();
    r.shift_pad(7);
    assert_eq!(r.m.screen, ScreenId::MidiConfig);
    Nav::new(r, size)
}

const MIDI_ROWS: usize = 14;

#[test]
fn midi_config_moves_with_the_keys_wheel_and_taps_and_changes_with_left_and_right() {
    for size in [LANDSCAPE, PORTRAIT] {
        let mut n = midi_nav(size);
        let start = midi_config::rows(n.m());
        for i in 1..MIDI_ROWS {
            n.key(Key::ArrowDown);
            assert_eq!(midi_config::selected(n.m()), i, "Down {i} at {size:?}");
            n.assert_highlight_shown(i, &format!("MIDI Config at {size:?}"));
        }
        for i in (0..MIDI_ROWS - 1).rev() {
            n.wheel(1.0);
            assert_eq!(midi_config::selected(n.m()), i, "wheel up to {i}");
            n.assert_highlight_shown(i, "MIDI Config wheel");
        }
        assert_eq!(midi_config::rows(n.m()), start, "moving changes nothing");

        let thru = start.iter().position(|r| r.0 == "MIDI Thru").unwrap();
        for _ in 0..thru {
            n.wheel(-1.0);
        }
        n.key(Key::ArrowRight);
        let on = midi_config::rows(n.m());
        assert_eq!(on[thru].1, "On");
        for i in (0..MIDI_ROWS).filter(|&i| i != thru) {
            assert_eq!(on[i], start[i], "row {i} untouched");
        }
        n.key(Key::ArrowLeft);
        assert_eq!(midi_config::rows(n.m())[thru].1, "Off");

        let at = n.row_rect(thru).unwrap().center();
        n.tap_at(at);
        assert_eq!(
            midi_config::rows(n.m())[thru].1,
            "On",
            "a tap on the highlight steps it"
        );
        n.tap_at(at);
        assert_eq!(midi_config::rows(n.m())[thru].1, "Off", "and round");
    }
}

#[test]
fn a_double_tap_on_reset_only_asks() {
    let mut n = midi_nav(LANDSCAPE);
    let thru = midi_config::rows(n.m())
        .iter()
        .position(|r| r.0 == "MIDI Thru")
        .unwrap();
    for _ in 0..thru {
        n.key(Key::ArrowDown);
    }
    n.key(Key::ArrowRight);
    for _ in 0..MIDI_ROWS {
        n.key(Key::ArrowDown);
    }
    let at = n.row_rect(MIDI_ROWS - 1).unwrap().center();
    n.tap_at(at);
    n.tap_at(at);
    assert!(n.status().contains("B3 YES"), "{}", n.status());
    assert_eq!(midi_config::rows(n.m())[thru].1, "On", "nothing was reset");
}

/// Renders the panel with the Settings row `at` highlighted, checks the highlight's pixels lie
/// inside the display, and leaves a PNG when `MPC_PANEL_PNG_DIR` is set.
fn shot(size: [f32; 2], at: usize, name: &str) {
    let (mut n, _ctl) = settings_nav(size);
    for _ in 0..at {
        n.key(Key::ArrowDown);
    }
    let (canvas, _) = render::render(&mut n.p, size, 1.0, &[]);
    assert_eq!(settings::selected(n.m()), at);
    let r = n.row_rect(at).expect("drawn").shrink(2.0);
    let lcd = gfx::lcd_rect(n.layout.display, n.layout.unit);
    assert!(lcd.contains_rect(r), "{name}");
    let sel = gfx::THEME.select.to_array();
    let near = |p: [u8; 3]| (0..3).all(|i| (i32::from(p[i]) - i32::from(sel[i])).abs() <= 6);
    let (x0, x1) = (r.left() as usize, r.right() as usize);
    let (y0, y1) = (r.top() as usize, r.bottom() as usize);
    let lit = (y0..y1)
        .flat_map(|y| (x0..x1).map(move |x| (x, y)))
        .filter(|&(x, y)| near(canvas.rgb(x, y)))
        .count();
    let all = (x1 - x0) * (y1 - y0);
    assert!(lit * 2 > all, "{name}: {lit} of {all} pixels highlighted");
    let rows = n.rows();
    let bright = |y0: f32, y1: f32| {
        let b = rows.bar;
        (y0 as usize..y1 as usize)
            .flat_map(|y| (b.left() as usize..b.right() as usize).map(move |x| (x, y)))
            .filter(|&(x, y)| canvas.rgb(x, y).iter().all(|c| *c > 200))
            .count()
    };
    let cap = rows.bar.width() * 1.2;
    let above = bright(rows.bar.top(), rows.bar.top() + cap);
    let below = bright(rows.bar.bottom() - cap, rows.bar.bottom());
    let more_below = rows.top + rows.shown.len() < SETTINGS_ROWS;
    assert_eq!(above > 4, rows.top > 0, "{name}: arrow above ({above} px)");
    assert_eq!(below > 4, more_below, "{name}: arrow below ({below} px)");
    if let Ok(dir) = std::env::var("MPC_PANEL_PNG_DIR") {
        let dir = std::path::Path::new(&dir);
        std::fs::create_dir_all(dir).unwrap();
        canvas.write_png(&dir.join(format!("{name}.png")));
    }
}

#[test]
fn the_highlighted_settings_row_is_drawn_inside_the_display_in_both_layouts() {
    for (size, layout) in [
        (LANDSCAPE, "landscape-1280x800"),
        (PORTRAIT, "portrait-400x860"),
    ] {
        for (at, which) in [(0, "first"), (6, "middle"), (SETTINGS_ROWS - 1, "last")] {
            shot(size, at, &format!("settings-{layout}-{which}"));
        }
    }
}

/// Up/Down, the wheel and a tap select alike on a list to pick from at row 0.
fn picks(mut n: Nav, name: &str, at: fn(&EngineModel) -> usize) {
    assert_eq!(at(n.m()), 0, "{name} starts at row 0");
    n.key(Key::ArrowDown);
    assert_eq!(at(n.m()), 1, "{name}: Down");
    n.key(Key::ArrowUp);
    assert_eq!(at(n.m()), 0, "{name}: Up");
    n.wheel(-1.0);
    assert_eq!(at(n.m()), 1, "{name}: wheel down");
    n.wheel(1.0);
    assert_eq!(at(n.m()), 0, "{name}: wheel up");
    n.key(Key::ArrowUp);
    assert_eq!(at(n.m()), 0, "{name}: the top holds");
    let row = n.row_rect(1).unwrap().center();
    let screen = n.m().screen;
    assert_eq!(n.tap_at(row), vec![PanelAction::Row(RowAction::Tap(1))]);
    assert_eq!(at(n.m()), 1, "{name}: a tap highlights");
    assert_eq!(n.m().screen, screen, "{name}: and does nothing else");
    n.assert_highlight_shown(1, name);
}

#[test]
fn every_other_list_selects_with_the_arrows_the_wheel_and_a_tap() {
    for size in [LANDSCAPE, PORTRAIT] {
        let mut r = Rig::bundled();
        r.shift_pad(15);
        assert_eq!(r.m.screen, ScreenId::Project);
        picks(Nav::new(r, size), "PROJECT", |m| m.ui.project.at);

        let mut r = Rig::bundled();
        r.shift_pad(11);
        for pad in [0, 1, 2] {
            r.hit(pad, 100);
            r.tap("b3");
        }
        r.m.ui.song.cursor = 0;
        picks(Nav::new(r, size), "SONG", |m| m.ui.song.cursor);

        let mut r = Rig::bundled();
        r.shift_tap("knobfx");
        r.m.ui.fx.at = 0;
        picks(Nav::new(r, size), "FX SELECT", |m| m.ui.fx.at);

        let mut r = Rig::bundled();
        r.tap("sampleselect");
        r.m.ui.menus.at = 0;
        picks(Nav::new(r, size), "SAMPLE SELECT", |m| m.ui.menus.at);

        let mut r = Rig::bundled();
        r.shift_pad(8);
        r.m.ui.menus.fader_target = 0;
        picks(Nav::new(r, size), "FADER", |m| m.ui.menus.fader_target);
    }
}

#[test]
fn left_on_a_list_to_pick_from_goes_back() {
    let mut r = Rig::bundled();
    r.shift_pad(8);
    let mut n = Nav::new(r, LANDSCAPE);
    n.key(Key::ArrowLeft);
    assert_eq!(n.m().screen, ScreenId::Sample, "Left closes the FADER menu");

    let mut r = Rig::bundled();
    r.shift_tap("knobfx");
    let mut n = Nav::new(r, LANDSCAPE);
    n.key(Key::ArrowLeft);
    assert_eq!(n.m().screen, ScreenId::FxSelect, "FX SELECT is not a menu");
    assert!(n.status().contains("ESC"), "{}", n.status());
}

#[test]
fn with_tap_tempo_held_left_and_right_still_set_the_tempo_on_a_list() {
    let (mut n, _ctl) = settings_nav(LANDSCAPE);
    let bpm = n.m().session.project.sequence_bpm(0);
    n.p.model.act(PanelAction::Press {
        control: "taptempo",
        contact: Contact::Key(Key::T),
        shift: false,
    });
    n.key(Key::ArrowRight);
    n.key(Key::ArrowRight);
    n.key(Key::ArrowLeft);
    n.p.model.act(PanelAction::Release {
        control: "taptempo",
        contact: Contact::Key(Key::T),
    });
    assert_eq!(n.m().session.project.sequence_bpm(0), bpm + 1.0);
    assert_eq!(
        input_id(&n).as_deref(),
        Some("in:b"),
        "the input is untouched"
    );
    assert_eq!(settings::selected(n.m()), 0);
}

#[test]
fn midi_config_taps_highlight_first_and_drags_scroll() {
    for size in [LANDSCAPE, PORTRAIT] {
        let mut n = midi_nav(size);
        let start = midi_config::rows(n.m());
        let at = n.row_rect(2).unwrap().center();
        n.tap_at(at);
        assert_eq!(midi_config::selected(n.m()), 2, "{size:?}");
        assert_eq!(
            midi_config::rows(n.m()),
            start,
            "the first tap changes nothing"
        );
        let h = n.rows().row_h;
        n.touch(1, TouchPhase::Start, at);
        n.touch(1, TouchPhase::Move, at - vec2(0.0, h * 2.1));
        n.touch(1, TouchPhase::End, at - vec2(0.0, h * 2.1));
        assert_eq!(
            midi_config::selected(n.m()),
            4,
            "a drag up two rows goes down two"
        );
        assert_eq!(midi_config::rows(n.m()), start);
    }
}

#[test]
fn the_mouse_clicks_and_drags_rows_like_a_finger() {
    let (mut n, _ctl) = settings_nav(LANDSCAPE);
    let click = |pos: Pos2, pressed: bool| Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    let at = n.row_rect(3).unwrap().center();
    let got = n.frame(&[Event::PointerMoved(at), click(at, true), click(at, false)]);
    assert_eq!(got, vec![PanelAction::Row(RowAction::Tap(3))]);
    assert_eq!(settings::selected(n.m()), 3);
    let h = n.rows().row_h;
    n.frame(&[click(at, true)]);
    n.frame(&[Event::PointerMoved(at + vec2(0.0, h * 2.2))]);
    let got = n.frame(&[click(at + vec2(0.0, h * 2.2), false)]);
    assert!(got.is_empty(), "{got:?}");
    assert_eq!(
        settings::selected(n.m()),
        1,
        "dragging down goes up the list"
    );
}

#[test]
fn read_only_rows_carry_a_lock() {
    let (n, _ctl) = settings_nav(LANDSCAPE);
    let Some(gfx::Screen::List(list)) = n.m().view().gfx else {
        panic!("Settings is a list");
    };
    let locked: Vec<&str> = list
        .rows
        .iter()
        .filter(|r| r.icon == gfx::Icon::Lock)
        .map(|r| r.label.as_str())
        .collect();
    assert_eq!(locked, ["Audio Output", "MIDI In", "MIDI Out"]);
    let n = midi_nav(LANDSCAPE);
    let Some(gfx::Screen::List(list)) = n.m().view().gfx else {
        panic!("MIDI Config is a list");
    };
    assert_eq!(list.rows[0].icon, gfx::Icon::Lock);
    assert_eq!(
        list.rows
            .iter()
            .filter(|r| r.icon == gfx::Icon::Lock)
            .count(),
        1
    );
}
