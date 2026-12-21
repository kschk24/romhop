use std::sync::Arc;

use romhop_core::CancelToken;
use romhop_core::http_error;
use romhop_core::sync_watch;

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
        let mut no_dirs = false;
        let mut on_event = |event: sync_watch::SyncEvent| match event {
            sync_watch::SyncEvent::Started { watching } if watching.is_empty() => {
                no_dirs = true;
                stop(Some(
                    "Neither the saves nor the states folder exists. Set them in Settings.".into(),
                ));
            }
            // Reconciliation runs inside the watch before it listens; the state flips now.
            sync_watch::SyncEvent::Started { .. } => events.emit(AppEvent::Sync(SyncState::Watching.into_event())),
            sync_watch::SyncEvent::Pushed { file_name } => {
                events.activity(ActivityKind::SyncPush, format!("Synced {file_name}"));
                events.emit(AppEvent::Sync(SyncEvent::Pushed { file_name }));
            }
            sync_watch::SyncEvent::Ambiguous { path, candidates } => {
                let candidates = candidates.into_iter().map(|c| c.game_name).collect();
                events.emit(AppEvent::Sync(SyncEvent::Ambiguous { path, candidates }));
            }
            sync_watch::SyncEvent::Failed { path, message } => {
                let name = path
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default();
                events.activity(ActivityKind::Error, format!("Sync failed for {name}: {message}"));
                events.emit(AppEvent::Sync(SyncEvent::Failed { path, message }));
            }
        };
        let result = sync_watch::watch_saves(
            &settings,
            &client,
            &self.0.paths.mapping_cache_path,
            cancel,
            &mut on_event,
        );
        match result {
            _ if no_dirs => {}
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
