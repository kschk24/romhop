//! ES-DE settings detection (TASK-072.18).
use std::path::{Path, PathBuf};

/// ROMs folder from ES-DE's `es_settings.xml` under the real home dir. `None` = no ES-DE install found.
pub fn detect_rom_dir() -> Option<PathBuf> {
    let home = std::env::var_os("HOME").map(PathBuf::from)?;
    detect_rom_dir_in(&home)
}

/// Testable form. Reads `<home>/ES-DE/settings/es_settings.xml` (legacy `<home>/.emulationstation/es_settings.xml`
/// as fallback) and returns its `ROMDirectory` value. Empty value -> `<home>/ROMs`; `%ESPATH%` and `~` expanded.
/// An ES-DE install without the key -> `<home>/ES-DE/ROMs`. No install at all -> `None`.
pub fn detect_rom_dir_in(_home: &Path) -> Option<PathBuf> {
    todo!("esde-core")
}
