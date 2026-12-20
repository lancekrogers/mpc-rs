//! Files under a project's `samples/`: folders, rename, move, the trash and restore. Paths
//! here are relative to the project folder (`samples/drums/kick.wav`); the library stores
//! them with `./` in front, as term-mpc does. Pads name samples by library id, and chops and
//! sequences name pads, so a move or rename changes only the library entry's path.

use std::fs;
use std::path::{Path, PathBuf};

use mpc_core::project::Project;

pub const ROOT: &str = "samples";
pub const TRASH: &str = "samples/.trash";

/// A file operation done on disk, kept so it can be put back if the project cannot be saved.
#[derive(Debug)]
pub enum Done {
    Renamed { from: PathBuf, to: PathBuf },
    Created(PathBuf),
    Removed(PathBuf),
}

impl Done {
    pub fn revert(&self) {
        let _ = match self {
            Done::Renamed { from, to } => fs::rename(to, from),
            Done::Created(p) => fs::remove_dir(p),
            Done::Removed(p) => fs::create_dir(p),
        };
    }
}

pub fn library_path(rel: &str) -> String {
    format!("./{rel}")
}

pub fn join(folder: &str, name: &str) -> String {
    format!("{folder}/{name}")
}

/// The folder holding `rel`.
pub fn parent(rel: &str) -> &str {
    rel.rsplit_once('/').map_or(ROOT, |(p, _)| p)
}

pub fn name(rel: &str) -> &str {
    rel.rsplit_once('/').map_or(rel, |(_, n)| n)
}

/// The folder a library path sits in, when it is inside `samples/`.
pub fn folder_of(library: &str) -> Option<&str> {
    let rel = library.strip_prefix("./")?;
    rel.starts_with("samples/").then(|| parent(rel))
}

fn hidden(name: &str) -> bool {
    name.starts_with('.')
}

/// Subfolders and audio files of `folder`, each sorted; dot entries are left out.
pub fn list(dir: &Path, folder: &str) -> (Vec<String>, Vec<String>) {
    let (mut dirs, mut files) = (Vec::new(), Vec::new());
    if let Ok(read) = fs::read_dir(dir.join(folder)) {
        for e in read.flatten() {
            let n = e.file_name().to_string_lossy().into_owned();
            if hidden(&n) {
                continue;
            }
            let p = e.path();
            if p.is_dir() {
                dirs.push(n);
            } else if mpc_core::import::is_audio_file(&p) {
                files.push(n);
            }
        }
    }
    dirs.sort();
    files.sort();
    (dirs, files)
}

/// Every folder under `samples/`, the root first, dot folders left out.
pub fn all_folders(dir: &Path) -> Vec<String> {
    let mut out = vec![ROOT.to_string()];
    let mut i = 0;
    while i < out.len() {
        let (subs, _) = list(dir, &out[i]);
        let at = out[i].clone();
        out.extend(subs.into_iter().map(|s| join(&at, &s)));
        i += 1;
    }
    out
}

fn check_name(name: &str) -> Result<(), String> {
    let name = name.trim();
    if name.is_empty() || hidden(name) || name.contains(['/', '\\']) || name == ".." {
        return Err(format!("\"{name}\" cannot be a file name"));
    }
    Ok(())
}

/// `rel` free, or with "-2", "-3"... before the extension.
fn free(dir: &Path, rel: &str) -> String {
    if !dir.join(rel).exists() {
        return rel.to_string();
    }
    let (stem, ext) = match name(rel).rsplit_once('.') {
        Some((s, e)) if !s.is_empty() => (s.to_string(), format!(".{e}")),
        _ => (name(rel).to_string(), String::new()),
    };
    let folder = parent(rel);
    (2..)
        .map(|n| join(folder, &format!("{stem}-{n}{ext}")))
        .find(|r| !dir.join(r).exists())
        .unwrap_or_default()
}

/// Moves the audio file `from`, from outside the project, into `folder` under a free name.
pub fn bring_in(dir: &Path, folder: &str, from: &Path) -> Result<String, String> {
    let file = from
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    if !mpc_core::import::is_audio_file(from) {
        let _ = fs::remove_file(from);
        return Err(format!(
            "{file}: only WAV, AIFF, FLAC, Ogg and MP3 are read"
        ));
    }
    check_name(&file)?;
    let rel = free(dir, &join(folder, &file));
    let to = dir.join(&rel);
    fs::create_dir_all(dir.join(folder)).map_err(|e| format!("{file}: {e}"))?;
    if fs::rename(from, &to).is_err() {
        let part = to.with_extension("part");
        fs::copy(from, &part)
            .and_then(|_| fs::rename(&part, &to))
            .map_err(|e| {
                let _ = fs::remove_file(&part);
                format!("{file}: {e}")
            })?;
        let _ = fs::remove_file(from);
    }
    Ok(rel)
}

fn rename(dir: &Path, from: &str, to: &str) -> Result<Done, String> {
    let (a, b) = (dir.join(from), dir.join(to));
    if let Some(p) = b.parent() {
        fs::create_dir_all(p).map_err(|e| e.to_string())?;
    }
    fs::rename(&a, &b).map_err(|e| e.to_string())?;
    Ok(Done::Renamed { from: a, to: b })
}

/// Library entries at `from` (a file, or everything under a folder) now point under `to`.
fn repoint(project: &mut Project, from: &str, to: &str) {
    let (from, to) = (library_path(from), library_path(to));
    for e in &mut project.library {
        let p = e.path().to_string();
        if p == from {
            e.set_path(&to);
        } else if let Some(rest) = p.strip_prefix(&format!("{from}/")) {
            e.set_path(&format!("{to}/{rest}"));
        }
    }
}

pub fn new_folder(dir: &Path, folder: &str, name: &str) -> Result<(String, Done), String> {
    check_name(name)?;
    let rel = join(folder, name.trim());
    let p = dir.join(&rel);
    if p.exists() {
        return Err(format!("{rel} already exists"));
    }
    fs::create_dir_all(&p).map_err(|e| e.to_string())?;
    Ok((rel, Done::Created(p)))
}

/// Renames a file (keeping its extension) or a folder in place.
pub fn rename_to(
    dir: &Path,
    project: &mut Project,
    rel: &str,
    new: &str,
) -> Result<(String, Done), String> {
    check_name(new)?;
    let is_dir = dir.join(rel).is_dir();
    let ext = match name(rel).rsplit_once('.') {
        Some((s, e)) if !is_dir && !s.is_empty() => format!(".{e}"),
        _ => String::new(),
    };
    let to = join(parent(rel), &format!("{}{ext}", new.trim()));
    if to == rel {
        return Err("the name is unchanged".into());
    }
    if dir.join(&to).exists() {
        return Err(format!("{to} already exists"));
    }
    let done = rename(dir, rel, &to)?;
    repoint(project, rel, &to);
    Ok((to, done))
}

pub fn move_to(
    dir: &Path,
    project: &mut Project,
    rel: &str,
    folder: &str,
) -> Result<(String, Done), String> {
    let to = join(folder, name(rel));
    if to == rel {
        return Err(format!("already in {folder}"));
    }
    if dir.join(rel).is_dir() && (folder == rel || folder.starts_with(&format!("{rel}/"))) {
        return Err("a folder cannot go inside itself".into());
    }
    if dir.join(&to).exists() {
        return Err(format!("{to} already exists"));
    }
    let done = rename(dir, rel, &to)?;
    repoint(project, rel, &to);
    Ok((to, done))
}

/// Pads whose sample is the file `rel`.
pub fn users(project: &Project, rel: &str) -> Vec<usize> {
    let path = library_path(rel);
    let ids: Vec<&str> = project
        .library
        .iter()
        .filter(|e| e.path() == path)
        .map(|e| e.id())
        .collect();
    (0..project.pads.len())
        .filter(|&i| {
            project.pads[i]
                .sample
                .as_deref()
                .is_some_and(|s| ids.contains(&s))
        })
        .collect()
}

/// Moves a file into `samples/.trash/` at the same relative path (a suffix on a clash) and
/// points its library entry there; an empty folder is removed, a full one refused.
pub fn trash(dir: &Path, project: &mut Project, rel: &str) -> Result<(String, Done), String> {
    let p = dir.join(rel);
    if p.is_dir() {
        if fs::read_dir(&p)
            .map_err(|e| e.to_string())?
            .next()
            .is_some()
        {
            return Err(format!("{rel} is not empty"));
        }
        fs::remove_dir(&p).map_err(|e| e.to_string())?;
        return Ok((String::new(), Done::Removed(p)));
    }
    let inside = rel.strip_prefix("samples/").unwrap_or(rel);
    let to = free(dir, &join(TRASH, inside));
    let done = rename(dir, rel, &to)?;
    repoint(project, rel, &to);
    Ok((to, done))
}

/// Puts a trashed file back where it was (a suffix on a clash).
pub fn restore(
    dir: &Path,
    project: &mut Project,
    trashed: &str,
    was: &str,
) -> Result<(String, Done), String> {
    if !dir.join(trashed).is_file() {
        return Err(format!("{trashed} is gone from the trash"));
    }
    let to = free(dir, was);
    let done = rename(dir, trashed, &to)?;
    repoint(project, trashed, &to);
    Ok((to, done))
}

#[cfg(test)]
mod tests {
    use super::*;
    use mpc_core::project::LibraryEntry;

    fn scratch(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("mpc-files-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(d.join("samples/drums")).unwrap();
        fs::write(d.join("samples/drums/kick.wav"), b"x").unwrap();
        d
    }

    #[test]
    fn a_folder_rename_repoints_everything_under_it_and_trash_keeps_the_path() {
        let d = scratch("ren");
        let mut p = Project::default();
        p.library
            .push(LibraryEntry::new("kick", "./samples/drums/kick.wav"));
        let (to, _) = rename_to(&d, &mut p, "samples/drums", "perc").unwrap();
        assert_eq!(to, "samples/perc");
        assert_eq!(p.library[0].path(), "./samples/perc/kick.wav");
        fs::create_dir_all(d.join(TRASH).join("perc")).unwrap();
        fs::write(d.join(TRASH).join("perc/kick.wav"), b"old").unwrap();
        let (t, _) = trash(&d, &mut p, "samples/perc/kick.wav").unwrap();
        assert_eq!(t, "samples/.trash/perc/kick-2.wav");
        assert_eq!(p.library[0].path(), "./samples/.trash/perc/kick-2.wav");
        assert_eq!(all_folders(&d), vec!["samples", "samples/perc"]);
        let (back, _) = restore(&d, &mut p, &t, "samples/perc/kick.wav").unwrap();
        assert_eq!(back, "samples/perc/kick.wav");
        assert!(d.join(&back).is_file());
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn bad_names_full_folders_and_self_moves_are_refused() {
        let d = scratch("bad");
        let mut p = Project::default();
        assert!(new_folder(&d, ROOT, ".hidden").is_err());
        assert!(new_folder(&d, ROOT, "").is_err());
        assert!(trash(&d, &mut p, "samples/drums").is_err());
        assert!(move_to(&d, &mut p, "samples/drums", "samples/drums").is_err());
        let (f, done) = new_folder(&d, ROOT, "keys").unwrap();
        done.revert();
        assert!(!d.join(f).exists());
        let _ = fs::remove_dir_all(&d);
    }
}
