//! Port of `sync.watch_and_push` on the `notify` crate, plus the startup reconciliation pass (TASK-060).
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::{Duration, Instant};

use notify::{RecursiveMode, Watcher};

use crate::cancel::CancelToken;
use crate::config::Settings;
use crate::error::{Error, Result};
use crate::fsutil::{to_json_ascii_pretty, write_atomic};
use crate::mapping_cache::{MappingCache, RomEntry};
use crate::model::Overrides;
use crate::romm_client::RommClient;
use crate::sync::{Seen, is_watched_file, push_save_file};

/// How often the watch loop wakes up to check `cancel` and flush debounced paths.
const TICK: Duration = Duration::from_millis(200);

/// Something worth telling the user while watching.
#[derive(Debug, Clone)]
pub enum SyncEvent {
    /// [`watch_saves`] is set up (cache loaded). `watching` = the saves/states dirs that exist; empty means the
    /// call returns at once. Sent before the blocking watch starts.
    Started { watching: Vec<PathBuf> },
    /// `Synced <file_name>` (Python `ActivityKind.SYNC_PUSH`).
    Pushed { file_name: String },
    /// Save collides across systems; carries the candidates for the "Set a core mapping" hint.
    Ambiguous {
        path: PathBuf,
        candidates: Vec<RomEntry>,
    },
    /// Upload of one file failed; watching continues.
    Failed { path: PathBuf, message: String },
}

/// Settings seconds -> debounce window. Negative, NaN or infinite values fall back to no debounce.
pub fn debounce_from(seconds: f64) -> Duration {
    if seconds.is_finite() && seconds > 0.0 {
        Duration::from_secs_f64(seconds)
    } else {
        Duration::ZERO
    }
}

/// Everything a frontend does to watch saves: load the mapping cache, build [`WatchOptions`] from `settings`
/// (`sync_seen.json` sits beside the cache), announce [`SyncEvent::Started`], then [`watch_and_push`]. Blocks until
/// `cancel` is set (or no dir exists).
pub fn watch_saves(
    settings: &Settings,
    client: &RommClient,
    mapping_cache_path: &Path,
    cancel: &CancelToken,
    on_event: &mut dyn FnMut(SyncEvent),
) -> Result<()> {
    let cache = MappingCache::load(mapping_cache_path)?;
    let dirs = [settings.saves_dir.clone(), settings.states_dir.clone()];
    let opts = WatchOptions {
        debounce: debounce_from(settings.sync_delay_seconds),
        core_overrides: settings.core_overrides.clone(),
        state_path: Some(crate::paths::sibling_data_file(
            mapping_cache_path,
            "sync_seen.json",
        )),
    };
    let watching = dirs.iter().filter(|d| d.is_dir()).cloned().collect();
    on_event(SyncEvent::Started { watching });
    watch_and_push(&dirs, &cache, client, &opts, cancel, on_event)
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
/// 2. Watch with debounce; push each changed regular file; persist digests after each push;
///    poll `cancel` often enough to stop within ~1 s.
///
/// Per-file upload errors become `SyncEvent::Failed`, they do not end the watch.
pub fn watch_and_push(
    dirs: &[PathBuf],
    cache: &MappingCache,
    client: &RommClient,
    opts: &WatchOptions,
    cancel: &CancelToken,
    on_event: &mut dyn FnMut(SyncEvent),
) -> Result<()> {
    let existing: Vec<&PathBuf> = dirs.iter().filter(|d| d.is_dir()).collect();
    if existing.is_empty() || cancel.is_cancelled() {
        return Ok(());
    }

    // Start the watcher before reconciling: a change that lands during the walk is queued, not lost.
    // Digests make a duplicate push a no-op.
    let (tx, rx) = mpsc::channel();
    let mut watcher = notify::recommended_watcher(move |event| {
        let _ = tx.send(event);
    })
    .map_err(|e| Error::Config(format!("file watcher: {e}")))?;
    for dir in &existing {
        watcher
            .watch(dir, RecursiveMode::Recursive)
            .map_err(|e| Error::Config(format!("cannot watch {}: {e}", dir.display())))?;
    }

    let mut seen = match &opts.state_path {
        Some(path) => load_seen(path),
        None => Seen::new(),
    };

    if opts.state_path.is_some() {
        let mut files = Vec::new();
        for dir in &existing {
            collect_watched_files(dir, &mut files);
        }
        files.sort();
        for path in files {
            if cancel.is_cancelled() {
                return Ok(());
            }
            push_one(&path, cache, client, opts, &mut seen, on_event);
        }
    }

    // Debounce: a path is pushed once no event for it arrived for `opts.debounce`.
    let mut pending: HashMap<PathBuf, Instant> = HashMap::new();
    loop {
        if cancel.is_cancelled() {
            return Ok(());
        }
        match rx.recv_timeout(TICK) {
            Ok(Ok(event)) => {
                let now = Instant::now();
                for path in event.paths {
                    pending.insert(path, now);
                }
            }
            // A watcher backend error is not fatal: the next event or the next reconcile still catches up.
            Ok(Err(_)) | Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return Ok(()),
        }
        let now = Instant::now();
        let due: Vec<PathBuf> = pending
            .iter()
            .filter(|(_, last)| now.duration_since(**last) >= opts.debounce)
            .map(|(path, _)| path.clone())
            .collect();
        for path in due {
            pending.remove(&path);
            if cancel.is_cancelled() {
                return Ok(());
            }
            if path.is_file() {
                push_one(&path, cache, client, opts, &mut seen, on_event);
            }
        }
    }
}

/// Push one file, report the outcome, persist digests after a successful upload.
fn push_one(
    path: &Path,
    cache: &MappingCache,
    client: &RommClient,
    opts: &WatchOptions,
    seen: &mut Seen,
    on_event: &mut dyn FnMut(SyncEvent),
) {
    let result = {
        let mut ambiguous = |p: &Path, candidates: &[RomEntry]| {
            on_event(SyncEvent::Ambiguous {
                path: p.to_path_buf(),
                candidates: candidates.to_vec(),
            });
        };
        push_save_file(
            path,
            cache,
            client,
            seen,
            &opts.core_overrides,
            Some(&mut ambiguous as &mut dyn FnMut(&Path, &[RomEntry])),
        )
    };
    match result {
        Ok(true) => {
            let file_name = path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            on_event(SyncEvent::Pushed { file_name });
            if let Some(state_path) = &opts.state_path
                && let Err(e) = save_seen(state_path, seen)
            {
                on_event(SyncEvent::Failed {
                    path: state_path.clone(),
                    message: e.to_string(),
                });
            }
        }
        Ok(false) => {}
        Err(e) => on_event(SyncEvent::Failed {
            path: path.to_path_buf(),
            message: e.to_string(),
        }),
    }
}

/// Every regular file under `dir` (recursive) whose name is a watched save or savestate.
fn collect_watched_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_watched_files(&path, out);
        } else if path.is_file() && is_watched_file(&entry.file_name().to_string_lossy()) {
            out.push(path);
        }
    }
}

/// Persisted digests, missing/corrupt file -> empty.
pub fn load_seen(path: &Path) -> Seen {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|text| serde_json::from_str::<Seen>(&text).ok())
        .unwrap_or_default()
}

/// Write digests as sorted, Python-compatible JSON (atomic). Read back by `load_seen`.
pub fn save_seen(path: &Path, seen: &Seen) -> Result<()> {
    let sorted: BTreeMap<&String, &String> = seen.iter().collect();
    let text = to_json_ascii_pretty(&sorted)?;
    write_atomic(path, text.as_bytes())
}
