use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use romhop_core::config;
use romhop_core::download::{BatchEvent, BatchOptions, DownloadBatchSummary, RateLimitSource, download_batch};
use romhop_core::download_queue::{self, DownloadQueue, QueueCounts, QueueItem, QueueRunEvent, with_queue};
use romhop_core::library_cache;
use romhop_core::mapping_cache::MappingCache;
use romhop_core::paths;
use romhop_core::{CancelToken, Rom};

use super::{Shared, lock, svc_err};
use crate::events::{ActivityKind, AppEvent, DownloadEvent, EventSink, QueueEvent};
use crate::services::{DownloadService, DownloadSummary, QueueSnapshot};
use crate::vm::failure;

pub struct RealDownloads {
    shared: Arc<Shared>,
    /// The queue file already had roms when this service was built (= left over from a previous run); the first
    /// `run_queue` reports it once.
    restored: AtomicBool,
    /// Games enqueued since the start, so running them needs no (slow) server list.
    known: Mutex<HashMap<i64, Rom>>,
    /// Cancel tokens by rom id.
    tokens: Mutex<HashMap<i64, CancelToken>>,
}

impl RealDownloads {
    pub(super) fn new(shared: Arc<Shared>) -> Self {
        let path = paths::sibling_data_file(&shared.paths.mapping_cache_path, "download_queue.json");
        let restored = AtomicBool::new(DownloadQueue::load(&path).is_ok_and(|q| q.pending_roms() > 0));
        Self {
            shared,
            restored,
            known: Mutex::default(),
            tokens: Mutex::default(),
        }
    }
}

/// Progress events are throttled to this interval (the final one always goes out).
const EMIT_EVERY: Duration = Duration::from_millis(100);
/// Speed is measured over a window of about this length.
const SPEED_WINDOW: Duration = Duration::from_secs(1);
/// The ini is re-read at most this often while a download runs.
const LIMIT_REREAD: Duration = Duration::from_millis(500);

/// Rate limit read live from `settings.ini`, so a Settings save changes a running download.
fn live_limit(settings_path: PathBuf) -> RateLimitSource {
    let state: Mutex<Option<(Instant, u64)>> = Mutex::new(None);
    Arc::new(move || {
        let mut st = lock(&state);
        if let Some((at, kbps)) = *st
            && at.elapsed() < LIMIT_REREAD
        {
            return kbps;
        }
        let kbps = config::load_settings(&settings_path).download_rate_limit_kbps.max(0) as u64;
        *st = Some((Instant::now(), kbps));
        kbps
    })
}

/// Bytes/s over a sliding window.
struct Speed {
    window_start: Instant,
    window_bytes: u64,
    last: f64,
}

impl Speed {
    fn new() -> Self {
        Self {
            window_start: Instant::now(),
            window_bytes: 0,
            last: 0.0,
        }
    }
    fn update(&mut self, done: u64) -> f64 {
        let elapsed = self.window_start.elapsed();
        if elapsed >= Duration::from_millis(50) {
            self.last = done.saturating_sub(self.window_bytes) as f64 / elapsed.as_secs_f64();
            if elapsed >= SPEED_WINDOW {
                self.window_start = Instant::now();
                self.window_bytes = done;
            }
        }
        self.last
    }
}

impl RealDownloads {
    fn queue_path(&self) -> PathBuf {
        paths::sibling_data_file(&self.shared.paths.mapping_cache_path, "download_queue.json")
    }

    fn snapshot(counts: QueueCounts) -> QueueSnapshot {
        QueueSnapshot {
            pending: counts.pending,
            update_queued: counts.update_queued,
        }
    }

    /// The queued games, if every one of them was enqueued since the start.
    fn known_queue(&self) -> Option<Vec<Rom>> {
        let ids = self.queued_ids();
        let known = lock(&self.known);
        ids.iter().map(|id| known.get(id).cloned()).collect()
    }

    /// The queued games from the last library list, if it has every one of them.
    fn cached_queue(&self, url: &str) -> Option<Vec<Rom>> {
        let roms = library_cache::load(&self.shared.library_cache_path(), url)?;
        self.queued_ids()
            .iter()
            .map(|id| roms.iter().find(|r| r.id == *id).cloned())
            .collect()
    }

    fn token(&self, rom_id: i64) -> CancelToken {
        lock(&self.tokens).entry(rom_id).or_default().clone()
    }

    fn queued_ids(&self) -> Vec<i64> {
        with_queue(&self.queue_path(), |q| {
            q.items()
                .iter()
                .filter_map(|i| match i {
                    QueueItem::Rom { rom_id, .. } => Some(*rom_id),
                    QueueItem::UpdateBarrier => None,
                })
                .collect()
        })
        .0
    }

    fn emit_changed(events: &EventSink, counts: QueueCounts) {
        events.emit(AppEvent::Queue(QueueEvent::Changed {
            pending: counts.pending,
            update_queued: counts.update_queued,
        }));
    }
}

impl DownloadService for RealDownloads {
    fn enqueue(&self, roms: Vec<Rom>, events: &EventSink) {
        lock(&self.known).extend(roms.iter().map(|r| (r.id, r.clone())));
        // Queued again: an earlier Cancel no longer applies.
        lock(&self.tokens).retain(|id, _| !roms.iter().any(|r| r.id == *id));
        let (_, counts) = with_queue(&self.queue_path(), |q| {
            let fresh: Vec<Rom> = roms
                .into_iter()
                .filter(|r| {
                    !q.items()
                        .iter()
                        .any(|i| matches!(i, QueueItem::Rom { rom_id, .. } if *rom_id == r.id))
                })
                .collect();
            q.push_roms(&fresh);
        });
        Self::emit_changed(events, counts);
    }
    fn enqueue_update(&self, events: &EventSink) {
        let (_, counts) = with_queue(&self.queue_path(), |q| q.push_update_barrier());
        Self::emit_changed(events, counts);
    }
    fn run_queue(&self, events: &EventSink, cancel: &CancelToken) -> DownloadSummary {
        let restored = self.restored.swap(false, Ordering::SeqCst);
        let sum = download_queue::run(
            &self.queue_path(),
            restored,
            cancel,
            &mut || {
                if let Some(roms) = self.known_queue() {
                    return Ok(roms);
                }
                let (settings, client) = self.shared.connect().map_err(|e| e.0)?;
                // A full listing takes seconds, so a restored queue starts from the last one.
                if let Some(roms) = self.cached_queue(&settings.romm_url) {
                    // Offline every item would fail and leave the queue: keep it instead.
                    client.ping().map_err(|e| svc_err(e).0)?;
                    return Ok(roms);
                }
                client.list_roms(None).map_err(|e| svc_err(e).0)
            },
            &mut |roms, settled| {
                let s = self.run_roms(roms, events, cancel, settled);
                DownloadBatchSummary {
                    downloaded: s.completed,
                    skipped: s.skipped,
                    failed: s.failed,
                    cancelled: s.cancelled,
                }
            },
            &mut |event| match event {
                QueueRunEvent::Restored { count } => events.emit(AppEvent::Queue(QueueEvent::Restored { count })),
                QueueRunEvent::Changed(counts) => Self::emit_changed(events, counts),
                QueueRunEvent::BarrierReached => events.emit(AppEvent::Queue(QueueEvent::UpdateBarrierReached)),
                QueueRunEvent::MissingOnServer { rom_id } => {
                    events.emit(AppEvent::Download(DownloadEvent::ItemFailed {
                        rom_id,
                        message: "Not found on the server any more".into(),
                    }))
                }
                QueueRunEvent::ResolveFailed(message) => {
                    events.activity(ActivityKind::Error, format!("Queue not run: {message}"))
                }
            },
        );
        DownloadSummary {
            completed: sum.downloaded,
            skipped: sum.skipped,
            failed: sum.failed,
            cancelled: sum.cancelled,
        }
    }
    fn queue_snapshot(&self) -> QueueSnapshot {
        Self::snapshot(with_queue(&self.queue_path(), |_| ()).1)
    }
    fn clear_queue(&self, events: &EventSink) {
        for id in self.queued_ids() {
            self.token(id).cancel();
        }
        let (_, counts) = with_queue(&self.queue_path(), |q| q.clear());
        Self::emit_changed(events, counts);
    }
    fn cancel_item(&self, rom_id: Option<i64>, events: &EventSink) {
        let Some(id) = rom_id.or_else(|| self.queued_ids().first().copied()) else {
            return;
        };
        self.token(id).cancel();
        let (_, counts) = with_queue(&self.queue_path(), |q| q.remove_rom(id));
        Self::emit_changed(events, counts);
    }
}

impl RealDownloads {
    /// One batch with events. `settled(rom_id)` fires when an item is settled (finished, already local or failed;
    /// not when cancelled mid-way).
    fn run_roms(
        &self,
        roms: Vec<Rom>,
        events: &EventSink,
        cancel: &CancelToken,
        mut settled: impl FnMut(i64),
    ) -> DownloadSummary {
        let total = roms.len();
        let mut sum = DownloadSummary::default();
        let mut passed_over = 0;
        events.emit(AppEvent::Download(DownloadEvent::BatchStarted { total }));

        // Setup problems fail every item with the same message; the batch still ends cleanly.
        let setup = self.shared.connect().map_err(|e| e.0).and_then(|(settings, client)| {
            Shared::check_roms_root(&settings)?;
            let cache = MappingCache::load(&self.shared.paths.mapping_cache_path).map_err(|e| e.to_string())?;
            Ok((settings, client, cache))
        });
        match setup {
            Err(message) => {
                for (i, rom) in roms.iter().enumerate() {
                    if cancel.is_cancelled() {
                        sum.cancelled = true;
                        break;
                    }
                    started(events, rom, i + 1, total);
                    sum.failed += 1;
                    events.emit(AppEvent::Download(DownloadEvent::ItemFailed {
                        rom_id: rom.id,
                        message: message.clone(),
                    }));
                }
            }
            Ok((settings, client, mut cache)) => {
                let item_token = |id| self.token(id);
                let opts = BatchOptions {
                    rate_limit_kbps: live_limit(self.shared.paths.settings_path.clone()),
                    cancel: Some(cancel),
                    item_cancel: Some(&item_token),
                };
                let mut speed = Speed::new();
                let mut last_emit: Option<Instant> = None;
                let mut on_event = |event: BatchEvent<'_>| match event {
                    BatchEvent::ItemStarted { rom, index, total } => {
                        speed = Speed::new();
                        last_emit = None;
                        started(events, rom, index, total);
                    }
                    BatchEvent::Progress { rom, done, total } => {
                        let finished = total == Some(done);
                        if !finished && last_emit.is_some_and(|t| t.elapsed() < EMIT_EVERY) {
                            return;
                        }
                        last_emit = Some(Instant::now());
                        events.emit(AppEvent::Download(DownloadEvent::Progress {
                            rom_id: rom.id,
                            done,
                            total,
                            bytes_per_sec: speed.update(done),
                        }));
                    }
                    BatchEvent::AlreadyLocal { rom, path } => {
                        events.emit(AppEvent::Download(DownloadEvent::ItemFinished { rom_id: rom.id, path }));
                        events.activity(
                            ActivityKind::DownloadDone,
                            format!("Already local: {} — mapped for save sync", rom.name),
                        );
                        settled(rom.id);
                    }
                    BatchEvent::ItemFinished { rom, path } => {
                        events.emit(AppEvent::Download(DownloadEvent::ItemFinished { rom_id: rom.id, path }));
                        events.activity(ActivityKind::DownloadDone, format!("Downloaded {}", rom.name));
                        settled(rom.id);
                    }
                    BatchEvent::ItemFailed { rom, error } => {
                        let message = failure::download(&rom.name, rom.id, error);
                        events.emit(AppEvent::Download(DownloadEvent::ItemFailed {
                            rom_id: rom.id,
                            message,
                        }));
                        settled(rom.id);
                    }
                    BatchEvent::ItemCancelled { rom } => {
                        passed_over += 1;
                        settled(rom.id);
                    }
                    BatchEvent::Cancelled => {}
                };
                match download_batch(&roms, &client, &settings, &mut cache, opts, &mut on_event) {
                    Ok(s) => {
                        sum = DownloadSummary {
                            completed: s.downloaded,
                            skipped: s.skipped,
                            failed: s.failed,
                            cancelled: s.cancelled,
                        }
                    }
                    Err(e) => events.activity(ActivityKind::Error, svc_err(e).0),
                }
            }
        }
        events.emit(AppEvent::Download(DownloadEvent::BatchFinished {
            completed: sum.completed,
            skipped: sum.skipped,
            failed: sum.failed,
            // Nothing but cancelled games reads as "Download cancelled".
            cancelled: sum.cancelled || (passed_over > 0 && sum.completed + sum.skipped + sum.failed == 0),
        }));
        sum
    }
}

fn started(events: &EventSink, rom: &Rom, index: usize, total: usize) {
    events.emit(AppEvent::Download(DownloadEvent::ItemStarted {
        rom_id: rom.id,
        name: rom.name.clone(),
        index,
        total,
    }));
}
