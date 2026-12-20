//! Port of `config.py`. `settings.ini` format/keys must stay byte-compatible with Python (spec §3).
use std::path::{Path, PathBuf};

use crate::error::Result;
use crate::model::Overrides;

#[derive(Debug, Clone, PartialEq)]
pub struct Settings {
    pub romm_url: String,
    pub roms_root: PathBuf,
    pub saves_dir: PathBuf,
    pub states_dir: PathBuf,
    pub platform_overrides: Overrides,
    pub core_overrides: Overrides,
    pub sort_saves_by_core: bool,
    pub sort_states_by_core: bool,
    pub sync_delay_seconds: f64,
    pub sync_enabled: bool,
    pub start_on_login: bool,
    pub theme: String,
    pub theme_mode: String,
    pub download_rate_limit_kbps: i64,
    pub auto_update_check: bool,
    pub update_include_prereleases: bool,
    pub debug_logging: bool,
    pub desktop_notifications: bool,
    pub scan_timeout_seconds: i64,
    pub upload_chunk_size_mb: i64,
}

/// One entry of the schema table (Python `FieldSpec`). `ty`: "str"|"path"|"int"|"float"|"bool"|"choice".
#[derive(Debug, Clone, Copy)]
pub struct FieldSpec {
    pub key: &'static str,
    pub category: &'static str,
    pub label: &'static str,
    pub ty: &'static str,
    pub help: &'static str,
    pub options: &'static [&'static str],
}

/// The single schema table, same order as Python `SCHEMA`.
pub fn schema() -> &'static [FieldSpec] { todo!("config") }
/// Per-OS defaults (Python `default_settings`).
pub fn default_settings() -> Settings { todo!("config") }
/// Missing/malformed values fall back to the default; legacy `settings.json` next to `path` is migrated.
pub fn load_settings(path: &Path) -> Settings { todo!("config") }
pub fn save_settings(settings: &Settings, path: &Path) -> Result<()> { todo!("config") }
/// ini text exactly as Python `format_ini`.
pub fn format_ini(settings: &Settings) -> String { todo!("config") }
pub fn roms_root_configured(settings: &Settings) -> bool { todo!("config") }
/// Human-readable problem with the roms root, or `None` when usable.
pub fn roms_root_problem(roms_root: &Path) -> Option<String> { todo!("config") }
pub fn is_configured(settings: &Settings) -> bool { todo!("config") }
/// Set one schema key from a CLI string (`config set`). Paths accept `~`. Err(Config(msg)) on unknown key / bad number.
pub fn set_value(settings: &mut Settings, key: &str, value: &str) -> Result<()> { todo!("config") }
