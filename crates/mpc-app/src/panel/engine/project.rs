//! The Project menu (SHIFT+PAD 16): Save, Save As with a typed name, New (B3 confirms, B1
//! cancels), Load a project beside this one, and what the project folder holds.

use std::path::{Path, PathBuf};

use mpc_core::project::PROJECT_FILE;

use super::EngineModel;
use super::name::{self, NameFor};
use super::screen::{Button, Screen};
use crate::panel::data::{List, ScreenData};
use crate::panel::model::{Line, Span, Tone};
use crate::session::Session;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Item {
    Save,
    SaveAs,
    New,
    Load(usize),
}

#[derive(Debug, Default)]
pub struct ProjectUi {
    pub at: usize,
    /// New Project waiting for B3.
    pub confirm_new: bool,
    /// Project folders beside this one, read when the menu opens.
    pub others: Vec<PathBuf>,
}

fn items(m: &EngineModel) -> Vec<Item> {
    let mut out = vec![Item::Save, Item::SaveAs, Item::New];
    out.extend((0..m.ui.project.others.len()).map(Item::Load));
    out
}

fn item_text(m: &EngineModel, it: Item) -> String {
    match it {
        Item::Save => "SAVE".into(),
        Item::SaveAs => "SAVE AS...".into(),
        Item::New => "NEW PROJECT".into(),
        Item::Load(i) => format!("LOAD {}", folder(&m.ui.project.others[i])),
    }
}

fn folder(p: &Path) -> String {
    p.file_name()
        .map_or_else(|| "?".into(), |n| n.to_string_lossy().into_owned())
}

/// Project folders next to `dir`, by name.
pub fn siblings(dir: &Path) -> Vec<PathBuf> {
    let Some(parent) = dir.parent() else {
        return Vec::new();
    };
    let Ok(read) = std::fs::read_dir(parent) else {
        return Vec::new();
    };
    let mut out: Vec<PathBuf> = read
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p != dir && p.join(PROJECT_FILE).is_file())
        .collect();
    out.sort();
    out
}

fn storage(m: &EngineModel) -> String {
    let Some(dir) = &m.session.dir else {
        return "not saved: start with --project DIR".into();
    };
    let samples = std::fs::read_dir(dir.join("samples"))
        .map(|r| {
            r.filter_map(|e| e.ok()?.metadata().ok())
                .fold((0usize, 0u64), |(n, b), md| (n + 1, b + md.len()))
        })
        .unwrap_or((0, 0));
    format!(
        "{}: {} sample files, {:.1} MB",
        folder(dir),
        samples.0,
        samples.1 as f64 / 1e6
    )
}

fn beside(m: &EngineModel, name: &str) -> Option<PathBuf> {
    let dir = m.session.dir.as_ref()?;
    Some(dir.parent()?.join(name))
}

/// Save As, after the name entry.
pub fn save_as(m: &mut EngineModel, name: &str) {
    let Some(dir) = beside(m, name) else {
        m.say("Save As needs a project folder (--project DIR)");
        return;
    };
    match m.session.save_as(&dir) {
        Ok(()) => m.say(format!("saved as {name}")),
        Err(e) => m.say(format!("not saved: {e}")),
    }
}

fn new_project(m: &mut EngineModel) {
    let Some(dir) = m.session.dir.clone() else {
        m.say("New Project needs a project folder (--project DIR)");
        return;
    };
    let parent = dir.parent().unwrap_or(Path::new(".")).to_path_buf();
    let target = (1..)
        .map(|n| parent.join(format!("untitled-{n}")))
        .find(|p| !p.exists())
        .unwrap_or_else(|| parent.join("untitled"));
    let (session, kit) = Session::blank(&target);
    m.replace_session(session, kit);
    m.close_menu();
    m.say(format!("new project {}", folder(&target)));
}

fn load(m: &mut EngineModel, i: usize) {
    let dir = m.ui.project.others[i].clone();
    match Session::open(&dir) {
        Ok((session, kit)) => {
            let note = Session::missing_note(&kit);
            m.replace_session(session, kit);
            m.close_menu();
            m.say(note.unwrap_or_else(|| format!("loaded {}", folder(&dir))));
        }
        Err(e) => m.say(format!("{} not loaded: {e}", folder(&dir))),
    }
}

fn run(m: &mut EngineModel) {
    let list = items(m);
    let Some(&it) = list.get(m.ui.project.at) else {
        return;
    };
    match it {
        Item::Save => {
            let _ = m.session.save();
        }
        Item::SaveAs => {
            if m.session.dir.is_none() {
                m.say("Save As needs a project folder (--project DIR)");
                return;
            }
            let initial = m.session.project.name.clone();
            name::open(
                m,
                "SAVE PROJECT",
                &initial,
                "a new folder beside this project".into(),
                NameFor::SaveProject,
            );
        }
        Item::New => {
            m.ui.project.confirm_new = true;
            m.say("NEW PROJECT: B3 Do It, B1 Cancel (unsaved changes are saved first)");
        }
        Item::Load(i) => load(m, i),
    }
}

pub struct ProjectScreen;
pub static PROJECT: ProjectScreen = ProjectScreen;

impl Screen for ProjectScreen {
    fn title(&self, m: &EngineModel) -> String {
        format!(
            "PROJECT  {}{}",
            m.session.project.name,
            if m.session.dirty { " (changed)" } else { "" }
        )
    }

    fn body(&self, m: &EngineModel, out: &mut Vec<Line>) {
        out.push(Line(vec![Span::new(storage(m), Tone::Dim)]));
        if m.ui.project.confirm_new {
            out.push(Line::default());
            out.push(Line::plain("  start a NEW PROJECT?"));
            out.push(Line::plain("  B3 Do It   B1 Cancel"));
            return;
        }
        let list = items(m);
        let at = m.ui.project.at.min(list.len() - 1);
        let first = at.saturating_sub(7);
        for (i, it) in list.iter().enumerate().skip(first).take(8) {
            let span = Span::new(super::view::fit(&item_text(m, *it), 40), Tone::Text);
            out.push(Line(vec![if i == at { span.on(Tone::Cyan) } else { span }]));
        }
        out.push(Line(vec![Span::new(
            "changes save by themselves; quitting saves",
            Tone::Faint,
        )]));
    }

    fn button(&self, m: &EngineModel, b: usize, _shift: bool) -> Option<Button> {
        match b {
            0 => Some(Button::new("CANCEL", false)),
            2 => Some(Button::new("DO IT", m.ui.project.confirm_new)),
            _ => None,
        }
    }

    fn press(&self, m: &mut EngineModel, b: usize, _shift: bool) {
        if b == 0 {
            if m.ui.project.confirm_new {
                m.ui.project.confirm_new = false;
                m.say("new project cancelled");
            } else {
                m.close_menu();
            }
        } else if m.ui.project.confirm_new {
            m.ui.project.confirm_new = false;
            new_project(m);
        } else {
            run(m);
        }
    }

    fn encoder(&self, _m: &EngineModel) -> Option<&'static str> {
        Some("item")
    }

    fn turn_encoder(&self, m: &mut EngineModel, dir: i32, _shift: bool) {
        let n = items(m).len() as i32;
        m.ui.project.at = (m.ui.project.at as i32 + dir).clamp(0, n - 1) as usize;
        m.ui.project.confirm_new = false;
    }

    fn push(&self, m: &mut EngineModel, _shift: bool) -> bool {
        if m.ui.project.confirm_new {
            m.say("NEW PROJECT: B3 Do It (a push does not confirm)");
        } else {
            run(m);
        }
        true
    }

    fn minus_plus(&self, m: &mut EngineModel, dir: i32) -> bool {
        self.turn_encoder(m, dir, false);
        true
    }

    fn data(&self, m: &EngineModel) -> ScreenData {
        let list = items(m);
        ScreenData {
            page: storage(m),
            list: Some(List {
                title: "PROJECT".into(),
                rows: list.iter().map(|it| item_text(m, *it)).collect(),
                selected: Some(m.ui.project.at),
                marked: Vec::new(),
            }),
            ..ScreenData::default()
        }
    }

    fn enter(&self, m: &mut EngineModel) {
        m.ui.project.at = 0;
        m.ui.project.confirm_new = false;
        m.ui.project.others = m.session.dir.as_deref().map(siblings).unwrap_or_default();
    }
}
