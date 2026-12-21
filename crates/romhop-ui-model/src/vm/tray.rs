//! Tray menu entries, actions and tooltip (TASK-072.23). Text and state here; the Linux tray in
//! `romhop_gui::platform` only draws entries and calls [`action_events`] on a click.
use crate::events::{AppEvent, SyncState};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayAction {
    ShowLibrary,
    ShowSettings,
    ShowActivity,
    /// Start or stop sync, whichever is not current.
    ToggleSync,
    Quit,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrayEntry {
    pub action: TrayAction,
    pub label: String,
}

/// Tray state fed by every `AppEvent` (the shell forwards them): sync state and the running download.
#[derive(Debug, Default)]
pub struct TrayVm {
    sync: Option<SyncState>,
}

impl TrayVm {
    pub fn new() -> Self {
        Self::default()
    }
    /// Returns true when the menu or tooltip text changed (the shell then pushes both to the tray).
    pub fn on_event(&mut self, _event: &AppEvent) -> bool {
        todo!("tray-vm")
    }
    /// Menu: Library, Settings, Activity, "Start sync" / "Stop sync" by state, Quit.
    pub fn entries(&self) -> Vec<TrayEntry> {
        todo!("tray-vm")
    }
    /// Hover text: "Downloading X (2/5) 43%" while a download runs, plus sync status; idle text otherwise.
    pub fn tooltip(&self) -> String {
        todo!("tray-vm")
    }
    pub fn sync_running(&self) -> bool {
        todo!("tray-vm")
    }
}

/// Events a menu click emits: screens -> `Navigate(route)` + `ShowWindow`; `ToggleSync` ->
/// `SyncToggleRequested(!sync_running)`; `Quit` -> `Quit`.
pub fn action_events(_action: TrayAction, _sync_running: bool) -> Vec<AppEvent> {
    todo!("tray-vm")
}
