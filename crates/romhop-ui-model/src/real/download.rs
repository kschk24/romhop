use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use romhop_core::config;
use romhop_core::download::{DownloadOptions, RateLimitSource, download_rom, friendly_download_error};
use romhop_core::error::Error;
use romhop_core::mapping_cache::MappingCache;
use romhop_core::{CancelToken, Rom};

use super::{Shared, lock};
use crate::events::{ActivityKind, AppEvent, DownloadEvent, EventSink};
use crate::services::{DownloadService, DownloadSummary};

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
        Self { window_start: Instant::now(), window_bytes: 0, last: 0.0 }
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
        let mut setup = setup;
        let limit = live_limit(self.0.paths.settings_path.clone());

        for (i, rom) in roms.iter().enumerate() {
            if cancel.is_cancelled() {
                sum.cancelled = true;
                break;
            }
            events.emit(AppEvent::Download(DownloadEvent::ItemStarted {
                rom_id: rom.id,
                name: rom.name.clone(),
                index: i + 1,
                total,
            }));
            let result = match &mut setup {
                Err(msg) => Err(Err(msg.clone())),
                Ok((settings, client, cache)) => {
                    run_one(rom, settings, client, cache, &limit, events, cancel).map_err(|e| match e {
                        Error::Cancelled => Ok(()),
                        other => Err(friendly_download_error(&rom.name, rom.id, &other)),
                    })
                }
            };
            match result {
                Ok(path) => {
                    sum.completed += 1;
                    events.emit(AppEvent::Download(DownloadEvent::ItemFinished { rom_id: rom.id, path }));
                    events.activity(ActivityKind::DownloadDone, format!("Downloaded {}", rom.name));
                }
                Err(Ok(())) => {
                    sum.cancelled = true;
                    break;
                }
                Err(Err(message)) => {
                    sum.failed += 1;
                    events.emit(AppEvent::Download(DownloadEvent::ItemFailed { rom_id: rom.id, message }));
                }
            }
        }
        events.emit(AppEvent::Download(DownloadEvent::BatchFinished {
            completed: sum.completed,
            failed: sum.failed,
            cancelled: sum.cancelled,
        }));
        sum
    }
}

fn run_one(
    rom: &Rom,
    settings: &config::Settings,
    client: &romhop_core::romm_client::RommClient,
    cache: &mut MappingCache,
    limit: &RateLimitSource,
    events: &EventSink,
    cancel: &CancelToken,
) -> Result<PathBuf, Error> {
    let mut speed = Speed::new();
    let mut last_emit: Option<Instant> = None;
    let rom_id = rom.id;
    let mut progress = |done: u64, total: Option<u64>| {
        let finished = total == Some(done);
        if !finished && last_emit.is_some_and(|t| t.elapsed() < EMIT_EVERY) {
            return;
        }
        last_emit = Some(Instant::now());
        events.emit(AppEvent::Download(DownloadEvent::Progress {
            rom_id,
            done,
            total,
            bytes_per_sec: speed.update(done),
        }));
    };
    let roms_root: &Path = &settings.roms_root;
    download_rom(
        rom,
        client,
        DownloadOptions {
            roms_root,
            cache,
            overrides: &settings.platform_overrides,
            is_multi_file: None,
            on_progress: Some(&mut progress),
            cancel: Some(cancel),
            rate_limit_kbps: limit.clone(),
        },
    )
}
