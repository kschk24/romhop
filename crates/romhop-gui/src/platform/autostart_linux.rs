//! XDG autostart (unit autostart, TASK-072.12). Checklist: Python tests for gui/autostart.py.
//! File `<dir>/romhop.desktop`; same content/name as the Python version so a swap stays invisible.
use std::path::{Path, PathBuf};

/// `$XDG_CONFIG_HOME/autostart` or `~/.config/autostart`.
pub fn autostart_dir() -> PathBuf {
    todo!("autostart: autostart_dir")
}

pub fn is_enabled(dir: &Path) -> bool {
    todo!("autostart: is_enabled {dir:?}")
}

/// Write (or remove) the entry; `exec` = binary to start (args `gui --minimized` as in Python).
pub fn set_enabled(dir: &Path, enabled: bool, exec: &Path) -> std::io::Result<()> {
    todo!("autostart: set_enabled {dir:?} {enabled} {exec:?}")
}
