//! LEARN: the lessons in order, each marked when done. A tap or a push starts one.

use super::super::EngineModel;
use super::super::screen::{Button, Screen, ScreenId};
use super::LESSONS;
use crate::panel::model::{RowKind, Sheet, SheetAct, SheetItem, SheetKind};

pub const TITLE: &str = "LEARN  short lessons, about two minutes each";

pub fn open(m: &mut EngineModel) {
    m.ui.learn.armed = false;
    m.ui.learn.card = None;
    if m.screen != ScreenId::Lessons {
        m.set_screen(ScreenId::Lessons);
    }
}

/// Each lesson's row: its number and name, and whether it is done.
pub fn rows(m: &EngineModel) -> Vec<(String, String)> {
    LESSONS
        .iter()
        .enumerate()
        .map(|(i, l)| {
            let done = m.ui.learn.done.contains(l.id);
            (
                format!("{}. {}", i + 1, l.name),
                if done { "DONE" } else { "2 MIN" }.to_string(),
            )
        })
        .collect()
}

pub fn sheet(m: &EngineModel) -> Sheet {
    Sheet {
        kind: SheetKind::Menu,
        title: TITLE.into(),
        items: rows(m)
            .into_iter()
            .map(|(label, detail)| SheetItem::Row {
                mark: detail == "DONE",
                label,
                detail,
                dim: false,
            })
            .collect(),
        selected: Some(m.ui.learn.at),
        act: SheetAct::Go,
    }
}

pub fn coach(m: &EngineModel) -> String {
    let done = LESSONS
        .iter()
        .filter(|l| m.ui.learn.done.contains(l.id))
        .count();
    format!(
        "{done} of {} done. Tap a lesson to start it; your project waits untouched",
        LESSONS.len()
    )
}

pub fn go(m: &mut EngineModel, i: usize) {
    m.ui.learn.at = i.min(LESSONS.len() - 1);
    super::start(m, i);
}

pub struct LessonsScreen;
pub static LESSONS_SCREEN: LessonsScreen = LessonsScreen;

impl Screen for LessonsScreen {
    fn title(&self, _m: &EngineModel) -> String {
        TITLE.into()
    }

    fn rows(&self, _m: &EngineModel) -> Option<RowKind> {
        Some(RowKind::Pick)
    }

    fn button(&self, _m: &EngineModel, b: usize, _shift: bool) -> Option<Button> {
        match b {
            0 => Some(Button::new("CLOSE", false)),
            2 => Some(Button::new("START", false)),
            _ => None,
        }
    }

    fn press(&self, m: &mut EngineModel, b: usize, _shift: bool) {
        if b == 0 {
            m.close_menu();
        } else {
            go(m, m.ui.learn.at);
        }
    }

    fn encoder(&self, _m: &EngineModel) -> Option<&'static str> {
        Some("lesson")
    }

    fn turn_encoder(&self, m: &mut EngineModel, dir: i32, _shift: bool) {
        let n = LESSONS.len() as i32;
        m.ui.learn.at = (m.ui.learn.at as i32 + dir).clamp(0, n - 1) as usize;
    }

    fn push(&self, m: &mut EngineModel, _shift: bool) -> bool {
        go(m, m.ui.learn.at);
        true
    }

    fn minus_plus(&self, m: &mut EngineModel, dir: i32) -> bool {
        self.turn_encoder(m, super::super::screen::list_step(dir), false);
        true
    }
}
