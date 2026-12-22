//! Port of `pull.py`: restore saves/states from RomM into the local RetroArch layout.
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use crate::config::Settings;
use crate::error::{Error, Result};
use crate::fsutil::safe_component;
use crate::mapping_cache::RomEntry;
use crate::romm_client::RommClient;
use crate::sync::is_state_file;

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
    item: &PullItem,
    saves_dir: &Path,
    states_dir: &Path,
    sort_saves_by_core: bool,
    sort_states_by_core: bool,
) -> PathBuf {
    let (base, sort) = match item.kind {
        PullKind::Save => (saves_dir, sort_saves_by_core),
        PullKind::State => (states_dir, sort_states_by_core),
    };
    if let Some(existing) = find_existing(base, &item.file_name) {
        return existing;
    }
    match item.emulator.as_deref() {
        Some(core) if sort && !core.is_empty() => base.join(core).join(&item.file_name),
        _ => base.join(&item.file_name),
    }
}

/// First regular file named `file_name` anywhere under `base` (exact name compare, no glob). Entries visited in sorted order.
fn find_existing(base: &Path, file_name: &str) -> Option<PathBuf> {
    let mut entries: Vec<_> = std::fs::read_dir(base).ok()?.filter_map(|e| e.ok()).collect();
    entries.sort_by_key(|e| e.file_name());
    let mut subdirs = Vec::new();
    for entry in entries {
        let path = entry.path();
        if entry.file_name() == std::ffi::OsStr::new(file_name) && path.is_file() {
            return Some(path);
        }
        if path.is_dir() {
            subdirs.push(path);
        }
    }
    subdirs.iter().find_map(|d| find_existing(d, file_name))
}

/// Callbacks and policy for `pull_games`.
#[derive(Default)]
#[allow(clippy::type_complexity)] // boxed callbacks, one alias each would not read better
pub struct PullOptions<'a> {
    /// On a differing local file always take the remote one, no `on_conflict` call.
    pub take_remote: bool,
    /// `(item, local_path, local_mtime)` -> true = take remote. Absent = keep local.
    pub on_conflict: Option<Box<dyn FnMut(&PullItem, &Path, SystemTime) -> bool + 'a>>,
    pub on_written: Option<Box<dyn FnMut(&Path) + 'a>>,
    /// Local write failure or unsafe server name (run continues, counted in `failed`).
    pub on_error: Option<Box<dyn FnMut(&Path, &std::io::Error) + 'a>>,
}

/// For every entry fetch saves then states (`list_*` + `download_*_content`), write/skip/keep per Python `pull_games`:
/// no local file -> write; identical bytes -> skipped; differing -> take remote if `take_remote` or `on_conflict` says so, else kept.
/// Parent dirs are created. HTTP 404 on content -> `missing`; other HTTP/network errors abort with `Err`.
pub fn pull_games(
    client: &RommClient,
    entries: &[RomEntry],
    settings: &Settings,
    opts: &mut PullOptions<'_>,
) -> Result<PullSummary> {
    let mut summary = PullSummary::default();
    for entry in entries {
        for source in [PullKind::Save, PullKind::State] {
            let remotes = match source {
                PullKind::Save => client.list_saves(entry.rom_id)?,
                PullKind::State => client.list_states(entry.rom_id)?,
            };
            for remote in remotes {
                let core = remote.emulator.as_deref().filter(|c| !c.is_empty());
                if !safe_component(&remote.file_name) || core.is_some_and(|c| !safe_component(c)) {
                    summary.failed += 1;
                    if let Some(cb) = opts.on_error.as_mut() {
                        let err = std::io::Error::new(
                            std::io::ErrorKind::InvalidInput,
                            format!("unsafe name from server (emulator {core:?})"),
                        );
                        cb(Path::new(&remote.file_name), &err);
                    }
                    continue;
                }
                let fetched = match source {
                    PullKind::Save => client.download_save_content(remote.id),
                    PullKind::State => client.download_state_content(remote.id),
                };
                let data = match fetched {
                    Ok(data) => data,
                    // Orphan row: listed but content blob gone. Benign, not a write failure.
                    Err(Error::Http { status: 404, .. }) => {
                        summary.missing += 1;
                        continue;
                    }
                    Err(e) => return Err(e),
                };
                // Route by extension, not endpoint: legacy `.state*` uploads sit under /api/saves.
                let kind = if is_state_file(&remote.file_name) {
                    PullKind::State
                } else {
                    PullKind::Save
                };
                let item = PullItem {
                    kind,
                    rom_id: entry.rom_id,
                    file_name: remote.file_name,
                    emulator: remote.emulator,
                    remote_updated: remote.updated_at,
                    data,
                };
                let target = resolve_target(
                    &item,
                    &settings.saves_dir,
                    &settings.states_dir,
                    settings.sort_saves_by_core,
                    settings.sort_states_by_core,
                );
                if let Ok(meta) = std::fs::metadata(&target) {
                    if std::fs::read(&target).is_ok_and(|local| local == item.data) {
                        summary.skipped += 1;
                        continue;
                    }
                    if !opts.take_remote {
                        let mtime = meta.modified().unwrap_or(SystemTime::UNIX_EPOCH);
                        let take = match opts.on_conflict.as_mut() {
                            Some(cb) => cb(&item, &target, mtime),
                            None => false,
                        };
                        log::info!("pull conflict for {}: take remote = {take}", target.display());
                        if !take {
                            summary.kept += 1;
                            continue;
                        }
                    }
                }
                let write = target
                    .parent()
                    .map_or(Ok(()), std::fs::create_dir_all)
                    .and_then(|_| std::fs::write(&target, &item.data));
                match write {
                    Ok(()) => {
                        summary.written += 1;
                        if let Some(cb) = opts.on_written.as_mut() {
                            cb(&target);
                        }
                    }
                    Err(e) => {
                        // One unwritable file must not abort the run.
                        summary.failed += 1;
                        log::warn!("pull could not write {}: {e}", target.display());
                        if let Some(cb) = opts.on_error.as_mut() {
                            cb(&target, &e);
                        }
                    }
                }
            }
        }
    }
    log::info!("pull done: {summary:?}");
    Ok(summary)
}
