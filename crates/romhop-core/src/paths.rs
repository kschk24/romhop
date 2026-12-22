//! platformdirs-compatible locations (spec §3). appname `romhop`, appauthor = appname, roaming=false.
//! Linux: `$XDG_CONFIG_HOME|~/.config/romhop`, `$XDG_DATA_HOME|~/.local/share/romhop`.
//! Windows: `%LOCALAPPDATA%\romhop\romhop` for BOTH config and data (NOT `%APPDATA%`).
//! macOS is a non-goal: it gets the Linux (XDG) rules.
//!
//! Resolution is split into a pure part (`*_for`, takes an explicit `Os` and `Env`)
//! so every platform's rules can be tested on every host.
use std::ffi::OsString;
use std::path::{Path, PathBuf};

const APP: &str = "romhop";

/// Target platform whose directory rules apply.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Os {
    Linux,
    Windows,
}

impl Os {
    /// The platform this binary was built for.
    pub fn current() -> Os {
        if cfg!(windows) { Os::Windows } else { Os::Linux }
    }
}

/// Environment inputs that affect the directory rules.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Env {
    /// `$XDG_CONFIG_HOME`, raw value.
    pub xdg_config_home: Option<OsString>,
    /// `$XDG_DATA_HOME`, raw value.
    pub xdg_data_home: Option<OsString>,
    /// `$XDG_STATE_HOME`, raw value.
    pub xdg_state_home: Option<OsString>,
    /// `$XDG_CACHE_HOME`, raw value.
    pub xdg_cache_home: Option<OsString>,
    /// `%LOCALAPPDATA%`, raw value.
    pub local_app_data: Option<OsString>,
    /// User home directory.
    pub home: PathBuf,
}

impl Env {
    /// Read the inputs from the running process.
    pub fn from_process() -> Env {
        Env {
            xdg_config_home: std::env::var_os("XDG_CONFIG_HOME"),
            xdg_data_home: std::env::var_os("XDG_DATA_HOME"),
            xdg_state_home: std::env::var_os("XDG_STATE_HOME"),
            xdg_cache_home: std::env::var_os("XDG_CACHE_HOME"),
            local_app_data: std::env::var_os("LOCALAPPDATA"),
            home: std::env::home_dir().unwrap_or_else(|| PathBuf::from(".")),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Config,
    Data,
}

/// Non-blank XDG value, trimmed, as platformdirs reads it (no absolute-path check).
fn xdg_value(raw: &Option<OsString>) -> Option<PathBuf> {
    let s = raw.as_ref()?.to_str()?.trim();
    if s.is_empty() { None } else { Some(PathBuf::from(s)) }
}

fn dir_for(os: Os, kind: Kind, env: &Env) -> PathBuf {
    match os {
        Os::Linux => {
            let (xdg, fallback) = match kind {
                Kind::Config => (&env.xdg_config_home, ".config"),
                Kind::Data => (&env.xdg_data_home, ".local/share"),
            };
            let base = xdg_value(xdg).unwrap_or_else(|| env.home.join(fallback));
            base.join(APP)
        }
        Os::Windows => {
            let base = env
                .local_app_data
                .as_ref()
                .filter(|v| !v.is_empty())
                .map(PathBuf::from)
                .unwrap_or_else(|| env.home.join("AppData").join("Local"));
            // appauthor defaults to appname, so the path doubles the name.
            base.join(APP).join(APP)
        }
    }
}

/// Config dir for `os` given `env`.
pub fn config_dir_for(os: Os, env: &Env) -> PathBuf {
    dir_for(os, Kind::Config, env)
}

/// Data dir for `os` given `env`.
pub fn data_dir_for(os: Os, env: &Env) -> PathBuf {
    dir_for(os, Kind::Data, env)
}

/// Cache dir for `os` given `env` (platformdirs `user_cache_dir`): Linux `$XDG_CACHE_HOME|~/.cache/romhop`,
/// Windows `%LOCALAPPDATA%\romhop\romhop\Cache`.
pub fn cache_dir_for(os: Os, env: &Env) -> PathBuf {
    match os {
        Os::Linux => xdg_value(&env.xdg_cache_home)
            .unwrap_or_else(|| env.home.join(".cache"))
            .join(APP),
        Os::Windows => data_dir_for(os, env).join("Cache"),
    }
}

/// Log dir for `os` given `env` (platformdirs `user_log_dir`): Linux `$XDG_STATE_HOME|~/.local/state/romhop/log`,
/// Windows `%LOCALAPPDATA%\romhop\romhop\Logs`.
pub fn log_dir_for(os: Os, env: &Env) -> PathBuf {
    match os {
        Os::Linux => xdg_value(&env.xdg_state_home)
            .unwrap_or_else(|| env.home.join(".local/state"))
            .join(APP)
            .join("log"),
        Os::Windows => data_dir_for(os, env).join("Logs"),
    }
}

/// `<config_dir>/settings.ini` for an explicit platform and env.
pub fn settings_path_for(os: Os, env: &Env) -> PathBuf {
    config_dir_for(os, env).join("settings.ini")
}

/// Path-only helper shared by the data-file accessors.
fn data_file(os: Os, env: &Env, name: &str) -> PathBuf {
    data_dir_for(os, env).join(name)
}

/// romhop log dir for the current platform.
pub fn log_dir() -> PathBuf {
    log_dir_for(Os::current(), &Env::from_process())
}

/// `<config_dir>/settings.ini`
pub fn settings_path() -> PathBuf {
    settings_path_for(Os::current(), &Env::from_process())
}

/// romhop config dir for the current platform.
pub fn config_dir() -> PathBuf {
    config_dir_for(Os::current(), &Env::from_process())
}

/// romhop data dir for the current platform.
pub fn data_dir() -> PathBuf {
    data_dir_for(Os::current(), &Env::from_process())
}

/// `<data_dir>/mapping_cache.json`
pub fn mapping_cache_path() -> PathBuf {
    data_file(Os::current(), &Env::from_process(), "mapping_cache.json")
}

/// `<data_dir>/platform_names.json`
pub fn platform_names_path() -> PathBuf {
    data_file(Os::current(), &Env::from_process(), "platform_names.json")
}

/// romhop cache dir for the current platform.
pub fn cache_dir() -> PathBuf {
    cache_dir_for(Os::current(), &Env::from_process())
}

/// Full-size covers, `<cache_dir>/covers`.
pub fn covers_dir(cache_dir: &Path) -> PathBuf {
    cache_dir.join("covers")
}

/// The last rom list, `<cache_dir>/library.json`.
pub fn library_cache_path(cache_dir: &Path) -> PathBuf {
    cache_dir.join("library.json")
}

/// Downscaled cover thumbnails for `os` given `env`: Linux `<cache_dir>/thumbs`; Windows
/// `%LOCALAPPDATA%\romhop\thumbs`, outside the cache dir, where existing installs have them.
pub fn thumbs_dir_for(os: Os, env: &Env) -> PathBuf {
    match os {
        Os::Linux => cache_dir_for(os, env).join("thumbs"),
        Os::Windows => data_dir_for(os, env).with_file_name("thumbs"),
    }
}

/// Thumbnail dir for the current platform.
pub fn thumbs_dir() -> PathBuf {
    thumbs_dir_for(Os::current(), &Env::from_process())
}

/// State files live in the data dir next to the mapping cache.
fn sibling_data_file(mapping_cache_path: &Path, name: &str) -> PathBuf {
    mapping_cache_path.with_file_name(name)
}

/// `download_queue.json` beside the mapping cache.
pub fn download_queue_path(mapping_cache_path: &Path) -> PathBuf {
    sibling_data_file(mapping_cache_path, "download_queue.json")
}

/// `upload_session.json` beside the mapping cache.
pub fn upload_session_path(mapping_cache_path: &Path) -> PathBuf {
    sibling_data_file(mapping_cache_path, "upload_session.json")
}

/// The last version whose changelog was shown, beside the mapping cache.
pub fn whats_new_seen_path(mapping_cache_path: &Path) -> PathBuf {
    sibling_data_file(mapping_cache_path, "whats_new_seen")
}

/// The Python app's old `settings.json`, beside `settings.ini`.
pub fn legacy_settings_path(settings_path: &Path) -> PathBuf {
    settings_path.with_file_name("settings.json")
}
