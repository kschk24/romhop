use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use romhop_core::config;
use romhop_core::download::{BatchEvent, BatchOptions, RateLimitSource, download_batch};
use romhop_core::download_queue::{DownloadQueue, QueueItem};
use romhop_core::mapping_cache::MappingCache;
use romhop_core::paths;
use romhop_core::{CancelToken, Rom};

use super::{Shared, lock, svc_err};
use crate::events::{ActivityKind, AppEvent, DownloadEvent, EventSink, QueueEvent};
use crate::services::{DownloadService, DownloadSummary, QueueSnapshot};

pub struct RealDownloads(pub(super) Arc<Shared>);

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

/// Drop the front item when it is this rom (items settle in FIFO order).
fn pop_rom(q: &mut DownloadQueue, id: i64) {
    if matches!(q.items().first(), Some(QueueItem::Rom { rom_id, .. }) if *rom_id == id) {
        q.pop_front();
    }
}

/// Serializes queue file access (the runner and `enqueue` run on different threads) and remembers which
/// queue files each service instance (= app run; tests build several) already touched, so only a queue inherited from a previous run counts as "restored".
static QUEUES: Mutex<Option<HashSet<(PathBuf, usize)>>> = Mutex::new(None);

impl RealDownloads {
    /// Identity of this service instance.
    fn owner(&self) -> usize {
        Arc::as_ptr(&self.0) as usize
    }

    fn queue_path(&self) -> PathBuf {
        paths::sibling_data_file(&self.0.paths.mapping_cache_path, "download_queue.json")
    }

    /// Load, mutate and save the queue under the process-wide lock. Returns what `f` returns plus the new snapshot.
    fn with_queue<T>(&self, f: impl FnOnce(&mut DownloadQueue) -> T) -> (T, QueueSnapshot) {
        let path = self.queue_path();
        let mut guard = lock(&QUEUES);
        guard
            .get_or_insert_with(HashSet::new)
            .insert((path.clone(), self.owner()));
        let mut q = DownloadQueue::load(&path).unwrap_or_else(|_| DownloadQueue::load(Path::new("")).expect("empty"));
        q.path = path;
        let out = f(&mut q);
        // A failed save only costs persistence; the in-memory run carries on.
        let _ = q.save();
        let snap = QueueSnapshot {
            pending: q.pending_roms(),
            update_queued: q.has_barrier(),
        };
        (out, snap)
    }

    fn emit_changed(events: &EventSink, snap: QueueSnapshot) {
        events.emit(AppEvent::Queue(QueueEvent::Changed {
            pending: snap.pending,
            update_queued: snap.update_queued,
        }));
    }

    /// First `run_queue` of this service instance on a queue file that already existed on disk.
    fn inherited(&self) -> bool {
        let path = self.queue_path();
        let mut guard = lock(&QUEUES);
        guard.get_or_insert_with(HashSet::new).insert((path, self.owner()))
    }
}

impl DownloadService for RealDownloads {
    fn enqueue(&self, roms: Vec<Rom>, events: &EventSink) {
        let (_, snap) = self.with_queue(|q| {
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
        Self::emit_changed(events, snap);
    }
    fn enqueue_update(&self, events: &EventSink) {
        let (_, snap) = self.with_queue(|q| q.push_update_barrier());
        Self::emit_changed(events, snap);
    }
    fn run_queue(&self, events: &EventSink, cancel: &CancelToken) -> DownloadSummary {
        let mut total = DownloadSummary::default();
        if self.inherited() {
            let n = self.queue_snapshot().pending;
            if n > 0 {
                events.emit(AppEvent::Queue(QueueEvent::Restored { count: n }));
            }
        }
        loop {
            if cancel.is_cancelled() {
                total.cancelled = true;
                return total;
            }
            // Leading roms up to the first barrier; the barrier itself when it is at the front.
            let ((segment, barrier_next), _) = self.with_queue(|q| {
                let mut segment = Vec::new();
                for item in q.items() {
                    match item {
                        QueueItem::Rom { rom_id, .. } => segment.push(*rom_id),
                        QueueItem::UpdateBarrier => break,
                    }
                }
                (segment, q.has_barrier())
            });
            if segment.is_empty() {
                if barrier_next {
                    let (_, snap) = self.with_queue(|q| q.pop_front());
                    Self::emit_changed(events, snap);
                    events.emit(AppEvent::Queue(QueueEvent::UpdateBarrierReached));
                }
                return total;
            }
            // Resolve ids to full roms. Failure keeps the queue so a later run can retry.
            let listed = self
                .0
                .connect()
                .map_err(|e| e.0)
                .and_then(|(_, client)| client.list_roms(None).map_err(|e| svc_err(e).0));
            let listed = match listed {
                Ok(l) => l,
                Err(message) => {
                    events.activity(ActivityKind::Error, format!("Queue not run: {message}"));
                    return total;
                }
            };
            let mut roms = Vec::new();
            for id in &segment {
                match listed.iter().find(|r| r.id == *id) {
                    Some(r) => roms.push(r.clone()),
                    None => {
                        // Gone from the server: drop it, count it failed.
                        let (_, snap) = self.with_queue(|q| pop_rom(q, *id));
                        Self::emit_changed(events, snap);
                        events.emit(AppEvent::Download(DownloadEvent::ItemFailed {
                            rom_id: *id,
                            message: "Not found on the server any more".into(),
                        }));
                        total.failed += 1;
                    }
                }
            }
            if roms.is_empty() {
                continue;
            }
            let sum = self.run_roms(roms, events, cancel, |id| {
                let (_, snap) = self.with_queue(|q| pop_rom(q, id));
                Self::emit_changed(events, snap);
            });
            total.completed += sum.completed;
            total.skipped += sum.skipped;
            total.failed += sum.failed;
            if sum.cancelled {
                total.cancelled = true;
                return total;
            }
        }
    }
    fn queue_snapshot(&self) -> QueueSnapshot {
        self.with_queue(|_| ()).1
    }
    fn clear_queue(&self, events: &EventSink) {
        let (_, snap) = self.with_queue(|q| q.clear());
        Self::emit_changed(events, snap);
    }
    fn download(&self, roms: Vec<Rom>, events: &EventSink, cancel: &CancelToken) -> DownloadSummary {
        self.run_roms(roms, events, cancel, |_| {})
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
        events.emit(AppEvent::Download(DownloadEvent::BatchStarted { total }));

        // Setup problems fail every item with the same message; the batch still ends cleanly.
        let setup = self.0.connect().map_err(|e| e.0).and_then(|(settings, client)| {
            Shared::check_roms_root(&settings)?;
            let cache = MappingCache::load(&self.0.paths.mapping_cache_path).map_err(|e| e.to_string())?;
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
                let opts = BatchOptions {
                    rate_limit_kbps: live_limit(self.0.paths.settings_path.clone()),
                    cancel: Some(cancel),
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
                    BatchEvent::ItemFailed { rom, message, .. } => {
                        events.emit(AppEvent::Download(DownloadEvent::ItemFailed {
                            rom_id: rom.id,
                            message,
                        }));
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
            cancelled: sum.cancelled,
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
