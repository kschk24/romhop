//! XDG autostart (unit autostart, TASK-072.12). Checklist: Python tests for gui/autostart.py.
//! File `<dir>/romhop.desktop`; same content/name as the Python version so a swap stays invisible.
use std::path::{Path, PathBuf};

const FILE_NAME: &str = "romhop.desktop";
const APP_NAME: &str = "romhop";
const COMMENT: &str = "romhop ROM downloader";

/// `$XDG_CONFIG_HOME/autostart` or `~/.config/autostart`.
pub fn autostart_dir() -> PathBuf {
    let config = std::env::var_os("XDG_CONFIG_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            let home = std::env::var_os("HOME")
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from("."));
            home.join(".config")
        });
    config.join("autostart")
}

/// The entry file inside `dir`.
pub fn entry_path(dir: &Path) -> PathBuf {
    dir.join(FILE_NAME)
}

pub fn is_enabled(dir: &Path) -> bool {
    entry_path(dir).is_file()
}

/// Write (or remove) the entry; `exec` = binary to start (args `gui --tray`: start hidden in the tray, Python parity).
pub fn set_enabled(dir: &Path, enabled: bool, exec: &Path) -> std::io::Result<()> {
    let path = entry_path(dir);
    if enabled {
        std::fs::create_dir_all(dir)?;
        std::fs::write(&path, desktop_entry(exec))
    } else {
        match std::fs::remove_file(&path) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(e),
        }
    }
}

fn desktop_entry(exec: &Path) -> String {
    format!(
        "[Desktop Entry]\n\
         Name={APP_NAME}\n\
         Comment={COMMENT}\n\
         Exec={exec_line}\n\
         Icon={APP_NAME}\n\
         Terminal=false\n\
         Type=Application\n\
         X-GNOME-Autostart-enabled=true\n",
        exec_line = exec_line(exec),
    )
}

/// `Exec=` value: the binary plus `gui --tray`, the binary path quoted when it has whitespace.
fn exec_line(exec: &Path) -> String {
    let raw = exec.to_string_lossy();
    let bin = if raw.contains(char::is_whitespace) {
        format!(
            "\"{}\"",
            raw.replace('\\', "\\\\")
                .replace('"', "\\\"")
                .replace('`', "\\`")
                .replace('$', "\\$")
        )
    } else {
        raw.into_owned()
    };
    format!("{bin} gui --tray")
}
