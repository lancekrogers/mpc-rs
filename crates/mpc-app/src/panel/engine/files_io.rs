//! Files in and out through a tablet's own picker and share sheet (`crate::host`): chosen
//! audio files land in the project's `samples/`, and an exported song is offered on.

use std::path::{Path, PathBuf};

use super::EngineModel;
use super::sample_files;
use super::screen::ScreenId;

/// Asks for audio files; they arrive through [`poll`].
pub fn import(m: &mut EngineModel) {
    if m.session.writable_dir().is_none() {
        m.say(super::sample::no_folder(m, "import"));
        return;
    }
    let Some(host) = &m.host else { return };
    match host.pick_audio() {
        Ok(()) => m.say("choose audio files: they are copied into this project"),
        Err(e) => m.say(format!("import: {e}")),
    }
}

/// Files chosen since the last tick go into the open folder of SAMPLE SELECT, which then
/// shows the first of them.
pub fn poll(m: &mut EngineModel) {
    let picked = m.host.as_ref().map(|h| h.picked()).unwrap_or_default();
    if picked.is_empty() {
        return;
    }
    let Some(dir) = m.session.writable_dir() else {
        m.say(super::sample::no_folder(m, "import"));
        return;
    };
    let folder = m.ui.browser.folder.clone();
    let (mut added, mut failed) = (Vec::new(), None);
    for from in &picked {
        match sample_files::bring_in(&dir, &folder, from) {
            Ok(rel) => added.push(rel),
            Err(e) => failed = Some(e),
        }
    }
    if let Some(first) = added.first() {
        m.set_screen(ScreenId::Browser);
        super::browser::show(m, first);
    }
    let pad = m.pad_label(m.sel);
    m.say(match (added.as_slice(), failed) {
        (_, Some(e)) => format!("not imported: {e}"),
        ([one], None) => format!(
            "{} is in {folder}/: push the ENCODER to put it on pad {pad}",
            sample_files::name(one)
        ),
        (many, None) => format!(
            "{} files are in {folder}/: pick one, push the ENCODER to put it on pad {pad}",
            many.len()
        ),
    });
}

/// The newest song exported from this project.
fn last_export(m: &EngineModel) -> Option<PathBuf> {
    let dir = super::song::export_dir(m.session.dir.as_deref()?);
    std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("wav")))
        .max_by_key(|p| p.metadata().and_then(|d| d.modified()).ok())
}

/// Offers `file` to other apps, where the system has a way to.
pub fn offer(m: &mut EngineModel, file: &Path) {
    let Some(host) = &m.host else { return };
    if let Err(e) = host.share(file) {
        m.say(format!("share: {e}"));
    }
}

pub fn share_last(m: &mut EngineModel) {
    match last_export(m) {
        Some(file) => offer(m, &file),
        None => m.say("nothing exported yet: SONG, B1 EXPORT, then B2 AUDIO"),
    }
}
