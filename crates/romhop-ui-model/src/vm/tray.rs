//! Tray menu entries, actions and tooltip. Text and state here; the Linux tray in
//! `romhop_gui::platform` only draws entries and calls [`action_events`] on a click.
use romhop_core::download_manager::{DownloadsState, Halt, Phase};

use super::download::switching_to;
use crate::events::{AppEvent, Route, SyncEvent, SyncState};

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

/// Tray state fed by every `AppEvent` (the shell forwards them): sync state and the download queue.
#[derive(Debug, Default)]
pub struct TrayVm {
    sync: Option<SyncState>,
    /// The download part of the tooltip.
    download: Option<String>,
}

impl TrayVm {
    pub fn new() -> Self {
        Self::default()
    }
    /// Returns true when the menu or tooltip text changed (the shell then pushes both to the tray).
    pub fn on_event(&mut self, event: &AppEvent) -> bool {
        let before = (self.sync_running(), self.tooltip());
        match event {
            AppEvent::Sync(SyncEvent::State(s)) => self.sync = Some(*s),
            AppEvent::Downloads(state) => self.download = download_text(state),
            _ => {}
        }
        before != (self.sync_running(), self.tooltip())
    }
    pub fn sync_state(&self) -> Option<SyncState> {
        self.sync
    }
    /// Adopt the sync state the sync indicator holds (its vm sees `Stopped`, restarts and toggles that
    /// `SyncEvent::State` alone misses). Returns true when the state changed.
    pub fn set_sync_state(&mut self, state: SyncState) -> bool {
        let changed = self.sync != Some(state);
        self.sync = Some(state);
        changed
    }
    /// Menu: Library, Settings, Activity, "Start sync" / "Stop sync" by state, Quit.
    pub fn entries(&self) -> Vec<TrayEntry> {
        let entry = |action, label: &str| TrayEntry {
            action,
            label: label.to_string(),
        };
        vec![
            entry(TrayAction::ShowLibrary, "Library"),
            entry(TrayAction::ShowSettings, "Settings"),
            entry(TrayAction::ShowActivity, "Activity"),
            entry(
                TrayAction::ToggleSync,
                if self.sync_running() { "Stop sync" } else { "Start sync" },
            ),
            entry(TrayAction::Quit, "Quit"),
        ]
    }
    /// Hover text. "Downloading X 43% · 4 left" while a download runs. "Paused · 4 left" while the queue is
    /// paused ("Downloads stopped · 4 left" after a problem). The sync
    /// status follows; without a download the first part is "idle".
    pub fn tooltip(&self) -> String {
        let sync = match self.sync.unwrap_or(SyncState::Off) {
            SyncState::Off => "sync off",
            SyncState::Starting => "sync starting",
            SyncState::Watching => "sync watching",
            SyncState::Pushing => "sync pushing",
            SyncState::Error => "sync error",
        };
        let download = self.download.as_deref().unwrap_or("idle");
        format!("romhop: {download} - {sync}")
    }
    pub fn sync_running(&self) -> bool {
        matches!(
            self.sync,
            Some(SyncState::Starting | SyncState::Watching | SyncState::Pushing)
        )
    }
}

fn download_text(state: &DownloadsState) -> Option<String> {
    let games = state.remaining.games;
    let paused = state.halt == Halt::Paused;
    let halted = match state.halt {
        Halt::Paused => Some("Paused"),
        Halt::Problem(_) => Some("Downloads stopped"),
        _ => None,
    };
    let chosen = switching_to(state);
    match &state.current {
        Some(current) if !(paused && current.phase == Phase::Pausing) => {
            let percent = current
                .total
                .filter(|t| *t > 0 && current.phase != Phase::Connecting && chosen.is_none())
                .map(|t| format!(" {}%", (u128::from(current.done) * 100 / u128::from(t)).min(100)))
                .unwrap_or_default();
            let left = match games {
                0 | 1 => String::new(),
                n => format!(" \u{b7} {n} left"),
            };
            let name = &chosen.unwrap_or(&current.game).rom.name;
            Some(format!("Downloading {name}{percent}{left}"))
        }
        _ => halted.map(|word| match games {
            0 => word.into(),
            n => format!("{word} \u{b7} {n} left"),
        }),
    }
}

/// Events a menu click emits: screens -> `Navigate(route)` + `ShowWindow`; `ToggleSync` ->
/// `SyncToggleRequested(!sync_running)`; `Quit` -> `Quit`.
pub fn action_events(action: TrayAction, sync_running: bool) -> Vec<AppEvent> {
    let screen = |route| vec![AppEvent::Navigate(route), AppEvent::ShowWindow];
    match action {
        TrayAction::ShowLibrary => screen(Route::Library),
        TrayAction::ShowSettings => screen(Route::Settings),
        TrayAction::ShowActivity => screen(Route::ActivityLog),
        TrayAction::ToggleSync => vec![AppEvent::SyncToggleRequested(!sync_running)],
        TrayAction::Quit => vec![AppEvent::Quit],
    }
}
