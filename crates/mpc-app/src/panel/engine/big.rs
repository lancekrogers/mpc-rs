//! Large touch sheets on top of the device's pages. MENU always opens as one. A long list
//! (SAMPLE SELECT, Project, Settings, MIDI Config, FX SELECT, Song) is also shown big over the
//! pads when Big Lists is on, while the display keeps the device's own page; the rows are the
//! display's rows, so the encoder, −/+ and the keys move both. Big Lists follows the screen
//! until it is set: on where touch was seen, off otherwise.

use super::EngineModel;
use super::screen::{self, ScreenId};
use crate::panel::gfx::Ink;
use crate::panel::model::{Sheet, SheetAct, SheetItem, SheetKind};

#[derive(Debug, Default)]
pub struct BigUi {
    /// Set in Settings; None follows the screen.
    pub setting: Option<bool>,
    /// Touch was seen this launch.
    pub touch: bool,
    /// PADS moved the big list off the pads until the page is left.
    pub hidden: bool,
}

/// Big Lists in effect.
pub fn on(m: &EngineModel) -> bool {
    m.ui.big.setting.unwrap_or(m.ui.big.touch)
}

/// Settings' words for it.
pub fn setting_text(m: &EngineModel) -> String {
    let word = if on(m) { "ON" } else { "OFF" };
    match m.ui.big.setting {
        Some(_) => word.into(),
        None => format!("{word} (auto: touch)"),
    }
}

/// Settings stepped it: up turns it on, down off; `round` flips it.
pub fn step(m: &mut EngineModel, dir: i32, round: bool) {
    let next = if round { !on(m) } else { dir > 0 };
    m.ui.big.setting = Some(next);
    m.say(if next {
        "big lists on: long lists open over the pads"
    } else {
        "big lists off: lists stay on the display"
    });
}

fn has_big_list(s: ScreenId) -> bool {
    matches!(
        s,
        ScreenId::Browser
            | ScreenId::Project
            | ScreenId::Settings
            | ScreenId::MidiConfig
            | ScreenId::FxSelect
            | ScreenId::Song
    )
}

/// This page can show its list big now (whether shown or moved off the pads).
pub fn offered(m: &EngineModel) -> bool {
    on(m) && has_big_list(m.screen)
}

/// The big list covers the pads now.
pub fn shown(m: &EngineModel) -> bool {
    offered(m) && !m.ui.big.hidden
}

/// PADS (true) or the coach line (false) moved the list off or back over the pads.
pub fn pads(m: &mut EngineModel, show_pads: bool) {
    if !offered(m) {
        return;
    }
    m.ui.big.hidden = show_pads;
    m.say(if show_pads {
        "the pads play; tap the coach line for the big list"
    } else {
        "big list over the pads"
    });
}

pub fn sheet(m: &EngineModel) -> Option<Sheet> {
    if m.screen == ScreenId::Menu {
        return Some(menu(m));
    }
    if m.screen == ScreenId::Lessons {
        return Some(super::learn::list::sheet(m));
    }
    if !shown(m) {
        return None;
    }
    let list = super::paint_lists::list(m, false)?;
    let items = list
        .rows
        .iter()
        .map(|r| {
            let label = if r.middle.is_empty() {
                r.label.clone()
            } else {
                format!("{}  {}", r.label, r.middle)
            };
            SheetItem::Row {
                label,
                detail: r.value.clone(),
                dim: r.ink == Ink::Dim,
                mark: matches!(r.ink, Ink::Green | Ink::Magenta),
            }
        })
        .collect();
    Some(Sheet {
        kind: SheetKind::List,
        title: screen::get(m.screen).title(m),
        items,
        selected: list.selected,
        act: act(m, list.selected),
    })
}

fn menu(m: &EngineModel) -> Sheet {
    let mut items = Vec::new();
    let mut task = "";
    for e in super::menu::ENTRIES.iter() {
        if e.task != task {
            task = e.task;
            items.push(SheetItem::Heading(task.into()));
        }
        items.push(SheetItem::Row {
            label: e.name.into(),
            detail: e.combo.into(),
            dim: false,
            mark: false,
        });
    }
    Sheet {
        kind: SheetKind::Menu,
        title: "MENU  every page, and its buttons".into(),
        items,
        selected: Some(m.ui.menu.at),
        act: SheetAct::Go,
    }
}

/// What the highlighted row's button does on this page.
fn act(m: &EngineModel, at: Option<usize>) -> SheetAct {
    use super::browser::Menu;
    let at = at.unwrap_or(0);
    let word = |w: &str| SheetAct::Use(w.into());
    match m.screen {
        ScreenId::Browser => match &m.ui.browser.menu {
            Some(Menu::Delete { .. }) => SheetAct::Wait,
            Some(_) => word("SELECT"),
            None => {
                let (rows, _) = super::browser::browser_rows(m);
                match rows.get(at) {
                    Some((true, _)) => word("OPEN"),
                    Some(_) => word("LOAD"),
                    None => SheetAct::Wait,
                }
            }
        },
        ScreenId::Project if m.ui.project.confirm_new => SheetAct::Wait,
        ScreenId::Project => word("GO"),
        ScreenId::Settings if m.ui.settings.picking.is_some() => word("SELECT"),
        ScreenId::Settings if super::settings::read_only(m, at) => SheetAct::Wait,
        ScreenId::MidiConfig if super::midi_config::read_only(at) => SheetAct::Wait,
        ScreenId::Settings | ScreenId::MidiConfig => SheetAct::Change,
        ScreenId::FxSelect => word("CHOOSE"),
        ScreenId::Song => word("INSERT"),
        _ => SheetAct::Wait,
    }
}

/// The coach line while a big list is offered, or None to say the page's own line.
pub fn coach(m: &EngineModel) -> Option<String> {
    if !offered(m) {
        return None;
    }
    if m.ui.big.hidden {
        return Some("Pads play - tap here to show the big list again".into());
    }
    let word = match act(m, Some(highlight(m))) {
        SheetAct::Use(w) => w,
        SheetAct::Change => "- or +".into(),
        _ => "B3".into(),
    };
    Some(format!(
        "Pads under the list don't play. Tap a row, then {word}; PADS hides it"
    ))
}

fn highlight(m: &EngineModel) -> usize {
    super::paint_lists::rows_at(m)
        .and_then(|(at, _)| at)
        .unwrap_or(0)
}
