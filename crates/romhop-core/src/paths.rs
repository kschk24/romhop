//! platformdirs-compatible locations (spec §3). appname `romhop`, appauthor = appname, roaming=false.
//! Linux: `$XDG_CONFIG_HOME|~/.config/romhop`, `$XDG_DATA_HOME|~/.local/share/romhop`.
//! Windows: `%LOCALAPPDATA%\romhop\romhop` for BOTH config and data (NOT `%APPDATA%`).
use std::path::PathBuf;

pub fn config_dir() -> PathBuf { todo!("paths") }
pub fn data_dir() -> PathBuf { todo!("paths") }
/// `<config_dir>/settings.ini`
pub fn settings_path() -> PathBuf { todo!("paths") }
/// `<data_dir>/mapping_cache.json`
pub fn mapping_cache_path() -> PathBuf { todo!("paths") }
/// `<data_dir>/platform_names.json`
pub fn platform_names_path() -> PathBuf { todo!("paths") }
