//! RetroArch detection (port of `retroarch_cfg.py`): read the save/state folders and the per-core sort flags
//! from `retroarch.cfg`. Non-Windows reads the standard location, Windows reads `<install folder>/retroarch.cfg`.
use std::path::{Path, PathBuf};

use crate::paths::{Env, Os};

/// What `detect` found. A slot is `None` when the key is absent, empty or `default`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Detected {
    pub saves_dir: Option<PathBuf>,
    pub states_dir: Option<PathBuf>,
    pub sort_saves: bool,
    pub sort_states: bool,
}

/// Cfg value -> path. `None` = "no fixed folder". `:` means the folder holding the cfg; the rest may use `\` or `/`.
fn resolve(value: Option<&str>, cfg_path: &Path, home: &Path) -> Option<PathBuf> {
    let value = value?.trim().trim_matches('"');
    if value.is_empty() || value.eq_ignore_ascii_case("default") {
        return None;
    }
    let cfg_dir = cfg_path.parent().unwrap_or(Path::new("."));
    if let Some(rel) = value.strip_prefix(':') {
        let rel = rel.replace('\\', "/");
        let mut out = cfg_dir.to_path_buf();
        for part in rel.split('/').filter(|p| !p.is_empty()) {
            out.push(part);
        }
        return Some(out);
    }
    if let Some(rest) = value.strip_prefix("~/") {
        return Some(home.join(rest));
    }
    if value == "~" {
        return Some(home.to_path_buf());
    }
    Some(PathBuf::from(value))
}

/// Last assignment of each key wins; the raw (untrimmed) value is returned.
fn lookup<'a>(text: &'a str, key: &str) -> Option<&'a str> {
    text.lines()
        .filter_map(|line| line.split_once('='))
        .filter(|(k, _)| k.trim() == key)
        .map(|(_, v)| v)
        .next_back()
}

fn flag(text: &str, key: &str) -> bool {
    lookup(text, key).is_some_and(|v| v.trim().trim_matches('"').eq_ignore_ascii_case("true"))
}

/// Parse one `retroarch.cfg`. Missing/unreadable file -> everything unset.
pub fn parse_cfg(cfg_path: &Path, home: &Path) -> Detected {
    let Ok(bytes) = std::fs::read(cfg_path) else {
        return Detected::default();
    };
    let text = String::from_utf8_lossy(&bytes);
    Detected {
        saves_dir: resolve(lookup(&text, "savefile_directory"), cfg_path, home),
        states_dir: resolve(lookup(&text, "savestate_directory"), cfg_path, home),
        sort_saves: flag(&text, "sort_savefiles_enable"),
        sort_states: flag(&text, "sort_savestates_enable"),
    }
}

/// Standard non-Windows cfg path (`$XDG_CONFIG_HOME|~/.config`/retroarch/retroarch.cfg) if the file exists.
pub fn default_cfg_path(env: &Env) -> Option<PathBuf> {
    let base = env
        .xdg_config_home
        .as_ref()
        .and_then(|v| v.to_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| env.home.join(".config"));
    let cfg = base.join("retroarch").join("retroarch.cfg");
    cfg.exists().then_some(cfg)
}

/// Detection for an explicit platform/env (testable everywhere). Windows needs `install_folder`.
pub fn detect_for(os: Os, env: &Env, install_folder: Option<&Path>) -> Detected {
    let cfg = match os {
        Os::Windows => install_folder
            .map(|f| f.join("retroarch.cfg"))
            .filter(|c| c.exists()),
        Os::Linux => default_cfg_path(env),
    };
    cfg.map(|c| parse_cfg(&c, &env.home)).unwrap_or_default()
}

/// Detection on this machine.
pub fn detect(install_folder: Option<&Path>) -> Detected {
    detect_for(Os::current(), &Env::from_process(), install_folder)
}
