//! Update banner view-model (unit update, TASK-072.12). Checklist: Python tests/test_gui_update_flow.py.
use crate::events::{DownloadEvent, QueueEvent, UpdateEvent};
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
    downloads_running: bool,
    pending: usize,
    update_queued: bool,
    /// Update the user queued behind running downloads; installed when the barrier is reached.
    queued_info: Option<UpdateInfo>,
}

/// What the banner offers for an available update.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpdateAction {
    /// Idle: "Update" installs now.
    InstallNow,
    /// Downloads run: "Update" is blocked, "Queue update" adds a barrier behind them.
    Blocked,
    /// Barrier queued: nothing to click, the update starts when the downloads ahead finish.
    Queued,
}

impl Default for UpdateVm {
    fn default() -> Self {
        Self {
            state: BannerState::Hidden,
            dismissed: None,
            downloads_running: false,
            pending: 0,
            update_queued: false,
            queued_info: None,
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
    /// Track whether a download batch runs (blocks the Update click).
    pub fn apply_download(&mut self, event: &DownloadEvent) {
        match event {
            DownloadEvent::BatchStarted { .. } => self.downloads_running = true,
            DownloadEvent::BatchFinished { .. } => self.downloads_running = false,
            _ => {}
        }
    }
    /// Track the persisted queue. Returns the update to install now when the runner reached the barrier.
    pub fn apply_queue(&mut self, event: &QueueEvent) -> Option<UpdateInfo> {
        match event {
            QueueEvent::Changed { pending, update_queued } => {
                self.pending = *pending;
                self.update_queued = *update_queued;
                if !update_queued {
                    self.queued_info = None;
                }
                None
            }
            QueueEvent::Restored { .. } => None,
            QueueEvent::UpdateBarrierReached => {
                self.update_queued = false;
                self.downloads_running = false;
                self.queued_info.take()
            }
        }
    }
    /// True while a batch runs or items are queued.
    pub fn downloads_busy(&self) -> bool {
        self.downloads_running || self.pending > 0
    }
    /// Offer for the current Available update; `None` for other banner states.
    pub fn action(&self) -> Option<UpdateAction> {
        if !matches!(self.state, BannerState::Available(_)) {
            return None;
        }
        Some(if self.update_queued {
            UpdateAction::Queued
        } else if self.downloads_busy() {
            UpdateAction::Blocked
        } else {
            UpdateAction::InstallNow
        })
    }
    /// Hint text next to the blocked Update button; empty when not blocked.
    pub fn hint(&self) -> &'static str {
        match self.action() {
            Some(UpdateAction::Blocked) => "Downloads are running. Queue the update to install it when they finish.",
            Some(UpdateAction::Queued) => "Update queued: installs when the downloads ahead finish.",
            _ => "",
        }
    }
    /// "Queue update" click: remember the update for the barrier. False when queueing is not offered.
    pub fn request_queue(&mut self) -> bool {
        if self.action() != Some(UpdateAction::Blocked) {
            return false;
        }
        if let BannerState::Available(info) = &self.state {
            self.queued_info = Some(info.clone());
        }
        true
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
