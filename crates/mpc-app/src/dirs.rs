//! Where the app keeps its per-user files: the settings file in the platform's config folder
//! and the projects in its data folder. `MPC_RS_CONFIG_DIR` and `MPC_RS_DATA_DIR` override
//! both, as do the XDG variables on Linux. On iOS both are in the app's own container, the
//! projects under Documents, where the Files app shows them.

use std::path::PathBuf;

pub const APP: &str = "mpc-rs";
pub const CONFIG_ENV: &str = "MPC_RS_CONFIG_DIR";
pub const DATA_ENV: &str = "MPC_RS_DATA_DIR";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Platform {
    Linux,
    Mac,
    Windows,
    Ios,
}

impl Platform {
    pub fn current() -> Platform {
        if cfg!(target_os = "macos") {
            Platform::Mac
        } else if cfg!(target_os = "ios") {
            Platform::Ios
        } else if cfg!(windows) {
            Platform::Windows
        } else {
            Platform::Linux
        }
    }
}

/// The app's config folder (settings.json) and data folder (projects/).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dirs {
    pub config: PathBuf,
    pub data: PathBuf,
}

impl Dirs {
    pub fn settings_file(&self) -> PathBuf {
        self.config.join("settings.json")
    }

    pub fn projects(&self) -> PathBuf {
        self.data.join("projects")
    }

    /// Both folders under `root`, for tests and scratch runs.
    #[cfg(test)]
    pub fn under(root: &std::path::Path) -> Dirs {
        Dirs {
            config: root.join("config"),
            data: root.join("data"),
        }
    }
}

fn set(env: &dyn Fn(&str) -> Option<String>, key: &str) -> Option<PathBuf> {
    env(key).filter(|v| !v.is_empty()).map(PathBuf::from)
}

/// The folders for `platform` from the environment `env`; None when no home folder is known.
pub fn resolve(platform: Platform, env: &dyn Fn(&str) -> Option<String>) -> Option<Dirs> {
    let home = set(env, "HOME").or_else(|| set(env, "USERPROFILE"));
    let (config, data) = match platform {
        Platform::Linux => (
            set(env, "XDG_CONFIG_HOME").or_else(|| home.as_ref().map(|h| h.join(".config"))),
            set(env, "XDG_DATA_HOME").or_else(|| home.as_ref().map(|h| h.join(".local/share"))),
        ),
        Platform::Mac => {
            let base = home.map(|h| h.join("Library/Application Support"));
            (base.clone(), base)
        }
        Platform::Windows => {
            let base = set(env, "APPDATA");
            (base.clone(), base)
        }
        Platform::Ios => (
            home.as_ref().map(|h| h.join("Library/Application Support")),
            home.as_ref().map(|h| h.join("Documents")),
        ),
    };
    let config = set(env, CONFIG_ENV).or_else(|| config.map(|c| c.join(APP)))?;
    let data = set(env, DATA_ENV).or_else(|| data.map(|d| d.join(APP)))?;
    Some(Dirs { config, data })
}

/// The folders from this process's environment.
pub fn from_env() -> Option<Dirs> {
    let env = |k: &str| std::env::var(k).ok();
    let dirs = resolve(Platform::current(), &env);
    #[cfg(test)]
    guard(dirs.as_ref(), &env);
    dirs
}

/// Tests never touch the real per-user folders: both must be overridden.
#[cfg(test)]
fn guard(dirs: Option<&Dirs>, env: &dyn Fn(&str) -> Option<String>) {
    let home = set(env, "HOME").or_else(|| set(env, "USERPROFILE"));
    let overridden = set(env, CONFIG_ENV).is_some() && set(env, DATA_ENV).is_some();
    let real = dirs.is_some_and(|d| {
        home.as_ref()
            .is_some_and(|h| d.config.starts_with(h) || d.data.starts_with(h))
    });
    assert!(
        overridden && !real,
        "a test resolved the real per-user folders: set {CONFIG_ENV} and {DATA_ENV} to scratch folders"
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn env(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> {
        let map: HashMap<String, String> = pairs
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        move |k| map.get(k).cloned()
    }

    #[test]
    fn each_platform_has_its_own_folders() {
        let linux = resolve(Platform::Linux, &env(&[("HOME", "/h")])).unwrap();
        assert_eq!(
            linux.settings_file(),
            PathBuf::from("/h/.config/mpc-rs/settings.json")
        );
        assert_eq!(
            linux.projects(),
            PathBuf::from("/h/.local/share/mpc-rs/projects")
        );
        let xdg = resolve(
            Platform::Linux,
            &env(&[
                ("HOME", "/h"),
                ("XDG_CONFIG_HOME", "/c"),
                ("XDG_DATA_HOME", "/d"),
            ]),
        )
        .unwrap();
        assert_eq!(xdg.config, PathBuf::from("/c/mpc-rs"));
        assert_eq!(xdg.data, PathBuf::from("/d/mpc-rs"));
        let mac = resolve(Platform::Mac, &env(&[("HOME", "/Users/u")])).unwrap();
        assert_eq!(
            mac.config,
            PathBuf::from("/Users/u/Library/Application Support/mpc-rs")
        );
        assert_eq!(mac.data, mac.config);
        let win = resolve(Platform::Windows, &env(&[("APPDATA", r"C:\A")])).unwrap();
        assert_eq!(win.config, PathBuf::from(r"C:\A").join("mpc-rs"));
        let ios = resolve(Platform::Ios, &env(&[("HOME", "/c")])).unwrap();
        assert_eq!(
            ios.settings_file(),
            PathBuf::from("/c/Library/Application Support/mpc-rs/settings.json")
        );
        assert_eq!(
            ios.projects(),
            PathBuf::from("/c/Documents/mpc-rs/projects")
        );
        assert!(resolve(Platform::Windows, &env(&[("HOME", "/h")])).is_none());
        assert!(resolve(Platform::Linux, &env(&[])).is_none());
    }

    #[test]
    fn the_overrides_win_on_every_platform() {
        let e = env(&[("HOME", "/h"), (CONFIG_ENV, "/s/c"), (DATA_ENV, "/s/d")]);
        for p in [
            Platform::Linux,
            Platform::Mac,
            Platform::Windows,
            Platform::Ios,
        ] {
            let d = resolve(p, &e).unwrap();
            assert_eq!(d.config, PathBuf::from("/s/c"));
            assert_eq!(d.data, PathBuf::from("/s/d"));
        }
    }

    #[test]
    fn the_guard_refuses_the_real_folders() {
        let real = env(&[("HOME", "/h")]);
        let d = resolve(Platform::Linux, &real);
        assert!(std::panic::catch_unwind(|| guard(d.as_ref(), &real)).is_err());
        let half = env(&[("HOME", "/h"), (CONFIG_ENV, "/tmp/c")]);
        let d = resolve(Platform::Linux, &half);
        assert!(std::panic::catch_unwind(|| guard(d.as_ref(), &half)).is_err());
        let under_home = env(&[("HOME", "/h"), (CONFIG_ENV, "/h/c"), (DATA_ENV, "/h/d")]);
        let d = resolve(Platform::Linux, &under_home);
        assert!(std::panic::catch_unwind(|| guard(d.as_ref(), &under_home)).is_err());
        let scratch = env(&[("HOME", "/h"), (CONFIG_ENV, "/tmp/c"), (DATA_ENV, "/tmp/d")]);
        let d = resolve(Platform::Linux, &scratch);
        guard(d.as_ref(), &scratch);
    }
}
