//! The download queue: the core's `DownloadManager` behind `DownloadService`. Only maps and words.
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use romhop_core::config;
use romhop_core::connect;
use romhop_core::download::RateLimitSource;
use romhop_core::download_manager::{DownloadManager, DownloadsState, EntryId, ManagerDeps, ManagerEvent, Outcome};
use romhop_core::paths;
use romhop_core::{CancelToken, Rom};

use super::{Shared, lock};
use crate::events::{AppEvent, EventSink};
use crate::services::DownloadService;
use crate::vm::download::settled_line;

pub struct RealDownloads(DownloadManager);

impl RealDownloads {
    pub(super) fn new(shared: Arc<Shared>) -> Self {
        let (login, current) = (shared.clone(), shared.clone());
        let started = Instant::now();
        Self(DownloadManager::new(ManagerDeps {
            queue_path: paths::download_queue_path(&shared.paths.mapping_cache_path),
            mapping_cache_path: shared.paths.mapping_cache_path.clone(),
            library_cache_path: shared.library_cache_path(),
            connect: Box::new(move || {
                let settings = login.settings();
                let client = connect::connect(&settings, || login.tokens.get())?;
                Ok((settings, client))
            }),
            settings: Box::new(move || current.settings()),
            rate_limit: live_limit(shared.paths.settings_path.clone()),
            clock: Arc::new(move || started.elapsed()),
        }))
    }
}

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

fn forward(events: &EventSink, event: ManagerEvent) {
    match event {
        ManagerEvent::Changed(state) => events.emit(AppEvent::Downloads(state)),
        ManagerEvent::GameSettled { rom, outcome } => {
            if !matches!(outcome, Outcome::Failed(_)) {
                events.emit(AppEvent::GameLocal { rom_id: rom.id });
            }
            let (kind, line) = settled_line(&rom, &outcome);
            events.activity(kind, line);
        }
        ManagerEvent::UpdateReached => events.emit(AppEvent::UpdateReached),
        ManagerEvent::Restored { count } => events.emit(AppEvent::DownloadsRestored { count }),
    }
}

impl DownloadService for RealDownloads {
    fn run(&self, events: &EventSink, cancel: &CancelToken) {
        let sink = events.clone();
        self.0.set_listener(Box::new(move |event| forward(&sink, event)));
        // Commands sent before this had nobody to tell.
        events.emit(AppEvent::Downloads(self.0.state()));
        self.0.run(cancel);
    }
    fn state(&self) -> Arc<DownloadsState> {
        self.0.state()
    }
    fn add(&self, roms: Vec<Rom>) {
        self.0.add(roms);
    }
    fn add_update(&self, version: Option<String>) {
        self.0.add_update(version);
    }
    fn move_before(&self, entry: EntryId, before: Option<EntryId>) {
        self.0.move_before(entry, before);
    }
    fn move_to_top(&self, entry: EntryId) {
        self.0.move_to_top(entry);
    }
    fn download_now(&self, entry: EntryId) {
        self.0.download_now(entry);
    }
    fn remove(&self, entry: EntryId) {
        self.0.remove(entry);
    }
    fn remove_waiting(&self) {
        self.0.remove_waiting();
    }
    fn cancel_current(&self, rom_id: i64) {
        self.0.cancel_current(rom_id);
    }
    fn pause(&self) {
        self.0.pause();
    }
    fn resume(&self) {
        self.0.resume();
    }
    fn retry(&self, rom_id: i64) {
        self.0.retry(rom_id);
    }
    fn clear_finished(&self) {
        self.0.clear_finished();
    }
    fn retry_problem(&self) {
        self.0.retry_problem();
    }
    fn connection_restored(&self) {
        self.0.connection_restored();
    }
    fn settings_changed(&self) {
        self.0.settings_changed();
    }
    fn accept_server(&self) {
        self.0.accept_server();
    }
    fn remove_other_server(&self) {
        self.0.remove_other_server();
    }
    fn continue_after_update(&self) {
        self.0.continue_after_update();
    }
}
