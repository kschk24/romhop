//! Port of `pull.py`: restore saves/states from RomM into the local RetroArch layout.
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use crate::config::Settings;
use crate::error::Result;
use crate::mapping_cache::RomEntry;
use crate::romm_client::RommClient;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PullKind {
    Save,
    State,
}

/// One remote file already downloaded. `kind` is decided by file EXTENSION (`sync::is_state_file`), not by endpoint.
#[derive(Debug, Clone)]
pub struct PullItem {
    pub kind: PullKind,
    pub rom_id: i64,
    pub file_name: String,
    pub emulator: Option<String>,
    pub remote_updated: Option<String>,
    pub data: Vec<u8>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PullSummary {
    pub written: usize,
    pub skipped: usize,
    pub kept: usize,
    pub failed: usize,
    /// Remote rows whose `/content` returned 404 (server-side orphan). Not an error, no `on_error`.
    pub missing: usize,
}

/// Local path for `item`. An existing file of the same name anywhere under the kind's dir wins (glob metacharacters such as `[!]`
/// in names are literal); else `<dir>/<emulator>/<file_name>` when the kind's sort flag is on and `emulator` is non-empty; else flat.
pub fn resolve_target(
    _item: &PullItem,
    _saves_dir: &Path,
    _states_dir: &Path,
    _sort_saves_by_core: bool,
    _sort_states_by_core: bool,
) -> PathBuf {
    todo!("pull-core: resolve_target")
}

/// Callbacks and policy for `pull_games`.
#[derive(Default)]
pub struct PullOptions<'a> {
    /// On a differing local file always take the remote one, no `on_conflict` call.
    pub take_remote: bool,
    /// `(item, local_path, local_mtime)` -> true = take remote. Absent = keep local.
    pub on_conflict: Option<Box<dyn FnMut(&PullItem, &Path, SystemTime) -> bool + 'a>>,
    pub on_written: Option<Box<dyn FnMut(&Path) + 'a>>,
    /// Local write failure (run continues, counted in `failed`).
    pub on_error: Option<Box<dyn FnMut(&Path, &std::io::Error) + 'a>>,
}

/// For every entry fetch saves then states (`list_*` + `download_*_content`), write/skip/keep per Python `pull_games`:
/// no local file -> write; identical bytes -> skipped; differing -> take remote if `take_remote` or `on_conflict` says so, else kept.
/// Parent dirs are created. HTTP 404 on content -> `missing`; other HTTP/network errors abort with `Err`.
pub fn pull_games(
    _client: &RommClient,
    _entries: &[RomEntry],
    _settings: &Settings,
    _opts: &mut PullOptions<'_>,
) -> Result<PullSummary> {
    todo!("pull-core: pull_games")
}
