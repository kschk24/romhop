use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use romhop_core::config;
use romhop_core::download::{BatchEvent, BatchOptions, RateLimitSource, download_batch};
use romhop_core::mapping_cache::MappingCache;
use romhop_core::{CancelToken, Rom};

use super::{Shared, lock, svc_err};
use crate::events::{ActivityKind, AppEvent, DownloadEvent, EventSink};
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

impl DownloadService for RealDownloads {
    fn enqueue(&self, _roms: Vec<Rom>, _events: &EventSink) {
        todo!("queue-service")
    }
    fn enqueue_update(&self, _events: &EventSink) {
        todo!("queue-service")
    }
    fn run_queue(&self, _events: &EventSink, _cancel: &CancelToken) -> DownloadSummary {
        todo!("queue-service")
    }
    fn queue_snapshot(&self) -> QueueSnapshot {
        todo!("queue-service")
    }
    fn clear_queue(&self, _events: &EventSink) {
        todo!("queue-service")
    }
    fn download(&self, roms: Vec<Rom>, events: &EventSink, cancel: &CancelToken) -> DownloadSummary {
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
                    }
                    BatchEvent::ItemFinished { rom, path } => {
                        events.emit(AppEvent::Download(DownloadEvent::ItemFinished { rom_id: rom.id, path }));
                        events.activity(ActivityKind::DownloadDone, format!("Downloaded {}", rom.name));
                    }
                    BatchEvent::ItemFailed { rom, message, .. } => {
                        events.emit(AppEvent::Download(DownloadEvent::ItemFailed {
                            rom_id: rom.id,
                            message,
                        }));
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
