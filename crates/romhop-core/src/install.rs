//! The per-user installed copy on Linux: where it lives, what it leaves on the system, how it goes away.
//! Port of `install_bootstrap.py` and the uninstall half of `gui/launcher_install.py`.
use std::ffi::{OsStr, OsString};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::error::{Error, Result};

/// `~/.local/lib/romhop`, apart from the data dir so reinstalling never touches caches.
pub fn install_dir(home: &Path) -> PathBuf {
    home.join(".local/lib/romhop")
}

/// The command on `PATH`: `~/.local/bin/romhop`, a link into [`install_dir`].
pub fn cli_link(home: &Path) -> PathBuf {
    home.join(".local/bin/romhop")
}

/// Menu entries and icons the installer writes (same names as the Python app).
pub fn desktop_files(home: &Path) -> [PathBuf; 4] {
    let share = home.join(".local/share");
    [
        share.join("applications/romhop.desktop"),
        share.join("applications/romhop-uninstall.desktop"),
        share.join("icons/hicolor/256x256/apps/romhop.png"),
        share.join("icons/hicolor/scalable/apps/romhop.svg"),
    ]
}

/// `LD_LIBRARY_PATH` without the entries inside `install_dir` (v0.1.4 passes its own libraries on).
/// `None` = nothing to drop; `Some(empty)` = no entry is left.
pub fn clean_library_path(value: &OsStr, install_dir: &Path) -> Option<OsString> {
    let entries: Vec<PathBuf> = std::env::split_paths(value).collect();
    let kept: Vec<&PathBuf> = entries.iter().filter(|p| !p.starts_with(install_dir)).collect();
    if kept.len() == entries.len() {
        return None;
    }
    // Entries come from `split_paths`, so none can contain the separator.
    Some(std::env::join_paths(kept).unwrap_or_default())
}

/// What an uninstall works on.
#[derive(Debug, Clone)]
pub struct Uninstall {
    pub home: PathBuf,
    /// The XDG autostart entry (it follows `XDG_CONFIG_HOME`, the other files do not).
    pub autostart_entry: PathBuf,
    /// Settings, data, cache and log folders: removed only with `purge`.
    pub user_dirs: Vec<PathBuf>,
    /// ROMs, saves and states folders: nothing that contains one of them is removed.
    pub keep: Vec<PathBuf>,
}

impl Uninstall {
    /// Remove the app, and with `purge` also settings and cache. Goes on after a failure and reports
    /// all of them.
    pub fn run(&self, purge: bool) -> Result<()> {
        let mut failures = Vec::new();
        let mut note = |path: &Path, result: io::Result<()>| match result {
            Err(e) if e.kind() != io::ErrorKind::NotFound => failures.push(format!("{}: {e}", path.display())),
            _ => {}
        };

        let link = cli_link(&self.home);
        // Only our link: a pipx or cargo install may own this name.
        if fs::read_link(&link).is_ok_and(|to| to.starts_with(install_dir(&self.home))) {
            note(&link, fs::remove_file(&link));
        }
        for file in desktop_files(&self.home).iter().chain([&self.autostart_entry]) {
            note(file, fs::remove_file(file));
        }
        let user_dirs = if purge { self.user_dirs.as_slice() } else { &[] };
        for dir in [install_dir(&self.home)].iter().chain(user_dirs) {
            if self.holds_user_files(dir) {
                log::warn!("not removing {}: it contains ROMs or saves", dir.display());
                continue;
            }
            note(dir, fs::remove_dir_all(dir));
        }

        if failures.is_empty() {
            Ok(())
        } else {
            Err(Error::Uninstall(failures.join("\n")))
        }
    }

    fn holds_user_files(&self, dir: &Path) -> bool {
        let resolve = |p: &Path| p.canonicalize().unwrap_or_else(|_| p.to_owned());
        let dir = resolve(dir);
        self.keep
            .iter()
            .filter(|k| !k.as_os_str().is_empty())
            .any(|k| resolve(k).starts_with(&dir))
    }
}
