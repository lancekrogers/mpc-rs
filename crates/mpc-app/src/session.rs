use std::path::{Path, PathBuf};

use mpc_core::fx::settings::FxSettings;
use mpc_core::project::{self, Project, ProjectError};
use mpc_core::{Kit, KitError};

use crate::kit::{BUNDLED_PROJECT, bundled_bytes, bundled_file};

/// The open project, where it saves to, and what the last save said.
pub struct Session {
    pub project: Project,
    /// None for the bundled kit and for `--kit` folders, which are not saved.
    pub dir: Option<PathBuf>,
    /// Bundled samples a new project still has to write into its folder: (library path, bytes).
    copies: Vec<(String, &'static [u8])>,
    pub message: String,
    /// Changed since it was opened or saved.
    pub dirty: bool,
    /// Effect settings as the running effects have them; saved with the project.
    pub fx: FxSettings,
    /// `--read-only`: nothing is written anywhere (saves, takes, exports, imports).
    pub read_only: bool,
}

/// A project folder as the status line names it: where it is on a computer, its own name on a
/// tablet, where the path is the system's business.
fn shown(dir: &Path) -> String {
    match dir.file_name() {
        Some(name) if !crate::host::DESKTOP => name.to_string_lossy().into_owned(),
        _ => dir.display().to_string(),
    }
}

impl Session {
    /// The bundled kit, not saved anywhere.
    pub fn bundled() -> Result<(Session, Kit), KitError> {
        let project = Project::from_json(BUNDLED_PROJECT).map_err(KitError::Project)?;
        let kit = Kit::from_project(&project, bundled_file);
        let session = Session {
            fx: FxSettings::of_project(&project),
            project,
            dir: None,
            copies: Vec::new(),
            dirty: false,
            read_only: false,
            message: "bundled kit: --project DIR opens a folder to save into".into(),
        };
        Ok((session, kit))
    }

    /// A `--kit` folder: played, never saved.
    pub fn kit_folder(dir: &Path) -> Result<(Session, Kit), KitError> {
        let kit = Kit::load_dir(dir)?;
        let project = if dir.join(project::PROJECT_FILE).is_file() {
            project::load(dir).map_err(KitError::Project)?
        } else {
            Project::new(&kit.name)
        };
        let session = Session {
            fx: FxSettings::of_project(&project),
            project,
            dir: None,
            copies: Vec::new(),
            dirty: false,
            read_only: false,
            message: format!("kit {}: read only", dir.display()),
        };
        Ok((session, kit))
    }

    /// `<dir>/project.json`, or a new project from the bundled kit that is written on first save.
    pub fn open(dir: &Path) -> Result<(Session, Kit), ProjectError> {
        if dir.join(project::PROJECT_FILE).exists() {
            let project = project::load(dir)?;
            let kit = Kit::from_project(&project, |p| {
                mpc_core::kit::read_library_file(dir, p).or_else(|e| bundled_file(p).map_err(|_| e))
            });
            let mut message = format!("opened {}", shown(dir));
            if let Some(who) = project::lock_holder(dir) {
                message = format!("open in {who}: will not save");
            }
            let session = Session {
                fx: FxSettings::of_project(&project),
                project,
                dir: Some(dir.to_path_buf()),
                copies: Vec::new(),
                message,
                dirty: false,
                read_only: false,
            };
            return Ok((session, kit));
        }
        let mut project = Project::from_json(BUNDLED_PROJECT)?;
        project.name = dir
            .file_name()
            .map_or("Untitled".into(), |n| n.to_string_lossy().into_owned());
        let mut copies = Vec::new();
        for e in &mut project.library {
            if let Ok(bytes) = bundled_bytes(e.path()) {
                let file = Path::new(e.path()).file_name().unwrap_or_default();
                let local = format!("./samples/{}", file.to_string_lossy());
                copies.push((local.clone(), bytes));
                e.set_path(&local);
            }
        }
        let kit = Kit::from_project(&project, |p| {
            copies
                .iter()
                .find(|(path, _)| path == p)
                .map(|(_, b)| b.to_vec())
                .ok_or_else(|| std::io::ErrorKind::NotFound.into())
        });
        let session = Session {
            fx: FxSettings::of_project(&project),
            project,
            dir: Some(dir.to_path_buf()),
            copies,
            dirty: false,
            read_only: false,
            message: format!("new project in {} (saved on SAVE)", shown(dir)),
        };
        Ok((session, kit))
    }

    /// An empty project in `dir`, written on first save.
    pub fn blank(dir: &Path) -> (Session, Kit) {
        let name = dir
            .file_name()
            .map_or("Untitled".into(), |n| n.to_string_lossy().into_owned());
        let project = Project::new(&name);
        let kit = Kit::from_project(&project, |_| Err(std::io::ErrorKind::NotFound.into()));
        let session = Session {
            fx: FxSettings::of_project(&project),
            project,
            dir: Some(dir.to_path_buf()),
            copies: Vec::new(),
            dirty: true,
            read_only: false,
            message: format!("new project {name}"),
        };
        (session, kit)
    }

    /// The project folder, when files may be written into it: not read-only, not locked by
    /// a running term-mpc.
    pub fn writable_dir(&self) -> Option<PathBuf> {
        self.dir
            .clone()
            .filter(|d| !self.read_only && project::lock_holder(d).is_none())
    }

    /// Saves into a new folder `dir`, taking the samples the project keeps beside it along.
    pub fn save_as(&mut self, dir: &Path) -> Result<(), String> {
        if self.read_only {
            return Err("read-only (--read-only)".into());
        }
        if dir.join(project::PROJECT_FILE).exists() {
            return Err(format!("{} already holds a project", shown(dir)));
        }
        if let Some(old) = self.dir.clone() {
            for e in &self.project.library {
                let rel = e.path();
                if !rel.starts_with("./") {
                    continue;
                }
                let from = old.join(rel.trim_start_matches("./"));
                let to = dir.join(rel.trim_start_matches("./"));
                if from.is_file() && !to.exists() {
                    let bytes = std::fs::read(&from).map_err(|e| e.to_string())?;
                    project::write_atomic(&to, &bytes).map_err(|e| e.to_string())?;
                }
            }
        }
        self.project.name = dir
            .file_name()
            .map_or("Untitled".into(), |n| n.to_string_lossy().into_owned());
        self.dir = Some(dir.to_path_buf());
        self.save()
    }

    /// Saves into the project folder; the result is also left in `message`.
    pub fn save(&mut self) -> Result<(), String> {
        let result = self.try_save();
        if result.is_ok() {
            self.dirty = false;
        }
        self.message = match &result {
            Ok(()) => format!(
                "saved {}",
                self.dir
                    .as_deref()
                    .and_then(Path::file_name)
                    .map_or(self.project.name.clone(), |n| n
                        .to_string_lossy()
                        .into_owned())
            ),
            Err(e) => format!("not saved: {e}"),
        };
        result
    }

    fn try_save(&mut self) -> Result<(), String> {
        if self.read_only {
            return Err("read-only (--read-only)".into());
        }
        let Some(dir) = self.dir.clone() else {
            return Err("no project folder (start with --project DIR)".into());
        };
        if let Some(who) = project::lock_holder(&dir) {
            return Err(format!("open in {who}"));
        }
        for (path, bytes) in &self.copies {
            let dest = dir.join(path.trim_start_matches("./"));
            if !dest.exists() {
                project::write_atomic(&dest, bytes).map_err(|e| e.to_string())?;
            }
        }
        self.copies.clear();
        self.fx.store_in(&mut self.project);
        project::save(&dir, &self.project).map_err(|e| e.to_string())
    }

    /// Library samples the kit could not load, for the status line.
    pub fn missing_note(kit: &Kit) -> Option<String> {
        if kit.missing.is_empty() {
            return None;
        }
        let ids: Vec<&str> = kit.missing.iter().map(|(id, _)| id.as_str()).collect();
        Some(format!("missing samples: {}", ids.join(", ")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixtures() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/projects")
    }

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("mpc-rs-app-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn a_term_mpc_demo_opens_with_its_samples() {
        let (s, kit) = Session::open(&fixtures().join("starter-beat")).unwrap();
        assert_eq!(s.project.name, "Starter Beat");
        assert!(kit.missing.is_empty(), "{:?}", kit.missing);
        assert_eq!(kit.sample_name(0), Some("kick"));
        assert_eq!(kit.pads.len(), 128);
        assert_eq!(s.project.sequences[2].events.len(), 50);
    }

    #[test]
    fn a_new_folder_is_written_on_save_and_reopens_the_same() {
        let dir = temp("new");
        let (mut s, kit) = Session::open(&dir).unwrap();
        assert!(!dir.exists(), "nothing is written before SAVE");
        assert!(kit.missing.is_empty());
        s.project.bpm = 101.0;
        s.save().unwrap();
        assert!(s.message.starts_with("saved"), "{}", s.message);
        assert!(dir.join("samples/kick.wav").is_file());
        let (again, kit2) = Session::open(&dir).unwrap();
        assert_eq!(again.project.to_json(), s.project.to_json());
        assert_eq!(again.project, s.project);
        assert!(kit2.missing.is_empty(), "{:?}", kit2.missing);
        assert_eq!(kit2.sample_name(3), Some("clap"));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_locked_project_and_the_bundled_kit_are_not_saved() {
        let dir = temp("locked");
        let (mut s, _) = Session::open(&dir).unwrap();
        s.save().unwrap();
        let before = std::fs::read(dir.join("project.json")).unwrap();
        std::fs::write(dir.join(".term-mpc.lock"), r#"{"pid":7,"host":"h"}"#).unwrap();
        let (mut s, _) = Session::open(&dir).unwrap();
        assert!(s.message.contains("will not save"), "{}", s.message);
        s.project.bpm = 140.0;
        assert!(s.save().is_err());
        assert!(s.message.starts_with("not saved"), "{}", s.message);
        assert_eq!(std::fs::read(dir.join("project.json")).unwrap(), before);
        std::fs::remove_dir_all(&dir).unwrap();

        let (mut b, _) = Session::bundled().unwrap();
        assert!(b.save().is_err());
        assert!(b.message.contains("--project"), "{}", b.message);
    }

    #[test]
    fn an_unreadable_project_is_refused_untouched() {
        let dir = temp("bad");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("project.json"), "{broken").unwrap();
        assert!(Session::open(&dir).is_err());
        assert_eq!(
            std::fs::read_to_string(dir.join("project.json")).unwrap(),
            "{broken"
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
