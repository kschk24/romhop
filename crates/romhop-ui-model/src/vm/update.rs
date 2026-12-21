//! Update banner view-model (unit update, TASK-072.12). Checklist: Python tests/test_gui_update_flow.py.
use crate::events::UpdateEvent;
use crate::services::UpdateInfo;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BannerState {
    Hidden,
    Available(UpdateInfo),
    Downloading { percent: u8 },
    ReadyToRestart,
    Failed(String),
}

#[derive(Debug)]
pub struct UpdateVm {
    state: BannerState,
    dismissed: Option<String>,
}

impl Default for UpdateVm {
    fn default() -> Self {
        Self { state: BannerState::Hidden, dismissed: None }
    }
}

impl UpdateVm {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn apply(&mut self, event: &UpdateEvent) {
        todo!("update: apply {event:?} {:?}", self.dismissed)
    }
    pub fn state(&self) -> &BannerState {
        &self.state
    }
    /// "Later": hide; the same version does not show again this session.
    pub fn dismiss(&mut self) {
        todo!("update: dismiss")
    }
    pub fn message(&self) -> String {
        todo!("update: message")
    }
}

/// Startup check runs only when `Settings.auto_update_check`.
pub fn should_check_on_start(auto_update_check: bool) -> bool {
    todo!("update: should_check_on_start {auto_update_check}")
}
