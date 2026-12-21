use std::path::PathBuf;
use std::sync::Arc;

use romhop_core::CancelToken;
use romhop_core::http_error;
use romhop_core::mapping_cache::MappingCache;
use romhop_core::sync_watch::{self, WatchOptions, debounce_from};

use super::Shared;
use crate::events::{ActivityKind, AppEvent, EventSink, SyncEvent, SyncState};
use crate::services::SyncService;

pub struct RealSync(pub(super) Arc<Shared>);

impl SyncService for RealSync {
    fn run(&self, events: &EventSink, cancel: &CancelToken) {
        let stop = |error: Option<String>| events.emit(AppEvent::Sync(SyncEvent::Stopped { error }));
        events.emit(AppEvent::Sync(SyncState::Starting.into_event()));

        let (settings, client) = match self.0.connect() {
            Ok(c) => c,
            Err(e) => return stop(Some(e.0)),
        };
        let dirs: Vec<PathBuf> = [settings.saves_dir.clone(), settings.states_dir.clone()].to_vec();
        if !dirs.iter().any(|d| d.is_dir()) {
            return stop(Some(
                "Neither the saves nor the states folder exists. Set them in Settings.".into(),
            ));
        }
        let cache = match MappingCache::load(&self.0.paths.mapping_cache_path) {
            Ok(c) => c,
            Err(e) => return stop(Some(e.to_string())),
        };
        let opts = WatchOptions {
            debounce: debounce_from(settings.sync_delay_seconds),
            core_overrides: settings.core_overrides.clone(),
            state_path: Some(self.0.paths.data_file("sync_seen.json")),
        };
        // Reconciliation runs inside `watch_and_push` before watching; the state flips now.
        events.emit(AppEvent::Sync(SyncState::Watching.into_event()));
        let mut on_event = |event: sync_watch::SyncEvent| match event {
            sync_watch::SyncEvent::Pushed { file_name } => {
                events.activity(ActivityKind::SyncPush, format!("Synced {file_name}"));
                events.emit(AppEvent::Sync(SyncEvent::Pushed { file_name }));
            }
            sync_watch::SyncEvent::Ambiguous { path, candidates } => {
                let candidates = candidates.into_iter().map(|c| c.game_name).collect();
                events.emit(AppEvent::Sync(SyncEvent::Ambiguous { path, candidates }));
            }
            sync_watch::SyncEvent::Failed { path, message } => {
                let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                events.activity(ActivityKind::Error, format!("Sync failed for {name}: {message}"));
                events.emit(AppEvent::Sync(SyncEvent::Failed { path, message }));
            }
        };
        match sync_watch::watch_and_push(&dirs, &cache, &client, &opts, cancel, &mut on_event) {
            Ok(()) => stop(None),
            Err(e) => stop(Some(http_error::describe(&e).unwrap_or_else(|| e.to_string()))),
        }
    }
}

trait IntoEvent {
    fn into_event(self) -> SyncEvent;
}

impl IntoEvent for SyncState {
    fn into_event(self) -> SyncEvent {
        SyncEvent::State(self)
    }
}
