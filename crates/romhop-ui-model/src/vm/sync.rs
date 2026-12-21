//! Sync indicator view-model (unit gallery-sync, TASK-072.06). Checklist: Python tests/test_gui_app.py
//! sync parts, test_gui_tray.py (status colors), main_window `_sync_state_class`.
use crate::events::{SyncEvent, SyncState};
use romhop_core::config::Settings;
use std::path::PathBuf;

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
    /// Settings the running watcher was started with; `None` until first known.
    watch_cfg: Option<WatchCfg>,
    /// `Stopped` events still owed by runs cancelled for a restart; swallowed so the new run keeps its state.
    stale_stops: u32,
}

/// The settings a watch run depends on: changing any of them needs a restart.
#[derive(Debug, Clone, PartialEq, Eq)]
struct WatchCfg {
    saves_dir: PathBuf,
    states_dir: PathBuf,
    sort_saves_by_core: bool,
    sort_states_by_core: bool,
}

impl WatchCfg {
    fn of(s: &Settings) -> Self {
        Self {
            saves_dir: s.saves_dir.clone(),
            states_dir: s.states_dir.clone(),
            sort_saves_by_core: s.sort_saves_by_core,
            sort_states_by_core: s.sort_states_by_core,
        }
    }
}

/// What the view does after a `SettingsSaved` event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsAction {
    Nothing,
    Start,
    Stop,
    /// Folder or core-sort settings changed under a running watcher.
    Restart,
}

impl SyncVm {
    /// `enabled` = `Settings.sync_enabled`; state starts `Off`.
    pub fn new(enabled: bool) -> Self {
        Self {
            state: SyncState::Off,
            enabled,
            last_message: None,
            watch_cfg: None,
            stale_stops: 0,
        }
    }
    /// Remember the settings the (about to be) started run reads; call with the loaded settings.
    pub fn track_settings(&mut self, s: &Settings) {
        self.watch_cfg = Some(WatchCfg::of(s));
    }
    /// A `SettingsSaved` arrived: true when sync is running and `saves_dir`, `states_dir` or a
    /// `sort_*_by_core` flag differ from what the run started with. The new values are remembered
    /// either way. Nothing to restart while sync is off or the old values are unknown.
    pub fn settings_need_restart(&mut self, s: &Settings) -> bool {
        let new = WatchCfg::of(s);
        let changed = self.watch_cfg.as_ref().is_some_and(|old| *old != new);
        self.watch_cfg = Some(new);
        changed && self.enabled && self.state != SyncState::Off
    }
    /// Decide the reaction to a saved `Settings`: start/stop when `sync_enabled` differs from the toggle
    /// (our own toggle save matches already), restart when watch settings changed. Always remembers the
    /// watch settings, so a later save never restarts spuriously.
    pub fn on_settings_saved(&mut self, s: &Settings) -> SettingsAction {
        let restart = self.settings_need_restart(s);
        if s.sync_enabled != self.enabled {
            if s.sync_enabled {
                SettingsAction::Start
            } else {
                SettingsAction::Stop
            }
        } else if restart {
            SettingsAction::Restart
        } else {
            SettingsAction::Nothing
        }
    }
    /// Mark that the view cancels the current run and starts a new one: the old run's final
    /// `Stopped` event is ignored and the vm goes back to `Starting` with its message cleared.
    pub fn begin_restart(&mut self) {
        if self.state != SyncState::Off {
            self.stale_stops += 1;
        }
        self.state = SyncState::Starting;
        self.last_message = None;
    }
    /// Fold one service event in. While disabled, late `State` events from a run that is
    /// winding down are ignored (only `Off`/`Error` stick), so the dot never flips back to green.
    pub fn apply(&mut self, event: &SyncEvent) {
        match event {
            SyncEvent::State(s) => {
                if self.enabled || matches!(s, SyncState::Off | SyncState::Error) {
                    // Keep the last per-file message across Watching/Pushing flips; Off clears it.
                    if *s == SyncState::Off {
                        self.last_message = None;
                    }
                    self.state = *s;
                }
            }
            SyncEvent::Pushed { file_name } => {
                self.last_message = Some(format!("Synced {file_name}"));
            }
            SyncEvent::Failed { path, message } => {
                self.last_message = Some(format!("{}: {message}", file_name(path)));
            }
            SyncEvent::Ambiguous { path, candidates } => {
                self.last_message = Some(format!(
                    "{} matches several systems ({}): set a core mapping",
                    file_name(path),
                    candidates.join(", ")
                ));
            }
            SyncEvent::Stopped { .. } if self.stale_stops > 0 => self.stale_stops -= 1,
            SyncEvent::Stopped { error: Some(e) } => {
                self.state = SyncState::Error;
                self.last_message = Some(e.clone());
            }
            SyncEvent::Stopped { error: None } => {
                self.state = SyncState::Off;
                self.last_message = None;
            }
        }
    }
    pub fn state(&self) -> SyncState {
        self.state
    }
    pub fn enabled(&self) -> bool {
        self.enabled
    }
    /// Toggle / settings change. The view starts or stops `SyncService::run` accordingly.
    /// Enabling moves to `Starting` (until the service reports `Watching`); disabling to `Off` at once.
    /// No-op when already in that mode (enabled and not `Off`, or disabled and `Off`). On startup with
    /// `sync_enabled` the view calls `set_enabled(true)` to go `Off -> Starting` and start the run.
    pub fn set_enabled(&mut self, enabled: bool) {
        let running = self.state != SyncState::Off;
        if enabled == self.enabled && enabled == running {
            return;
        }
        self.enabled = enabled;
        self.state = if enabled { SyncState::Starting } else { SyncState::Off };
        self.last_message = None;
    }
    /// Latest per-file message (`Synced foo.srm`, failure, ambiguity hint) or the loop error.
    pub fn last_message(&self) -> Option<&str> {
        self.last_message.as_deref()
    }
    /// Indicator text, e.g. "Sync: watching", "Sync: off", "Synced foo.srm", error message.
    pub fn label(&self) -> String {
        match (self.state, &self.last_message) {
            (SyncState::Error, Some(m)) => format!("Sync error: {m}"),
            (SyncState::Error, None) => "Sync: error".into(),
            (SyncState::Off, _) => "Sync: off".into(),
            (_, Some(m)) => m.clone(),
            (SyncState::Starting, None) => "Sync: starting".into(),
            (SyncState::Watching, None) => "Sync: watching".into(),
            (SyncState::Pushing, None) => "Sync: pushing".into(),
        }
    }
    /// Text of the bottom-bar toggle button; it doubles as the status ("Sync: off" / "Sync: watching" /
    /// "Sync: error" ...). Per-file messages come from [`Self::last_message`].
    pub fn toggle_label(&self) -> &'static str {
        match self.state {
            SyncState::Off => "Sync: off",
            SyncState::Starting => "Sync: starting",
            SyncState::Watching => "Sync: watching",
            SyncState::Pushing => "Sync: pushing",
            SyncState::Error => "Sync: error",
        }
    }
    /// Tray tooltip: always carries the coarse state, e.g. "romhop: watching (Synced foo.srm)".
    pub fn tooltip(&self) -> String {
        let state = match self.state {
            SyncState::Off => "sync off",
            SyncState::Starting => "starting",
            SyncState::Watching => "watching",
            SyncState::Pushing => "pushing",
            SyncState::Error => "error",
        };
        match &self.last_message {
            Some(m) => format!("romhop: {state} ({m})"),
            None => format!("romhop: {state}"),
        }
    }
    pub fn class(&self) -> StatusClass {
        status_class(self.state)
    }
}

/// Also used by the shell for the tray icon color.
/// Off -> grey, Watching -> green, Starting/Pushing -> busy, Error -> red.
pub fn status_class(state: SyncState) -> StatusClass {
    match state {
        SyncState::Off => StatusClass::Off,
        SyncState::Watching => StatusClass::Ok,
        SyncState::Starting | SyncState::Pushing => StatusClass::Busy,
        SyncState::Error => StatusClass::Error,
    }
}

fn file_name(path: &std::path::Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.display().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toggle_label_is_the_status() {
        let mut vm = SyncVm::new(false);
        assert_eq!(vm.toggle_label(), "Sync: off");
        vm.set_enabled(true);
        assert_eq!(vm.toggle_label(), "Sync: starting");
        vm.apply(&SyncEvent::State(SyncState::Watching));
        assert_eq!(vm.toggle_label(), "Sync: watching");
        vm.apply(&SyncEvent::Stopped {
            error: Some("boom".into()),
        });
        assert_eq!(vm.toggle_label(), "Sync: error");
        vm.set_enabled(false);
        assert_eq!(vm.toggle_label(), "Sync: off");
    }
}
