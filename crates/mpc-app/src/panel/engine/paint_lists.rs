//! The graphical display's lists (Song, Project, SAMPLE SELECT, Fader, MIDI Config, FX
//! SELECT, Resample), pad grids (Pad FX, Flex Beat, Time Correct) and name entry.

use mpc_core::fx::flex_beat::flex_pads;
use mpc_core::fx::knob::knob_fx_names;

const CLOSES: &str = if crate::host::DESKTOP {
    "ESC or B1 closes  "
} else {
    "B1 closes  "
};

use super::EngineModel;
use super::paint::{bank_pads, params, status};
use super::screen::{self, ScreenId};
use crate::panel::gfx::{
    self, Button, Cell, CellState, Footer, GridScreen, Icon, Ink, ListScreen, NameScreen, Row,
};

pub fn screen(m: &EngineModel, shift: bool) -> Option<gfx::Screen> {
    Some(match m.screen {
        ScreenId::Name => gfx::Screen::NameEntry(name(m, shift)),
        ScreenId::PadFx | ScreenId::FlexBeat | ScreenId::TimeCorrect => {
            gfx::Screen::Grid(grid(m, shift))
        }
        _ => gfx::Screen::List(list(m, shift)?),
    })
}

/// The highlighted row of the list the display shows, and how many rows it lists.
pub fn rows_at(m: &EngineModel) -> Option<(Option<usize>, usize)> {
    list(m, false).map(|l| (l.selected, l.rows.len()))
}

/// A row the app cannot change: locked and dim.
fn fixed(row: Row) -> Row {
    Row {
        icon: Icon::Lock,
        ink: Ink::Dim,
        ..row
    }
}

fn buttons(m: &EngineModel, shift: bool) -> [Option<Button>; 3] {
    std::array::from_fn(|b| {
        screen::button_for(m, b, shift).map(|btn| Button::boxed(btn.label, btn.active))
    })
}

fn plain(icon: Icon, rows: Vec<String>) -> Vec<Row> {
    rows.into_iter().map(|r| Row::new(icon, r, "")).collect()
}

pub(super) fn list(m: &EngineModel, shift: bool) -> Option<ListScreen> {
    let p = &m.session.project;
    let (rows, selected, footer, with_params) = match m.screen {
        ScreenId::Song => {
            let live = m.controller().and_then(|c| c.status().song_pos());
            let rows = p
                .song
                .iter()
                .enumerate()
                .map(|(i, &s)| Row {
                    icon: if live == Some(i) {
                        Icon::Note
                    } else {
                        Icon::None
                    },
                    label: format!("{:>2}  Seq {:02}", i + 1, s + 1),
                    middle: format!("{} bars", p.sequences[s].bars),
                    value: format!("{:.1}", p.sequence_bpm(s)),
                    ..Row::default()
                })
                .collect();
            let footer = Footer {
                dim: "picked ".into(),
                bright: format!("Seq {:02}", m.ui.song.pick + 1),
            };
            (
                rows,
                (!p.song.is_empty()).then_some(m.ui.song.cursor),
                Some(footer),
                false,
            )
        }
        ScreenId::Project => {
            let footer = Footer {
                dim: String::new(),
                bright: super::project::storage(m),
            };
            (
                plain(Icon::Project, super::project::rows(m)),
                Some(m.ui.project.at),
                Some(footer),
                false,
            )
        }
        ScreenId::Browser => {
            let (rows, on) = super::browser::browser_rows(m);
            let rows = rows
                .into_iter()
                .enumerate()
                .map(|(i, (folder, r))| Row {
                    ink: if Some(i) == on { Ink::Green } else { Ink::Text },
                    ..Row::new(if folder { Icon::Folder } else { Icon::File }, r, "")
                })
                .collect();
            let footer = Footer {
                dim: format!("{}/  pad ", m.ui.browser.folder),
                bright: m.pad_label(m.sel),
            };
            (
                rows,
                Some(super::browser::highlight(m)),
                Some(footer),
                false,
            )
        }
        ScreenId::Fader => {
            let pad = m.pad(m.sel);
            let rows = super::menus::FADER_TARGETS
                .iter()
                .map(|t| Row::new(Icon::None, t.label(pad), ""))
                .collect();
            (rows, Some(m.ui.menus.fader_target), None, false)
        }
        ScreenId::MidiConfig => {
            let rows = super::midi_config::rows(m)
                .into_iter()
                .enumerate()
                .map(|(i, (label, value))| {
                    let row = Row::new(Icon::Midi, label, value);
                    if super::midi_config::read_only(i) {
                        fixed(row)
                    } else {
                        row
                    }
                })
                .collect();
            (rows, Some(super::midi_config::selected(m)), None, true)
        }
        ScreenId::Settings => {
            let icon = if m.ui.settings.picking.is_some() {
                Icon::Input
            } else {
                Icon::None
            };
            let rows = super::settings::rows(m)
                .into_iter()
                .enumerate()
                .map(|(i, (label, value))| {
                    let row = Row::new(icon, label, value);
                    if super::settings::read_only(m, i) {
                        fixed(row)
                    } else {
                        row
                    }
                })
                .collect();
            let footer = Footer {
                dim: "input ".into(),
                bright: super::settings::input_label(m),
            };
            (
                rows,
                Some(super::settings::highlight(m)),
                Some(footer),
                false,
            )
        }
        ScreenId::FxSelect => {
            let rows = knob_fx_names()
                .into_iter()
                .map(|n| Row {
                    ink: if n == m.session.fx.knob_fx.kind {
                        Ink::Magenta
                    } else {
                        Ink::Text
                    },
                    ..Row::new(Icon::Fx, n, "")
                })
                .collect();
            (rows, Some(m.ui.fx.at), None, true)
        }
        ScreenId::Resample => (
            plain(Icon::Input, super::resample::rows(m)),
            None,
            None,
            false,
        ),
        ScreenId::Menu => {
            let rows = super::menu::rows(m)
                .into_iter()
                .map(|(label, combo)| Row::new(Icon::None, label, combo))
                .collect();
            let footer = Footer {
                dim: CLOSES.into(),
                bright: "tap a row, or push".into(),
            };
            (rows, Some(m.ui.menu.at), Some(footer), false)
        }
        ScreenId::Lessons => {
            let rows = super::learn::list::rows(m)
                .into_iter()
                .map(|(label, done)| Row::new(Icon::None, label, done))
                .collect();
            let footer = Footer {
                dim: CLOSES.into(),
                bright: "tap a lesson, or push".into(),
            };
            (rows, Some(m.ui.learn.at), Some(footer), false)
        }
        ScreenId::ResamplePads => {
            let ui = &m.ui.resample_pads;
            let pads: Vec<String> = ui.pads.iter().map(|&p| m.pad_label(p)).collect();
            let rows = vec![
                Row::new(Icon::None, "1 Pads to keep", pads.join(" ")),
                Row::new(Icon::None, "2 Effect", super::resample_pads::fx_label(m)),
                Row::new(
                    Icon::None,
                    "3 Destination pad",
                    if ui.replace {
                        "replace events"
                    } else {
                        "keep events"
                    },
                ),
            ];
            let at = ui.step as usize;
            (rows, Some(at), None, false)
        }
        _ => return None,
    };
    Some(ListScreen {
        status: status(m),
        buttons: buttons(m, shift),
        rows,
        selected,
        top: 0,
        footer,
        params: with_params.then(|| params(m, shift, None)),
        select_ink: None,
    })
}

fn grid(m: &EngineModel, shift: bool) -> GridScreen {
    let cells = match m.screen {
        ScreenId::PadFx => {
            let on = super::pad_fx::engaged(m);
            (0..16)
                .map(|i| {
                    let e = on.iter().find(|e| e.0 == i);
                    let name = super::pad_fx::pad_spec(i).name;
                    Cell {
                        label: match e {
                            Some((_, a, _)) => format!("{name} {:.0}%", a * 100.0),
                            None => name.to_string(),
                        },
                        state: match e {
                            Some((_, _, false)) => CellState::Muted,
                            Some(_) => CellState::On,
                            None if i == m.ui.fx.pad_sel => CellState::Selected,
                            None => CellState::Off,
                        },
                        ink: if m.ui.fx.latched.contains_key(&i) {
                            Ink::Green
                        } else {
                            Ink::Amber
                        },
                        level: e.map(|e| e.1 as f32),
                        ..Cell::default()
                    }
                })
                .collect()
        }
        ScreenId::FlexBeat => flex_pads()
            .iter()
            .enumerate()
            .map(|(i, name)| Cell {
                label: name.to_string(),
                state: if i == m.ui.fx.flex_pad {
                    CellState::On
                } else {
                    CellState::Off
                },
                ink: Ink::Amber,
                ..Cell::default()
            })
            .collect(),
        _ => bank_pads(m)
            .map(|pad| {
                let picked = m.ui.seq.tc_all || m.ui.seq.tc_pads.contains(&(pad as u8));
                Cell {
                    label: m.sample_name(pad).unwrap_or(&m.pad_label(pad)).to_string(),
                    state: if picked {
                        CellState::On
                    } else {
                        CellState::Off
                    },
                    ink: Ink::Blue,
                    ..Cell::default()
                }
            })
            .collect(),
    };
    let big = (m.screen == ScreenId::TimeCorrect).then(|| m.session.project.q.name().to_string());
    GridScreen {
        status: status(m),
        buttons: buttons(m, shift),
        cells,
        big,
        params: Some(params(m, shift, None)),
    }
}

fn name(m: &EngineModel, shift: bool) -> NameScreen {
    let n = &m.ui.name;
    NameScreen {
        status: status(m),
        buttons: buttons(m, shift),
        prompt: n.title.clone(),
        name: n.chars.iter().collect(),
        cursor: n.pos,
        target: n.hint.clone(),
        shift,
    }
}
