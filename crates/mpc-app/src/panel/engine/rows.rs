//! Every list on the display moves and is used the same way, whatever reaches it: the arrow
//! keys, the wheel over the display, a tap or a drag on a row. Moving the highlight is the
//! ENCODER's turn and using the highlighted row is its push, so each screen keeps its own
//! meaning for both; −/+ keep the guide's meaning (p.17) and do not come through here. With
//! TAP TEMPO held, Left and Right set the tempo as the ENCODER does.

use super::EngineModel;
use super::screen::{self, ScreenId};
use crate::panel::model::{RowAction, RowKind};

pub(super) fn act(m: &mut EngineModel, a: RowAction) {
    if let RowAction::Pads(show) = a {
        super::big::pads(m, show);
        return;
    }
    let s = screen::get(m.screen);
    let Some(kind) = s.rows(m) else {
        return;
    };
    if m.holds.is_down("taptempo") {
        let dir = match a {
            RowAction::Change(d) => d,
            RowAction::Open => 1,
            RowAction::Back => -1,
            _ => 0,
        };
        if dir != 0 {
            m.holds.use_all();
            let fine = m.shift();
            m.nudge_bpm(dir, fine);
            return;
        }
    }
    m.holds.use_all();
    match a {
        RowAction::Move(n) => s.turn_encoder(m, n, false),
        RowAction::Tap(i) | RowAction::Go(i) if m.screen == ScreenId::Menu => {
            super::menu::run(m, i);
        }
        RowAction::Tap(i) | RowAction::Go(i) if m.screen == ScreenId::Lessons => {
            super::learn::list::go(m, i);
        }
        RowAction::Select(i) | RowAction::Go(i) => {
            if !highlight(m, i) {
                return;
            }
            if matches!(a, RowAction::Go(_)) {
                s.push(m, false);
            } else {
                super::preview::again(m);
            }
        }
        RowAction::Tap(i) => {
            let Some((Some(at), len)) = super::paint_lists::rows_at(m) else {
                return;
            };
            if i >= len {
                return;
            }
            if i == at {
                s.push(m, false);
            } else {
                s.turn_encoder(m, i as i32 - at as i32, false);
            }
        }
        RowAction::Change(dir) if kind == RowKind::Values => {
            s.minus_plus(m, dir);
        }
        RowAction::Change(_) | RowAction::Open => {
            s.push(m, false);
        }
        RowAction::Pads(_) => {}
        RowAction::Back => {
            if !s.back(m) {
                if m.screen.is_menu() {
                    m.close_menu();
                } else {
                    m.say(format!(
                        "nothing to go back to on {}: ESC leaves it",
                        m.title()
                    ));
                }
            }
        }
    }
}

/// Moves the highlight to row `i` as the encoder would; false when there is no such row.
fn highlight(m: &mut EngineModel, i: usize) -> bool {
    let Some((Some(at), len)) = super::paint_lists::rows_at(m) else {
        return false;
    };
    if i >= len {
        return false;
    }
    if i != at {
        screen::get(m.screen).turn_encoder(m, i as i32 - at as i32, false);
    }
    true
}
