//! Port of `sync.watch_and_push` on the `notify` crate, plus the startup reconciliation pass (TASK-060).
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::cancel::CancelToken;
use crate::error::Result;
use crate::mapping_cache::{MappingCache, RomEntry};
use crate::model::Overrides;
use crate::romm_client::RommClient;

/// Something worth telling the user while watching.
#[derive(Debug, Clone)]
pub enum SyncEvent {
    /// `Synced <file_name>` (Python `ActivityKind.SYNC_PUSH`).
    Pushed { file_name: String },
    /// Save collides across systems; carries the candidates for the "Set a core mapping" hint.
    Ambiguous { path: PathBuf, candidates: Vec<RomEntry> },
    /// Upload of one file failed; watching continues.
    Failed { path: PathBuf, message: String },
}

pub struct WatchOptions {
    /// Quiet period before a changed file is uploaded (`Settings.sync_delay_seconds`).
    pub debounce: Duration,
    pub core_overrides: Overrides,
    /// JSON file holding the persisted `Seen` digests (path -> md5), written atomically via `fsutil::write_atomic`.
    /// `None` disables persistence and reconciliation. CLI passes `<data_dir>/sync_seen.json`.
    pub state_path: Option<PathBuf>,
}

/// Block until `cancel` is set. Only existing dirs are watched (recursively); none exist -> return `Ok(())` at once.
/// 1. Reconcile: load persisted digests from `state_path`, walk the dirs and push every watched file whose digest differs
///    (files that changed while not watching) via `sync::push_save_file`.
/// 2. Watch with debounce; push each changed regular file; persist digests after each push; poll `cancel` often enough to stop within ~1 s.
/// Per-file upload errors become `SyncEvent::Failed`, they do not end the watch.
pub fn watch_and_push(
    _dirs: &[PathBuf],
    _cache: &MappingCache,
    _client: &RommClient,
    _opts: &WatchOptions,
    _cancel: &CancelToken,
    _on_event: &mut dyn FnMut(SyncEvent),
) -> Result<()> {
    todo!("sync-watch: watch_and_push")
}

/// Persisted digests, missing/corrupt file -> empty.
pub fn load_seen(_path: &Path) -> crate::sync::Seen {
    todo!("sync-watch: load_seen")
}
