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
        Self {
            state: BannerState::Hidden,
            dismissed: None,
        }
    }
}

impl UpdateVm {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn apply(&mut self, event: &UpdateEvent) {
        match event {
            UpdateEvent::Checking => {}
            UpdateEvent::UpToDate => self.state = BannerState::Hidden,
            UpdateEvent::Available(info) => {
                // "Later" on this version sticks for the session; a newer version shows again.
                self.state = if self.dismissed.as_deref() == Some(info.version.as_str()) {
                    BannerState::Hidden
                } else {
                    BannerState::Available(info.clone())
                };
            }
            UpdateEvent::Downloading { percent } => {
                self.state = BannerState::Downloading {
                    percent: (*percent).min(100),
                };
            }
            UpdateEvent::ReadyToRestart => self.state = BannerState::ReadyToRestart,
            UpdateEvent::Failed(msg) => self.state = BannerState::Failed(msg.clone()),
        }
    }
    pub fn state(&self) -> &BannerState {
        &self.state
    }
    /// "Later": hide; the same version does not show again this session.
    pub fn dismiss(&mut self) {
        if let BannerState::Available(info) = &self.state {
            self.dismissed = Some(info.version.clone());
        }
        self.state = BannerState::Hidden;
    }
    pub fn message(&self) -> String {
        match &self.state {
            BannerState::Hidden => String::new(),
            BannerState::Available(info) => {
                let pre = if info.prerelease { " (pre-release)" } else { "" };
                format!("v{} available{pre}", info.version)
            }
            BannerState::Downloading { percent } => format!("Downloading update… {percent}%"),
            BannerState::ReadyToRestart => "Update ready. Restart romhop to finish updating.".to_string(),
            BannerState::Failed(msg) => format!("Update failed: {msg}"),
        }
    }
}

/// Startup check runs only when `Settings.auto_update_check`.
pub fn should_check_on_start(auto_update_check: bool) -> bool {
    auto_update_check
}
