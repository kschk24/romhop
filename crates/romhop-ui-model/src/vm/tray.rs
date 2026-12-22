//! Tray menu entries, actions and tooltip (TASK-072.23). Text and state here; the Linux tray in
//! `romhop_gui::platform` only draws entries and calls [`action_events`] on a click.
use crate::events::{AppEvent, DownloadEvent, QueueEvent, Route, SyncEvent, SyncState};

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

/// Download shown in the tooltip: `index`/`total` are the batch position, `percent` the current item.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Running {
    name: String,
    index: usize,
    total: usize,
    percent: Option<u8>,
}

/// Tray state fed by every `AppEvent` (the shell forwards them): sync state and the running download.
#[derive(Debug, Default)]
pub struct TrayVm {
    sync: Option<SyncState>,
    download: Option<Running>,
    /// Games in the queue, the running one included.
    pending: usize,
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
            AppEvent::Queue(QueueEvent::Changed { pending, .. }) => self.pending = *pending,
            AppEvent::Download(DownloadEvent::ItemStarted { name, index, total, .. }) => {
                self.download = Some(Running {
                    name: name.clone(),
                    index: *index,
                    total: *total,
                    percent: None,
                });
            }
            AppEvent::Download(DownloadEvent::Progress { done, total, .. }) => {
                if let (Some(run), Some(total)) = (self.download.as_mut(), total)
                    && *total > 0
                {
                    run.percent = Some((u128::from(*done) * 100 / u128::from(*total)).min(100) as u8);
                }
            }
            AppEvent::Download(DownloadEvent::BatchFinished { .. }) => self.download = None,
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
    /// Hover text: "Downloading X 43% · 4 left" while a download runs, plus sync status; idle text otherwise.
    pub fn tooltip(&self) -> String {
        let sync = match self.sync.unwrap_or(SyncState::Off) {
            SyncState::Off => "sync off",
            SyncState::Starting => "sync starting",
            SyncState::Watching => "sync watching",
            SyncState::Pushing => "sync pushing",
            SyncState::Error => "sync error",
        };
        match &self.download {
            Some(run) => {
                let pct = run.percent.map(|p| format!(" {p}%")).unwrap_or_default();
                let left = match (run.total + 1).saturating_sub(run.index).max(self.pending) {
                    0 | 1 => String::new(),
                    n => format!(" \u{b7} {n} left"),
                };
                format!("romhop: Downloading {}{pct}{left} - {sync}", run.name)
            }
            None => format!("romhop: idle - {sync}"),
        }
    }
    pub fn sync_running(&self) -> bool {
        matches!(
            self.sync,
            Some(SyncState::Starting | SyncState::Watching | SyncState::Pushing)
        )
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
