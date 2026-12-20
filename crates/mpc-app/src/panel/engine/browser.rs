//! SAMPLE SELECT: the samples the kit holds and the project's `samples/` as a tree, folders
//! first. The ENCODER (or −/+) browses, a push opens a folder or loads a sample onto the
//! selected pad, B1 goes back up a folder and closes at the top. B3 turns the preview of the
//! highlighted sample off and on. SHIFT+B3 opens the file menu: new folder, rename, move,
//! delete (into `samples/.trash`) and restore.

use std::path::Path;
use std::sync::Arc;

use mpc_core::sample_edit::{PadPatch, assign_sample};
use mpc_core::wav::read_wav;

use super::EngineModel;
use super::name::NameFor;
use super::sample_files::{self as files, Done, ROOT};
use super::screen::{Button, Screen, ScreenId};
use crate::panel::model::RowKind;

#[derive(Debug, Clone, PartialEq)]
pub enum Menu {
    Actions(usize),
    MoveTo { at: usize, rel: String },
    Delete { rel: String, pads: usize },
}

#[derive(Debug)]
pub struct BrowserUi {
    /// The open folder, `samples` at the top.
    pub folder: String,
    pub menu: Option<Menu>,
    /// The last file deleted: where it is in the trash and where it was.
    pub deleted: Option<(String, String)>,
    /// What a name entry opened from here names.
    pub naming: Option<String>,
}

impl Default for BrowserUi {
    fn default() -> Self {
        Self {
            folder: ROOT.into(),
            menu: None,
            deleted: None,
            naming: None,
        }
    }
}

#[derive(Debug, Clone)]
enum Entry {
    Folder(String),
    Loaded(usize),
    File(String),
}

const ACTIONS: [&str; 5] = [
    "NEW FOLDER",
    "RENAME",
    "MOVE TO FOLDER",
    "DELETE",
    "RESTORE LAST DELETED",
];
const IMPORT: &str = "IMPORT FROM FILES";

/// The file menu: the actions, and bringing files in where the system has a picker.
fn actions(m: &EngineModel) -> impl Iterator<Item = &'static str> {
    ACTIONS.into_iter().chain(m.host.as_ref().map(|_| IMPORT))
}

/// Highlights the file `rel`, if it is in the open folder.
pub(super) fn show(m: &mut EngineModel, rel: &str) {
    let at = entries(m)
        .iter()
        .position(|e| matches!(e, Entry::File(r) if r == rel));
    m.ui.menus.at = at.unwrap_or(0);
}

fn library_path_of(m: &EngineModel, i: usize) -> Option<&str> {
    let id = m.kit.sample_names.get(i)?;
    m.session
        .project
        .library
        .iter()
        .find(|e| e.id() == id)
        .map(|e| e.path())
}

fn entries(m: &EngineModel) -> Vec<Entry> {
    let folder = m.ui.browser.folder.as_str();
    let top = folder == ROOT;
    let (dirs, names) = m
        .session
        .dir
        .as_deref()
        .map(|d| files::list(d, folder))
        .unwrap_or_default();
    let mut out: Vec<Entry> = dirs
        .iter()
        .map(|d| Entry::Folder(files::join(folder, d)))
        .collect();
    let mut known = Vec::new();
    for i in 0..m.kit.samples.len() {
        let at = library_path_of(m, i);
        if let Some(p) = at {
            known.push(p.to_string());
        }
        let here = match at.and_then(files::folder_of) {
            Some(f) => f == folder,
            None => top,
        };
        if here {
            out.push(Entry::Loaded(i));
        }
    }
    out.extend(
        names
            .into_iter()
            .map(|n| files::join(folder, &n))
            .filter(|rel| !known.contains(&files::library_path(rel)))
            .map(Entry::File),
    );
    out
}

/// The file behind an entry, relative to the project folder.
fn rel_of(m: &EngineModel, e: &Entry) -> Option<String> {
    match e {
        Entry::Folder(r) | Entry::File(r) => Some(r.clone()),
        Entry::Loaded(i) => library_path_of(m, *i)
            .filter(|p| files::folder_of(p).is_some())
            .map(|p| p.trim_start_matches("./").to_string()),
    }
}

fn entry_name(m: &EngineModel, e: &Entry) -> String {
    match e {
        Entry::Folder(r) => format!("{}/", files::name(r)),
        Entry::Loaded(i) => m.kit.sample_names[*i].clone(),
        Entry::File(r) => files::name(r).to_string(),
    }
}

/// SAMPLE SELECT's rows as shown (folder rows first), and the one on the selected pad.
pub(super) fn browser_rows(m: &EngineModel) -> (Vec<(bool, String)>, Option<usize>) {
    if let Some(menu) = &m.ui.browser.menu {
        let rows: Vec<String> = match menu {
            Menu::Actions(_) => actions(m).map(str::to_string).collect(),
            Menu::MoveTo { .. } => move_targets(m),
            Menu::Delete { rel, pads } => vec![
                format!("DELETE {}?", files::name(rel)),
                if *pads == 0 {
                    "no pad uses it".into()
                } else {
                    format!("{pads} pad(s) use it and are cleared")
                },
                "it goes to samples/.trash".into(),
                "B3 Do It, B1 Cancel".into(),
            ],
        };
        return (rows.into_iter().map(|r| (false, r)).collect(), None);
    }
    let current = m.kit.pads[m.sel].sample;
    let list = entries(m);
    let on = list
        .iter()
        .position(|e| matches!(e, Entry::Loaded(s) if Some(*s) == current));
    let rows = list
        .iter()
        .map(|e| (matches!(e, Entry::Folder(_)), entry_name(m, e)))
        .collect();
    (rows, on)
}

pub(super) fn highlight(m: &EngineModel) -> usize {
    match &m.ui.browser.menu {
        Some(Menu::Actions(at)) | Some(Menu::MoveTo { at, .. }) => *at,
        Some(Menu::Delete { .. }) => 3,
        None => m.ui.menus.at,
    }
}

/// The highlighted sample to preview, by a name that stays the same while it is highlighted.
pub(super) fn preview_source(m: &EngineModel) -> Option<(String, super::preview::Source)> {
    use super::preview::Source;
    if m.ui.browser.menu.is_some() {
        return None;
    }
    match entries(m).get(m.ui.menus.at)? {
        Entry::Folder(_) => None,
        Entry::Loaded(i) => {
            let key =
                rel_of(m, &Entry::Loaded(*i)).unwrap_or_else(|| m.kit.sample_names[*i].clone());
            Some((key, Source::Kit(m.kit.samples.get(*i)?.clone())))
        }
        Entry::File(rel) => {
            let path = m.session.dir.as_ref()?.join(rel);
            Some((rel.clone(), Source::File(path)))
        }
    }
}

fn move_targets(m: &EngineModel) -> Vec<String> {
    m.session
        .dir
        .as_deref()
        .map(files::all_folders)
        .unwrap_or_default()
}

fn load(m: &mut EngineModel, e: &Entry) {
    let pad = m.sel;
    match e {
        Entry::Folder(rel) => {
            m.ui.browser.folder = rel.clone();
            m.ui.menus.at = 0;
            m.say(format!("{rel}/"));
        }
        Entry::Loaded(i) => {
            let id = m.kit.sample_names[*i].clone();
            let label = m.pad_label(pad);
            m.undo_point(format!("load {id} onto pad {label}"));
            m.session.project.pads[pad].sample = Some(id.clone());
            m.kit.pads[pad].sample = Some(*i);
            m.session.dirty = true;
            m.flush();
            m.say(format!("{id} on pad {}", m.pad_label(pad)));
        }
        Entry::File(rel) => {
            let Some(dir) = m.session.dir.clone() else {
                return;
            };
            let path = dir.join(rel);
            if is_wav(&path) {
                load_wav(m, pad, &path, rel);
            } else {
                import(m, pad, &path);
            }
        }
    }
}

fn is_wav(path: &Path) -> bool {
    path.extension()
        .is_some_and(|x| x.eq_ignore_ascii_case("wav"))
}

fn load_wav(m: &mut EngineModel, pad: usize, path: &Path, rel: &str) {
    let sample = match std::fs::File::open(path)
        .map_err(|e| e.to_string())
        .and_then(|f| read_wav(std::io::BufReader::new(f)).map_err(|e| e.to_string()))
    {
        Ok(s) => s,
        Err(err) => {
            m.say(format!("not loaded: {err}"));
            return;
        }
    };
    let label = m.pad_label(pad);
    m.undo_point(format!("load {rel} onto pad {label}"));
    let patch = PadPatch {
        defaults: true,
        ..PadPatch::default()
    };
    let id = assign_sample(
        &mut m.session.project,
        pad,
        &files::library_path(rel),
        &patch,
    );
    m.kit.samples.push(Arc::new(sample));
    m.kit.sample_names.push(id.clone());
    let mut params = m.session.project.pads[pad].params.clone();
    params.sample = Some(m.kit.samples.len() - 1);
    m.kit.pads[pad] = params;
    m.session.dirty = true;
    m.flush();
    m.say(format!("{id} loaded on pad {}", m.pad_label(pad)));
}

/// AIFF, FLAC, Ogg Vorbis or MP3: decoded, stored beside it as a WAV, put on the pad.
fn import(m: &mut EngineModel, pad: usize, path: &Path) {
    let Some(dir) = m.session.writable_dir() else {
        m.say(super::sample::no_folder(m, "import"));
        return;
    };
    let folder = m.ui.browser.folder.clone();
    let opts = mpc_core::import::ImportOptions::default();
    let into = mpc_core::import::import_file_into;
    match into(&dir, &folder, &mut m.session.project, pad, path, &opts) {
        Ok(done) => {
            let idx = mpc_core::take::place_on_kit(&mut m.kit, pad, done.sample, &done.id);
            let mut params = m.session.project.pads[pad].params.clone();
            params.sample = Some(idx);
            m.kit.pads[pad] = params;
            m.session.dirty = true;
            m.flush();
            m.say(format!(
                "{} imported on pad {} as {}",
                done.source.format.name(),
                m.pad_label(pad),
                done.library_path
            ));
        }
        Err(e) => m.say(format!("not imported: {e}")),
    }
}

/// Saves after a file operation; puts the file back when the project cannot be saved.
fn commit(m: &mut EngineModel, before: mpc_core::project::Project, done: Done, note: String) {
    m.session.dirty = true;
    match m.session.save() {
        Ok(()) => m.say(note),
        Err(e) => {
            done.revert();
            m.session.project = before;
            m.say(format!("not changed: {e}"));
        }
    }
}

fn writable(m: &mut EngineModel, what: &str) -> Option<std::path::PathBuf> {
    let dir = m.session.writable_dir();
    if dir.is_none() {
        m.say(super::sample::no_folder(m, what));
    }
    dir
}

fn highlighted_rel(m: &EngineModel) -> Option<String> {
    entries(m).get(m.ui.menus.at).and_then(|e| rel_of(m, e))
}

fn run_action(m: &mut EngineModel, at: usize) {
    m.ui.browser.menu = None;
    if at == ACTIONS.len() {
        super::files_io::import(m);
        return;
    }
    let Some(_) = writable(m, ACTIONS[at.min(ACTIONS.len() - 1)]) else {
        return;
    };
    let rel = highlighted_rel(m);
    match at {
        0 => {
            m.ui.browser.naming = None;
            super::name::open(m, "NEW FOLDER", "", "".into(), NameFor::NewFolder);
        }
        1..=3 => {
            let Some(rel) = rel else {
                m.say("highlight a file or folder in samples/ first");
                return;
            };
            match at {
                1 => {
                    let stem = files::name(&rel)
                        .rsplit_once('.')
                        .map_or(files::name(&rel), |(s, _)| s)
                        .to_string();
                    m.ui.browser.naming = Some(rel);
                    super::name::open(m, "RENAME", &stem, "".into(), NameFor::RenameSample);
                }
                2 => m.ui.browser.menu = Some(Menu::MoveTo { at: 0, rel }),
                _ => {
                    let pads = files::users(&m.session.project, &rel).len();
                    m.ui.browser.menu = Some(Menu::Delete { rel, pads });
                }
            }
        }
        _ => restore(m),
    }
}

/// The name entry opened from SAMPLE SELECT finished with `name`.
pub fn named(m: &mut EngineModel, purpose: NameFor, name: &str) {
    m.set_screen(ScreenId::Browser);
    let Some(dir) = writable(m, "rename") else {
        return;
    };
    let before = m.session.project.clone();
    let result = match (purpose, m.ui.browser.naming.take()) {
        (NameFor::RenameSample, Some(rel)) => {
            files::rename_to(&dir, &mut m.session.project, &rel, name)
        }
        _ => files::new_folder(&dir, &m.ui.browser.folder.clone(), name),
    };
    match result {
        Ok((rel, done)) => commit(m, before, done, format!("now {rel}")),
        Err(e) => m.say(e),
    }
}

fn move_here(m: &mut EngineModel, at: usize, rel: String) {
    m.ui.browser.menu = None;
    let Some(dir) = writable(m, "move") else {
        return;
    };
    let Some(folder) = move_targets(m).get(at).cloned() else {
        return;
    };
    let before = m.session.project.clone();
    match files::move_to(&dir, &mut m.session.project, &rel, &folder) {
        Ok((to, done)) => commit(m, before, done, format!("moved to {to}")),
        Err(e) => m.say(e),
    }
}

fn delete(m: &mut EngineModel, rel: String) {
    m.ui.browser.menu = None;
    let Some(dir) = writable(m, "delete") else {
        return;
    };
    let before = m.session.project.clone();
    let users = files::users(&m.session.project, &rel);
    let (to, done) = match files::trash(&dir, &mut m.session.project, &rel) {
        Ok(r) => r,
        Err(e) => {
            m.say(e);
            return;
        }
    };
    if !users.is_empty() {
        m.undo_point(format!("delete {rel}"));
        for &pad in &users {
            mpc_core::sample_edit::erase_sample(&mut m.session.project, pad);
            m.kit.pads[pad].sample = None;
        }
        m.flush();
    }
    if to.is_empty() {
        commit(m, before, done, format!("{rel} removed"));
        return;
    }
    m.ui.browser.deleted = Some((to.clone(), rel.clone()));
    let note = format!(
        "{} moved to {to}; {} pad(s) cleared (SHIFT + - undoes)",
        files::name(&rel),
        users.len()
    );
    commit(m, before, done, note);
    m.ui.menus.at = m.ui.menus.at.min(entries(m).len().saturating_sub(1));
}

fn restore(m: &mut EngineModel) {
    let Some((trashed, was)) = m.ui.browser.deleted.clone() else {
        m.say("nothing deleted to restore");
        return;
    };
    let Some(dir) = writable(m, "restore") else {
        return;
    };
    let before = m.session.project.clone();
    match files::restore(&dir, &mut m.session.project, &trashed, &was) {
        Ok((to, done)) => {
            m.ui.browser.deleted = None;
            commit(m, before, done, format!("restored {to}"));
        }
        Err(e) => m.say(e),
    }
}

fn up(m: &mut EngineModel) {
    let folder = m.ui.browser.folder.clone();
    if folder == ROOT {
        m.close_menu();
        return;
    }
    m.ui.browser.folder = files::parent(&folder).to_string();
    let back = entries(m)
        .iter()
        .position(|e| matches!(e, Entry::Folder(r) if *r == folder));
    m.ui.menus.at = back.unwrap_or(0);
    let shown = m.ui.browser.folder.clone();
    m.say(format!("{shown}/"));
}

pub struct BrowserScreen;
pub static BROWSER: BrowserScreen = BrowserScreen;

impl Screen for BrowserScreen {
    fn rows(&self, _m: &EngineModel) -> Option<RowKind> {
        Some(RowKind::Pick)
    }

    fn back(&self, m: &mut EngineModel) -> bool {
        self.press(m, 0, false);
        true
    }

    fn title(&self, m: &EngineModel) -> String {
        format!(
            "SAMPLE SELECT  {}/  pad {}",
            m.ui.browser.folder,
            m.pad_label(m.sel)
        )
    }

    fn button(&self, m: &EngineModel, b: usize, shift: bool) -> Option<Button> {
        let label = match (&m.ui.browser.menu, b, shift) {
            (Some(_), 0, _) => "CANCEL",
            (Some(Menu::Delete { .. }), 2, _) => "DO IT",
            (Some(_), 2, _) => "SELECT",
            (None, 0, _) if m.ui.browser.folder != ROOT => "UP",
            (None, 0, _) => "BACK",
            (None, 2, true) => "FILE",
            (None, 2, false) => return Some(Button::new("PREVIEW", super::preview::on(m))),
            _ => return None,
        };
        Some(Button::new(label, false))
    }

    fn press(&self, m: &mut EngineModel, b: usize, shift: bool) {
        match (m.ui.browser.menu.clone(), b) {
            (Some(_), 0) => {
                m.ui.browser.menu = None;
                m.say("cancelled");
            }
            (Some(Menu::Delete { rel, .. }), 2) => delete(m, rel),
            (Some(_), 2) => {
                self.push(m, false);
            }
            (None, 0) => up(m),
            (None, 2) if shift => m.ui.browser.menu = Some(Menu::Actions(0)),
            (None, 2) => super::preview::step(m, 0, true),
            _ => {}
        }
    }

    fn encoder(&self, _m: &EngineModel) -> Option<&'static str> {
        Some("sample")
    }

    fn turn_encoder(&self, m: &mut EngineModel, dir: i32, _shift: bool) {
        let clamp = |at: usize, n: usize| (at as i32 + dir).clamp(0, n.max(1) as i32 - 1) as usize;
        let n_targets = move_targets(m).len();
        let n_actions = actions(m).count();
        match &mut m.ui.browser.menu {
            Some(Menu::Actions(at)) => *at = clamp(*at, n_actions),
            Some(Menu::MoveTo { at, .. }) => *at = clamp(*at, n_targets),
            Some(Menu::Delete { .. }) => {}
            None => {
                let n = entries(m).len();
                m.ui.menus.at = clamp(m.ui.menus.at, n);
            }
        }
    }

    fn push(&self, m: &mut EngineModel, shift: bool) -> bool {
        match m.ui.browser.menu.clone() {
            Some(Menu::Actions(at)) => run_action(m, at),
            Some(Menu::MoveTo { at, rel }) => move_here(m, at, rel),
            Some(Menu::Delete { .. }) => {
                m.say("DELETE: B3 Do It, B1 Cancel (a push does not confirm)")
            }
            None if shift => m.ui.browser.menu = Some(Menu::Actions(0)),
            None => {
                if let Some(e) = entries(m).get(m.ui.menus.at).cloned() {
                    load(m, &e);
                    super::preview::hush(m);
                }
            }
        }
        true
    }

    fn minus_plus(&self, m: &mut EngineModel, dir: i32) -> bool {
        self.turn_encoder(m, super::screen::list_step(dir), false);
        true
    }

    fn enter(&self, m: &mut EngineModel) {
        m.ui.browser.menu = None;
        let current = m.kit.pads[m.sel].sample;
        let list = entries(m);
        let on = list
            .iter()
            .position(|e| matches!(e, Entry::Loaded(s) if Some(*s) == current));
        m.ui.menus.at = on.unwrap_or(0);
    }
}
