//! The per-user installed copy: where it lives, what it leaves on the system, how it goes away.
//! On Windows the installer (`packaging/windows/romhop.iss`) does most of this.
use std::ffi::{OsStr, OsString};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::error::{Error, Result};

/// `~/.local/lib/romhop`, apart from the data dir so reinstalling never touches caches.
pub fn install_dir(home: &Path) -> PathBuf {
    home.join(".local/lib/romhop")
}

/// The folder of `exe` if the Windows installer put it there, which leaves its uninstaller next to it.
pub fn windows_install_dir(exe: &Path) -> Option<&Path> {
    exe.parent().filter(|dir| dir.join("unins000.exe").is_file())
}

/// Windows: remove what the installer could not, because the old version was still running. Works in the
/// background, since v0.1.4 starts this version before it quits.
pub fn remove_old_version() {
    let Ok(exe) = std::env::current_exe() else { return };
    let Some(dir) = windows_install_dir(&exe).map(Path::to_owned) else {
        return;
    };
    std::thread::spawn(move || {
        for _ in 0..30 {
            if remove_leftovers(&dir) {
                return;
            }
            std::thread::sleep(std::time::Duration::from_secs(2));
        }
        log::warn!("files of the old version left in {}", dir.display());
    });
}

/// `true` once nothing of an old version is left in `dir`. The moved-aside program goes first: while it still
/// runs it cannot be deleted, and needs its `_internal` folder.
pub fn remove_leftovers(dir: &Path) -> bool {
    let gone = |result: io::Result<()>| result.map_or_else(|e| e.kind() == io::ErrorKind::NotFound, |()| true);
    ["romhop.exe.old", "romhop.com.old"]
        .iter()
        .all(|name| gone(fs::remove_file(dir.join(name))))
        && gone(fs::remove_dir_all(dir.join("_internal")))
}

/// The command on `PATH`: `~/.local/bin/romhop`, a link into [`install_dir`].
pub fn cli_link(home: &Path) -> PathBuf {
    home.join(".local/bin/romhop")
}

/// Icons below `~/.local/share/icons/hicolor`, one per size the theme looks up.
const ICONS: [(&str, &[u8]); 7] = [
    ("16x16/apps/romhop.png", include_bytes!("../../../docs/design/16.png")),
    ("32x32/apps/romhop.png", include_bytes!("../../../docs/design/32.png")),
    ("48x48/apps/romhop.png", include_bytes!("../../../docs/design/48.png")),
    ("64x64/apps/romhop.png", include_bytes!("../../../docs/design/64.png")),
    (
        "128x128/apps/romhop.png",
        include_bytes!("../../../docs/design/128.png"),
    ),
    (
        "256x256/apps/romhop.png",
        include_bytes!("../../../docs/design/256.png"),
    ),
    (
        "scalable/apps/romhop.svg",
        include_bytes!("../../../docs/design/icon.svg"),
    ),
];

/// Menu entries (the first two) and icons the installer writes (same names as the Python app).
pub fn desktop_files(home: &Path) -> Vec<PathBuf> {
    let share = home.join(".local/share");
    let entries = ["applications/romhop.desktop", "applications/romhop-uninstall.desktop"];
    let icons = ICONS.iter().map(|(path, _)| share.join("icons/hicolor").join(path));
    entries.iter().map(|path| share.join(path)).chain(icons).collect()
}

/// What [`install`] found: nothing to replace, or an older copy (the Python app counts).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Installed {
    Fresh,
    Upgrade,
}

/// The folder to install from, if `exe` runs out of an AppImage. Anything else (a cargo target
/// folder, say) MUST NOT be copied wholesale.
pub fn bundle_dir(exe: &Path) -> Option<&Path> {
    exe.parent().filter(|dir| dir.ends_with("usr/bin/romhop"))
}

/// Replace [`install_dir`] with a copy of `bundle` and refresh the command, menu entries and icons.
/// An error means the old copy is still in place.
/// Failures after the swap are only logged: the new version is installed. v0.1.4 would count a non-zero exit as a
/// failed update.
pub fn install(home: &Path, bundle: &Path) -> Result<Installed> {
    let dest = install_dir(home);
    let launcher = dest.join("romhop");
    let found = match launcher.exists() {
        true => Installed::Upgrade,
        false => Installed::Fresh,
    };
    swap_in(bundle, &dest)?;
    if let Err(e) = link_command(home, &launcher) {
        log::warn!("command not linked: {e}");
    }
    if let Err(e) = write_desktop_files(home, &launcher) {
        log::warn!("menu entries not written: {e}");
    }
    Ok(found)
}

/// Copy beside `dest` first, then rename, so an interrupted copy never leaves half an install.
fn swap_in(bundle: &Path, dest: &Path) -> Result<()> {
    let (new, old) = (dest.with_extension("tmp"), dest.with_extension("old"));
    let io = |path: &Path| {
        let path = path.to_owned();
        move |e| Error::io(path, e)
    };
    // Leftovers of an interrupted run.
    for dir in [&new, &old] {
        match fs::remove_dir_all(dir) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(io(dir)(e)),
            _ => {}
        }
    }
    copy_dir(bundle, &new).map_err(io(&new))?;
    let had_old = dest.exists();
    if had_old {
        fs::rename(dest, &old).map_err(io(dest))?;
    }
    if let Err(e) = fs::rename(&new, dest) {
        if had_old {
            let _ = fs::rename(&old, dest);
        }
        return Err(io(dest)(e));
    }
    if had_old && let Err(e) = fs::remove_dir_all(&old) {
        log::warn!("old version left in {}: {e}", old.display());
    }
    Ok(())
}

fn copy_dir(from: &Path, to: &Path) -> io::Result<()> {
    let entries = fs::read_dir(from)?;
    fs::create_dir_all(to)?;
    for entry in entries {
        let entry = entry?;
        let target = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_dir(&entry.path(), &target)?;
        } else {
            fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
}

/// Point [`cli_link`] at `launcher`, replacing whatever has the name (as the Python app did).
fn link_command(home: &Path, launcher: &Path) -> io::Result<()> {
    let link = cli_link(home);
    if let Some(dir) = link.parent() {
        fs::create_dir_all(dir)?;
    }
    match fs::remove_file(&link) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
        _ => {}
    }
    #[cfg(unix)]
    std::os::unix::fs::symlink(launcher, &link)?;
    #[cfg(not(unix))]
    let _ = launcher;
    Ok(())
}

fn write_desktop_files(home: &Path, launcher: &Path) -> io::Result<()> {
    let exec = desktop_exec(launcher);
    let entry = |name: &str, comment: &str, args: &str| {
        format!(
            "[Desktop Entry]\nName={name}\nComment={comment}\nExec={exec}{args}\nIcon=romhop\n\
             Terminal=false\nType=Application\nCategories=Game;Utility;\nStartupNotify=false\n"
        )
    };
    let menu = entry("RomHop", "Sync your RomM library with ES-DE/RetroArch", "");
    let uninstall = entry("Uninstall RomHop", "Remove RomHop", " --uninstall");
    let icons = ICONS.iter().map(|(_, content)| *content);
    let contents = [menu.as_bytes(), uninstall.as_bytes()].into_iter().chain(icons);
    for (file, content) in desktop_files(home).iter().zip(contents) {
        if let Some(dir) = file.parent() {
            fs::create_dir_all(dir)?;
        }
        fs::write(file, content)?;
    }
    // Best effort: desktops without these tools pick the files up by themselves.
    let share = home.join(".local/share");
    refresh("update-desktop-database", &share.join("applications"));
    refresh("gtk-update-icon-cache", &share.join("icons/hicolor"));
    Ok(())
}

/// `launcher` as an `Exec=` value: quoted when the desktop entry spec asks for it.
fn desktop_exec(launcher: &Path) -> String {
    let path = launcher.to_string_lossy();
    if !path.contains(|c: char| c.is_whitespace() || "\"'\\><~|&;$*?#()`".contains(c)) {
        return path.into_owned();
    }
    let mut quoted = String::from("\"");
    for c in path.chars() {
        // Escaped once for the quoted argument, and the backslash again for the string value.
        if "\"`$\\".contains(c) {
            quoted.push_str(if c == '\\' { "\\\\\\" } else { "\\\\" });
        }
        quoted.push(c);
    }
    quoted.push('"');
    quoted
}

fn refresh(tool: &str, dir: &Path) {
    let _ = Command::new(tool)
        .arg(dir)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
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
