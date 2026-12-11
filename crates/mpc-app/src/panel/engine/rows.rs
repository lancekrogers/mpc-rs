//! Every list on the display moves and is used the same way, whatever reaches it: the arrow
//! keys, the wheel over the display, a tap or a drag on a row. Moving the highlight is the
//! ENCODER's turn and using the highlighted row is its push, so each screen keeps its own
//! meaning for both; −/+ keep the guide's meaning (p.17) and do not come through here. With
//! TAP TEMPO held, Left and Right set the tempo as the ENCODER does.

use super::EngineModel;
use super::screen;
use crate::panel::model::{RowAction, RowKind};

pub(super) fn act(m: &mut EngineModel, a: RowAction) {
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
