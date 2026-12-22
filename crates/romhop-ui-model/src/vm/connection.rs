//! Connection lamp logic (TASK-072.16). Reuses `vm::sync::StatusClass` for the colors.
use std::time::Duration;

use super::activity::url_host;
use super::sync::StatusClass;
use crate::events::ConnectionState;

/// Poll period while the window is visible.
pub const POLL_INTERVAL: Duration = Duration::from_secs(60);

/// Unknown -> Off, Checking -> Busy, Ok -> Ok, Error -> Error.
pub fn lamp_class(state: &ConnectionState) -> StatusClass {
    match state {
        ConnectionState::Unknown => StatusClass::Off,
        ConnectionState::Checking => StatusClass::Busy,
        ConnectionState::Ok => StatusClass::Ok,
        ConnectionState::Error(_) => StatusClass::Error,
    }
}

/// Footer text next to the lamp.
pub fn label(state: &ConnectionState) -> &'static str {
    match state {
        ConnectionState::Unknown => "RomM not checked",
        ConnectionState::Checking => "Checking RomM\u{2026}",
        ConnectionState::Ok => "RomM connected",
        ConnectionState::Error(_) => "RomM error",
    }
}

/// Tooltip / label: host of `romm_url` plus the state ("romm.example.com: connected", last error when failed).
pub fn tooltip(romm_url: &str, state: &ConnectionState) -> String {
    let host = url_host(romm_url).unwrap_or_else(|| "RomM".into());
    match state {
        ConnectionState::Unknown => format!("{host}: not checked yet"),
        ConnectionState::Checking => format!("{host}: checking..."),
        ConnectionState::Ok => format!("{host}: connected"),
        ConnectionState::Error(e) => format!("{host}: {e}"),
    }
}

/// A poll tick runs a check only while the window is visible and no check is running.
pub fn should_poll(window_visible: bool, state: &ConnectionState) -> bool {
    window_visible && *state != ConnectionState::Checking
}

/// Window visibility as the shell reports it (`AppEvent::WindowVisible`): polling pauses while the window is
/// hidden in the tray and one check runs when it comes back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PollGate {
    visible: bool,
}

impl PollGate {
    /// `visible`: whether the window is shown at startup (`false` for `--tray`).
    pub fn new(visible: bool) -> Self {
        Self { visible }
    }
    pub fn visible(&self) -> bool {
        self.visible
    }
    /// Returns true when the window just became visible: the caller re-checks once.
    pub fn set_visible(&mut self, visible: bool) -> bool {
        let shown = visible && !self.visible;
        self.visible = visible;
        shown
    }
    /// Periodic poll step: check now?
    pub fn poll_due(&self, state: &ConnectionState) -> bool {
        should_poll(self.visible, state)
    }
}

/// Activity-log line for a state change (`None` when the class did not change or the state is `Checking`).
pub fn activity_line(old: &ConnectionState, new: &ConnectionState, host: &str) -> Option<String> {
    if lamp_class(old) == lamp_class(new) {
        return None;
    }
    match new {
        ConnectionState::Checking => None,
        ConnectionState::Unknown => None,
        ConnectionState::Ok => Some(format!("Connected to {host}")),
        ConnectionState::Error(e) => Some(format!("Connection to {host} failed: {e}")),
    }
}

#[cfg(test)]
mod credential_tests {
    use super::*;

    #[test]
    fn tooltip_never_shows_url_credentials() {
        let text = tooltip("https://user:s3cret@romm.lan/path", &ConnectionState::Ok);
        assert_eq!(text, "romm.lan: connected");
    }
}
