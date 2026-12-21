//! Sync indicator view-model (unit gallery-sync, TASK-072.06). Checklist: Python tests/test_gui_app.py
//! sync parts, test_gui_tray.py (status colors), main_window `_sync_state_class`.
use crate::events::{SyncEvent, SyncState};

/// Coarse class driving indicator color and tray icon.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatusClass {
    Off,
    Ok,
    Busy,
    Error,
}

#[derive(Debug)]
pub struct SyncVm {
    state: SyncState,
    enabled: bool,
    last_message: Option<String>,
}

impl SyncVm {
    /// `enabled` = `Settings.sync_enabled`; state starts `Off`.
    pub fn new(enabled: bool) -> Self {
        Self { state: SyncState::Off, enabled, last_message: None }
    }
    pub fn apply(&mut self, event: &SyncEvent) {
        todo!("sync: apply {event:?} {:?}", self.last_message)
    }
    pub fn state(&self) -> SyncState {
        self.state
    }
    pub fn enabled(&self) -> bool {
        self.enabled
    }
    /// Toggle / settings change. The view starts or stops `SyncService::run` accordingly.
    pub fn set_enabled(&mut self, enabled: bool) {
        todo!("sync: set_enabled {enabled}")
    }
    /// Indicator text, e.g. "Sync: watching", "Sync: off", "Synced foo.srm", error message.
    pub fn label(&self) -> String {
        todo!("sync: label")
    }
    pub fn class(&self) -> StatusClass {
        status_class(self.state)
    }
}

/// Also used by the shell for the tray icon color.
pub fn status_class(state: SyncState) -> StatusClass {
    todo!("sync: status_class {state:?}")
}
