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

/// A button of the banner, in display order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BannerButton {
    Update,
    QueueUpdate,
    RestartNow,
    TryAgain,
    Later,
}

impl BannerButton {
    pub fn label(self) -> &'static str {
        match self {
            Self::Update => "Update",
            Self::QueueUpdate => "Queue update",
            Self::RestartNow => "Restart now",
            Self::TryAgain => "Try again",
            Self::Later => "Later",
        }
    }
}

/// The step "Try again" repeats.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Retry {
    Check,
    Install(UpdateInfo),
}

#[derive(Debug)]
pub struct UpdateVm {
    state: BannerState,
    dismissed: Option<String>,
    /// Set from the start of an install until a check answers again.
    installing: Option<UpdateInfo>,
    downloads_running: bool,
    pending: usize,
    update_queued: bool,
    /// Update the user queued behind running downloads; installed when the barrier is reached.
    queued_info: Option<UpdateInfo>,
    /// Barrier reached with no remembered update (app restarted with a persisted barrier): the caller must
    /// re-run the check; the next `Available` is then installed straight away.
    recheck_pending: bool,
    install_when_found: bool,
    install_ready: Option<UpdateInfo>,
    /// The install was started by the queue barrier: restart as soon as it is staged.
    restart_after_install: bool,
    restart_due: bool,
    /// The running check was started from Settings: its outcome is reported, not just shown as a banner.
    manual: bool,
    manual_outcome: Option<ManualOutcome>,
}

/// Toast text for a check the user started.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ManualOutcome {
    pub is_error: bool,
    pub message: String,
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
            installing: None,
            downloads_running: false,
            pending: 0,
            update_queued: false,
            queued_info: None,
            recheck_pending: false,
            install_when_found: false,
            install_ready: None,
            restart_after_install: false,
            restart_due: false,
            manual: false,
            manual_outcome: None,
        }
    }
}

impl UpdateVm {
    pub fn new() -> Self {
        Self::default()
    }
    /// Settings "Check for updates": a "Later" on the current version no longer hides it, and the outcome is
    /// reported through [`take_manual_outcome`](Self::take_manual_outcome).
    pub fn begin_manual_check(&mut self) {
        self.manual = true;
        self.dismissed = None;
    }
    /// Toast for the finished manual check (up to date / failed); `None` while it runs or when the banner
    /// itself shows the result (update available).
    pub fn take_manual_outcome(&mut self) -> Option<ManualOutcome> {
        self.manual_outcome.take()
    }
    pub fn apply(&mut self, event: &UpdateEvent) {
        if self.manual && !matches!(event, UpdateEvent::Checking) {
            self.manual = false;
            self.manual_outcome = match event {
                UpdateEvent::UpToDate => Some(ManualOutcome {
                    is_error: false,
                    message: "romhop is up to date".into(),
                }),
                UpdateEvent::Failed(msg) => Some(ManualOutcome {
                    is_error: true,
                    message: format!("Update check failed: {msg}"),
                }),
                _ => None,
            };
        }
        match event {
            UpdateEvent::Checking => {}
            UpdateEvent::UpToDate => {
                self.installing = None;
                self.state = BannerState::Hidden;
                self.install_when_found = false;
                self.restart_after_install = false;
            }
            UpdateEvent::Available(info) => {
                self.installing = None;
                if std::mem::take(&mut self.install_when_found) {
                    self.install_ready = Some(info.clone());
                }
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
            UpdateEvent::ReadyToRestart => {
                self.state = BannerState::ReadyToRestart;
                self.restart_due = std::mem::take(&mut self.restart_after_install);
            }
            UpdateEvent::Failed(msg) => {
                self.state = BannerState::Failed(msg.clone());
                self.install_when_found = false;
            }
        }
    }
    /// True once after a barrier arrived without a remembered update: re-run the update check. The update it
    /// finds comes out of [`take_install_ready`](Self::take_install_ready).
    pub fn take_recheck(&mut self) -> bool {
        let r = std::mem::take(&mut self.recheck_pending);
        if r {
            self.install_when_found = true;
            self.restart_after_install = true;
        }
        r
    }
    /// Update found by the barrier-triggered re-check; install it now.
    pub fn take_install_ready(&mut self) -> Option<UpdateInfo> {
        self.install_ready.take()
    }
    /// True once when a barrier-triggered install is staged: restart now.
    pub fn take_restart(&mut self) -> bool {
        std::mem::take(&mut self.restart_due)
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
                let info = self.queued_info.take();
                self.recheck_pending = info.is_none();
                self.restart_after_install = info.is_some();
                info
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
    /// Hint next to "Queue update"; empty otherwise.
    pub fn hint(&self) -> &'static str {
        match self.action() {
            Some(UpdateAction::Blocked) => "Downloads are running.",
            _ => "",
        }
    }
    pub fn buttons(&self) -> Vec<BannerButton> {
        use BannerButton::{Later, QueueUpdate, RestartNow, TryAgain, Update};
        match &self.state {
            BannerState::Hidden | BannerState::Downloading { .. } => Vec::new(),
            BannerState::Available(_) => match self.action() {
                Some(UpdateAction::Blocked) => vec![QueueUpdate, Later],
                Some(UpdateAction::Queued) => vec![Later],
                _ => vec![Update, Later],
            },
            BannerState::ReadyToRestart => vec![RestartNow, Later],
            BannerState::Failed(_) => vec![TryAgain, Later],
        }
    }
    /// An install starts: the banner shows progress before the first event arrives.
    pub fn begin_install(&mut self, info: &UpdateInfo) {
        self.installing = Some(info.clone());
        self.state = BannerState::Downloading { percent: 0 };
    }
    /// What "Try again" does; `None` unless something failed.
    pub fn retry(&self) -> Option<Retry> {
        if !matches!(self.state, BannerState::Failed(_)) {
            return None;
        }
        Some(self.installing.clone().map_or(Retry::Check, Retry::Install))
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
        self.restart_after_install = false;
    }
    pub fn message(&self) -> String {
        match &self.state {
            BannerState::Hidden => String::new(),
            BannerState::Available(info) if self.action() == Some(UpdateAction::Queued) => {
                format!("v{} installs after the downloads", info.version)
            }
            BannerState::Available(info) => {
                let pre = if info.prerelease { " (pre-release)" } else { "" };
                format!("v{} available{pre}", info.version)
            }
            BannerState::Downloading { percent } => format!("Downloading update… {percent}%"),
            BannerState::ReadyToRestart => "Restart to finish the update".to_string(),
            BannerState::Failed(msg) => format!("Update failed: {msg}"),
        }
    }
}

/// Startup check runs only when `Settings.auto_update_check`.
pub fn should_check_on_start(auto_update_check: bool) -> bool {
    auto_update_check
}
