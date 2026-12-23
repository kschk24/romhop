//! `settings.ini` format and keys MUST stay byte-compatible with Python (spec §3).
use std::path::{Path, PathBuf};

use std::collections::HashMap;

use crate::error::{Error, Result};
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

/// One entry of the schema table. `ty`: "str"|"path"|"int"|"float"|"bool"|"choice".
#[derive(Debug, Clone, Copy)]
pub struct FieldSpec {
    pub key: &'static str,
    pub category: &'static str,
    pub label: &'static str,
    pub ty: &'static str,
    pub help: &'static str,
    pub options: &'static [&'static str],
}

pub const CATEGORY_ORDER: [&str; 3] = ["connection", "paths", "behavior"];

macro_rules! spec {
    ($k:expr, $c:expr, $l:expr, $t:expr, $h:expr) => {
        FieldSpec {
            key: $k,
            category: $c,
            label: $l,
            ty: $t,
            help: $h,
            options: &[],
        }
    };
}

static SCHEMA: [FieldSpec; 18] = [
    spec!(
        "romm_url",
        "connection",
        "RomM URL",
        "str",
        "Base URL of your RomM server"
    ),
    spec!(
        "roms_root",
        "paths",
        "Rom directory",
        "path",
        "Local root of your ROM library"
    ),
    spec!(
        "saves_dir",
        "paths",
        "Saves directory",
        "path",
        "Folder RetroArch reads/writes savegames in"
    ),
    spec!(
        "states_dir",
        "paths",
        "States directory",
        "path",
        "Folder RetroArch reads/writes savestates in"
    ),
    spec!(
        "sort_saves_by_core",
        "behavior",
        "Sort saves by core",
        "bool",
        "Mirror RetroArch's per-core savegame subfolders"
    ),
    spec!(
        "sort_states_by_core",
        "behavior",
        "Sort states by core",
        "bool",
        "Mirror RetroArch's per-core state subfolders"
    ),
    spec!(
        "sync_enabled",
        "behavior",
        "Enable save sync",
        "bool",
        "Auto-push changed savegames to RomM after play"
    ),
    spec!(
        "start_on_login",
        "behavior",
        "Start on login",
        "bool",
        "Launch romhop to the system tray when you log in"
    ),
    spec!(
        "sync_delay_seconds",
        "behavior",
        "Sync delay (seconds)",
        "float",
        "Debounce window before pushing a changed savegame"
    ),
    spec!(
        "download_rate_limit_kbps",
        "behavior",
        "Download limit (KB/s, 0 = unlimited)",
        "int",
        "Throttle downloads; 0 disables the cap"
    ),
    FieldSpec {
        key: "theme_mode",
        category: "behavior",
        label: "Theme",
        ty: "choice",
        help: "Color scheme: system follows the OS preference",
        options: &["system", "light", "dark"],
    },
    FieldSpec {
        key: "theme",
        category: "behavior",
        label: "Color theme",
        ty: "choice",
        help: "Color family of the app",
        options: &["moss", "charcoal", "espresso"],
    },
    spec!(
        "auto_update_check",
        "behavior",
        "Check for updates on launch",
        "bool",
        "Look for a new version at startup (frozen installs only)"
    ),
    spec!(
        "update_include_prereleases",
        "behavior",
        "Include experimental pre-release updates",
        "bool",
        "Opt in to release-candidate and beta builds (frozen installs only)"
    ),
    spec!(
        "debug_logging",
        "behavior",
        "Detailed logging (debug)",
        "bool",
        "Write DEBUG-level entries to the log file (default: INFO only)"
    ),
    spec!(
        "desktop_notifications",
        "behavior",
        "Desktop notifications",
        "bool",
        "Show OS notifications for sync, downloads, and errors when romhop is in the background (requires system tray)"
    ),
    spec!(
        "scan_timeout_seconds",
        "behavior",
        "Upload scan timeout (seconds)",
        "int",
        "How long to wait for RomM to finish importing an uploaded game (0 = skip scan trigger)"
    ),
    spec!(
        "upload_chunk_size_mb",
        "behavior",
        "Upload chunk size (MB)",
        "int",
        "Bytes per chunk when uploading; bigger = fewer round-trips = faster, but a strict reverse proxy may reject large bodies (lower if uploads fail)"
    ),
];

/// The single schema table, same order as Python `SCHEMA`.
pub fn schema() -> &'static [FieldSpec] {
    &SCHEMA
}

fn home() -> PathBuf {
    std::env::home_dir().unwrap_or_default()
}

/// Per-OS defaults.
pub fn default_settings() -> Settings {
    let (saves_dir, states_dir) = if cfg!(windows) {
        let appdata = std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|| home().join("AppData").join("Roaming"));
        let ra = appdata.join("RetroArch");
        (ra.join("saves"), ra.join("states"))
    } else {
        let ra = home().join(".config").join("retroarch");
        (ra.join("saves"), ra.join("states"))
    };
    Settings {
        romm_url: String::new(),
        roms_root: PathBuf::new(),
        saves_dir,
        states_dir,
        platform_overrides: Overrides::new(),
        core_overrides: Overrides::new(),
        sort_saves_by_core: false,
        sort_states_by_core: false,
        sync_delay_seconds: 8.0,
        sync_enabled: false,
        start_on_login: false,
        theme: "moss".into(),
        theme_mode: "system".into(),
        download_rate_limit_kbps: 0,
        auto_update_check: true,
        update_include_prereleases: false,
        debug_logging: false,
        desktop_notifications: false,
        scan_timeout_seconds: 120,
        upload_chunk_size_mb: 8,
    }
}

fn parse_bool(raw: &str) -> bool {
    matches!(raw.trim().to_lowercase().as_str(), "true" | "1" | "yes" | "on")
}

fn parse_int(raw: &str) -> Option<i64> {
    raw.trim().parse().ok()
}

fn parse_float(raw: &str) -> Option<f64> {
    raw.trim().parse().ok()
}

/// Apply a raw ini string to one schema field. `false` = malformed (value untouched).
fn apply_raw(s: &mut Settings, key: &str, raw: &str) -> bool {
    match key {
        "romm_url" => s.romm_url = raw.to_string(),
        "roms_root" => s.roms_root = expanduser(Path::new(raw)),
        "saves_dir" => s.saves_dir = expanduser(Path::new(raw)),
        "states_dir" => s.states_dir = expanduser(Path::new(raw)),
        "sort_saves_by_core" => s.sort_saves_by_core = parse_bool(raw),
        "sort_states_by_core" => s.sort_states_by_core = parse_bool(raw),
        "sync_enabled" => s.sync_enabled = parse_bool(raw),
        "start_on_login" => s.start_on_login = parse_bool(raw),
        "auto_update_check" => s.auto_update_check = parse_bool(raw),
        "update_include_prereleases" => s.update_include_prereleases = parse_bool(raw),
        "debug_logging" => s.debug_logging = parse_bool(raw),
        "desktop_notifications" => s.desktop_notifications = parse_bool(raw),
        "theme_mode" => s.theme_mode = raw.to_string(),
        // An old or unknown value keeps the default.
        "theme" => match schema().iter().find(|f| f.key == key) {
            Some(f) if f.options.contains(&raw) => s.theme = raw.to_string(),
            _ => return false,
        },
        "sync_delay_seconds" => match parse_float(raw) {
            Some(v) => s.sync_delay_seconds = v,
            None => return false,
        },
        "download_rate_limit_kbps" | "scan_timeout_seconds" | "upload_chunk_size_mb" => {
            let Some(v) = parse_int(raw) else {
                return false;
            };
            match key {
                "download_rate_limit_kbps" => s.download_rate_limit_kbps = v,
                "scan_timeout_seconds" => s.scan_timeout_seconds = v,
                _ => s.upload_chunk_size_mb = v,
            }
        }
        _ => return false,
    }
    true
}

fn render_path(p: &Path) -> String {
    // Python renders `Path("")` as "."; keep the ini byte-compatible.
    let s = p.to_string_lossy();
    if s.is_empty() { ".".into() } else { s.into_owned() }
}

fn render_float(v: f64) -> String {
    // `{:?}` keeps the ".0" Python's `str(8.0)` prints.
    format!("{v:?}")
}

/// One field as ini text (paths: empty -> "."). Shared by `format_ini` and frontends.
pub fn render_field(s: &Settings, key: &str) -> String {
    let b = |v: bool| if v { "true" } else { "false" }.to_string();
    match key {
        "romm_url" => s.romm_url.clone(),
        "roms_root" => render_path(&s.roms_root),
        "saves_dir" => render_path(&s.saves_dir),
        "states_dir" => render_path(&s.states_dir),
        "sort_saves_by_core" => b(s.sort_saves_by_core),
        "sort_states_by_core" => b(s.sort_states_by_core),
        "sync_enabled" => b(s.sync_enabled),
        "start_on_login" => b(s.start_on_login),
        "auto_update_check" => b(s.auto_update_check),
        "update_include_prereleases" => b(s.update_include_prereleases),
        "debug_logging" => b(s.debug_logging),
        "desktop_notifications" => b(s.desktop_notifications),
        "theme_mode" => s.theme_mode.clone(),
        "theme" => s.theme.clone(),
        "sync_delay_seconds" => render_float(s.sync_delay_seconds),
        "download_rate_limit_kbps" => s.download_rate_limit_kbps.to_string(),
        "scan_timeout_seconds" => s.scan_timeout_seconds.to_string(),
        "upload_chunk_size_mb" => s.upload_chunk_size_mb.to_string(),
        _ => String::new(),
    }
}

/// Same layout as Python `format_ini`, so both read one file. Only Rust writes `theme`.
pub fn format_ini(settings: &Settings) -> String {
    let mut lines: Vec<String> = Vec::new();
    for category in CATEGORY_ORDER {
        lines.push(format!("[{category}]"));
        for spec in schema().iter().filter(|f| f.category == category) {
            lines.push(format!("# {}", spec.help));
            lines.push(format!("{} = {}", spec.key, render_field(settings, spec.key)));
        }
        lines.push(String::new());
    }
    for (section, map) in [
        ("platform_overrides", &settings.platform_overrides),
        ("core_overrides", &settings.core_overrides),
    ] {
        lines.push(format!("[{section}]"));
        for (k, v) in map {
            lines.push(format!("{k} = {v}"));
        }
        lines.push(String::new());
    }
    lines.join("\n")
}

pub fn save_settings(settings: &Settings, path: &Path) -> Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| Error::io(parent, e))?;
    }
    std::fs::write(path, format_ini(settings)).map_err(|e| Error::io(path, e))
}

type Ini = HashMap<String, Vec<(String, String)>>;

/// Minimal configparser-compatible reader (strict, case-preserving keys, `=`/`:`
/// delimiters, full-line `#`/`;` comments, indented continuation lines).
/// `None` mirrors a `configparser.Error` (python falls back to defaults).
fn parse_ini(text: &str) -> Option<Ini> {
    let mut ini: Ini = HashMap::new();
    let mut section: Option<String> = None;
    for raw in text.lines() {
        let trimmed = raw.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with(';') {
            continue;
        }
        let indented = raw.starts_with(char::is_whitespace);
        if indented
            && let Some(sec) = &section
            && let Some((_, v)) = ini.get_mut(sec).and_then(|o| o.last_mut())
        {
            v.push('\n');
            v.push_str(trimmed);
            continue;
        }
        if trimmed.starts_with('[') && trimmed.ends_with(']') && trimmed.len() > 2 {
            let name = trimmed[1..trimmed.len() - 1].to_string();
            if ini.contains_key(&name) {
                return None;
            }
            ini.insert(name.clone(), Vec::new());
            section = Some(name);
            continue;
        }
        let sec = section.as_ref()?; // option before any section header
        let idx = trimmed.find(['=', ':'])?; // option without delimiter
        let key = trimmed[..idx].trim().to_string();
        let val = trimmed[idx + 1..].trim().to_string();
        let opts = ini.get_mut(sec)?;
        if opts.iter().any(|(k, _)| *k == key) {
            return None;
        }
        opts.push((key, val));
    }
    Some(ini)
}

fn overrides_from(opts: &[(String, String)]) -> Overrides {
    opts.iter().cloned().collect()
}

/// Parse the pre-ini `settings.json`, overlaying onto the defaults.
fn load_legacy_json(path: &Path) -> Option<Settings> {
    let text = std::fs::read_to_string(path).ok()?;
    let data: serde_json::Value = serde_json::from_str(&text).ok()?;
    let obj = data.as_object()?;
    let mut s = default_settings();
    for spec in schema() {
        let Some(v) = obj.get(spec.key) else { continue };
        let raw = match v {
            serde_json::Value::String(x) => x.clone(),
            serde_json::Value::Bool(x) => x.to_string(),
            serde_json::Value::Number(n) => match (spec.ty, n.as_f64()) {
                ("int", Some(f)) if n.as_i64().is_none() => (f as i64).to_string(),
                _ => n.to_string(),
            },
            _ => continue,
        };
        apply_raw(&mut s, spec.key, &raw);
    }
    for key in ["platform_overrides", "core_overrides"] {
        if let Some(m) = obj.get(key).and_then(|v| v.as_object()) {
            let map: Overrides = m
                .iter()
                .map(|(k, v)| (k.clone(), v.as_str().map_or_else(|| v.to_string(), str::to_string)))
                .collect();
            if key == "platform_overrides" {
                s.platform_overrides = map;
            } else {
                s.core_overrides = map;
            }
        }
    }
    Some(s)
}

/// Decode text written in the Windows ANSI code page (Python `open()` without `encoding=`).
#[cfg(windows)]
fn decode_ansi(bytes: &[u8]) -> Option<String> {
    use windows_sys::Win32::Globalization::{CP_ACP, MB_ERR_INVALID_CHARS, MultiByteToWideChar};

    let len = i32::try_from(bytes.len()).ok()?;
    // One byte never yields more than one UTF-16 unit, so `len` is always enough room.
    let mut wide = vec![0u16; bytes.len()];
    // SAFETY: both pointers are valid for the lengths passed alongside them.
    let written = unsafe {
        MultiByteToWideChar(
            CP_ACP,
            MB_ERR_INVALID_CHARS,
            bytes.as_ptr(),
            len,
            wide.as_mut_ptr(),
            len,
        )
    };
    let written = usize::try_from(written).ok().filter(|&n| n > 0)?;
    String::from_utf16(&wide[..written]).ok()
}

/// Only Windows wrote `settings.ini` in anything but UTF-8.
#[cfg(not(windows))]
fn decode_ansi(_bytes: &[u8]) -> Option<String> {
    None
}

/// `None` when the file cannot be read, decoded or parsed.
fn read_ini(path: &Path) -> Option<Ini> {
    let bytes = std::fs::read(path).ok()?;
    let text = String::from_utf8(bytes).map_or_else(|e| decode_ansi(e.as_bytes()), Some)?;
    parse_ini(&text)
}

/// Missing/malformed values fall back to the default; legacy `settings.json` next to `path` is migrated.
pub fn load_settings(path: &Path) -> Settings {
    if !path.exists() {
        let legacy = crate::paths::legacy_settings_path(path);
        if legacy.exists() {
            let Some(settings) = load_legacy_json(&legacy) else {
                return default_settings();
            };
            let _ = save_settings(&settings, path); // best effort
            return settings;
        }
        return default_settings();
    }
    let Some(ini) = read_ini(path) else {
        log::warn!("unreadable settings, using defaults: {}", path.display());
        // The next save overwrites `path`, so keep the user's file (best effort).
        let _ = std::fs::copy(path, path.with_extension("ini.bak"));
        return default_settings();
    };
    log::debug!("settings loaded from {}", path.display());
    let mut s = default_settings();
    for spec in schema() {
        let Some(opts) = ini.get(spec.category) else {
            continue;
        };
        if let Some((_, raw)) = opts.iter().find(|(k, _)| k == spec.key) {
            apply_raw(&mut s, spec.key, raw); // malformed -> default stays
        }
    }
    if let Some(o) = ini.get("platform_overrides") {
        s.platform_overrides = overrides_from(o);
    }
    if let Some(o) = ini.get("core_overrides") {
        s.core_overrides = overrides_from(o);
    }
    s
}

pub fn roms_root_configured(settings: &Settings) -> bool {
    let s = settings.roms_root.to_string_lossy();
    !s.is_empty() && s != "."
}

/// Why `roms_root` cannot be used for downloads/uploads. `Display` states the problem without naming
/// a frontend command; frontends add their own hint.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum RomsRootIssue {
    /// Empty (or `.`).
    #[error("ROMs folder is not set.")]
    NotSet,
    #[error("ROMs folder '{}' is on a path that does not exist.", .0.display())]
    Missing(PathBuf),
    /// `at` is the existing part of `root` that is a file.
    #[error("ROMs folder '{}': '{}' is not a directory.", .root.display(), .at.display())]
    NotADirectory { root: PathBuf, at: PathBuf },
    /// `at` is the closest existing folder of `root`.
    #[error(
        "ROMs folder '{}' is not writable \u{2014} no write permission on '{}'. \
         Pick a folder you own, e.g. under your home directory.",
        .root.display(),
        .at.display()
    )]
    NotWritable { root: PathBuf, at: PathBuf },
}

/// `roms_root` MUST be set and usable.
pub fn check_roms_root(settings: &Settings) -> std::result::Result<(), RomsRootIssue> {
    if !roms_root_configured(settings) {
        return Err(RomsRootIssue::NotSet);
    }
    match roms_root_problem(&settings.roms_root) {
        Some(problem) => Err(problem),
        None => Ok(()),
    }
}

/// `~` / `~/x` -> home dir (Python `Path.expanduser`); other paths unchanged.
pub fn expanduser(p: &Path) -> PathBuf {
    expanduser_with(p, &home())
}

/// [`expanduser`] against an explicit home dir (testable without touching `$HOME`).
pub fn expanduser_with(p: &Path, home: &Path) -> PathBuf {
    let s = p.to_string_lossy();
    if s == "~" {
        return home.to_path_buf();
    }
    match s.strip_prefix("~/").or_else(|| s.strip_prefix("~\\")) {
        Some(rest) => home.join(rest),
        None => p.to_path_buf(),
    }
}

/// True when a folder can be created (and removed) inside `dir`. Not the same as a file: Windows lets
/// users create folders in `C:\`, but no files.
fn can_create_folder(dir: &Path) -> bool {
    let probe = dir.join(format!(".romhop-folder-probe-{}", std::process::id()));
    let created = std::fs::create_dir(&probe).is_ok();
    if created {
        let _ = std::fs::remove_dir(&probe);
    }
    created
}

/// True when a file can be created (and removed) inside `dir`.
fn dir_writable(dir: &Path) -> bool {
    let probe = dir.join(format!(".romhop-write-probe-{}", std::process::id()));
    match std::fs::OpenOptions::new().write(true).create_new(true).open(&probe) {
        Ok(_) => {
            let _ = std::fs::remove_file(&probe);
            true
        }
        Err(_) => false,
    }
}

/// No ROMs folder is set. Looks at the path only, not at the disk.
pub fn roms_root_unset(roms_root: &Path) -> bool {
    let root = expanduser(roms_root);
    root.as_os_str().is_empty() || root.as_os_str() == "."
}

/// What is wrong with the roms root, or `None` when usable.
pub fn roms_root_problem(roms_root: &Path) -> Option<RomsRootIssue> {
    let root = expanduser(roms_root);
    if roms_root_unset(&root) {
        return Some(RomsRootIssue::NotSet);
    }
    let mut at = root.clone();
    while !at.exists() {
        match at.parent() {
            Some(parent) if parent != at && !parent.as_os_str().is_empty() => at = parent.to_path_buf(),
            _ => break,
        }
    }
    if !at.exists() {
        return Some(RomsRootIssue::Missing(root));
    }
    if !at.is_dir() {
        return Some(RomsRootIssue::NotADirectory { root, at });
    }
    let usable = if at == root {
        dir_writable(&at)
    } else {
        can_create_folder(&at)
    };
    if !usable {
        return Some(RomsRootIssue::NotWritable { root, at });
    }
    None
}

/// Set one schema key from a CLI string (`config set`). Paths accept `~`. Err(Config(msg)) on unknown key / bad number.
pub fn set_value(settings: &mut Settings, key: &str, value: &str) -> Result<()> {
    let Some(spec) = schema().iter().find(|f| f.key == key) else {
        let allowed: Vec<&str> = schema().iter().map(|f| f.key).collect();
        return Err(Error::Config(format!(
            "Unknown setting '{key}'. Settable: {}",
            allowed.join(", ")
        )));
    };
    match spec.ty {
        "choice" if !spec.options.contains(&value) => {
            return Err(Error::Config(format!(
                "{key} must be one of {}, got {value:?}",
                spec.options.join(", ")
            )));
        }
        _ => {
            if !apply_raw(settings, key, value) {
                let what = if spec.ty == "int" { "an integer" } else { "a number" };
                return Err(Error::Config(format!("{key} must be {what}, got {value:?}")));
            }
        }
    }
    Ok(())
}
