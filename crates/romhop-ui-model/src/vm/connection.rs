//! Connection lamp logic (TASK-072.16). Reuses `vm::sync::StatusClass` for the colors.
use std::time::Duration;

use super::sync::StatusClass;
use crate::events::ConnectionState;

/// Poll period while the window is visible.
pub const POLL_INTERVAL: Duration = Duration::from_secs(60);

/// Unknown -> Off, Checking -> Busy, Ok -> Ok, Error -> Error.
pub fn lamp_class(_state: &ConnectionState) -> StatusClass {
    todo!("lamp-vm")
}

/// Tooltip / label: host of `romm_url` plus the state ("romm.example.com: connected", last error when failed).
pub fn tooltip(_romm_url: &str, _state: &ConnectionState) -> String {
    todo!("lamp-vm")
}

/// A poll tick runs a check only while the window is visible and no check is running.
pub fn should_poll(_window_visible: bool, _state: &ConnectionState) -> bool {
    todo!("lamp-vm")
}

/// Activity-log line for a state change (`None` when the class did not change or the state is `Checking`).
pub fn activity_line(_old: &ConnectionState, _new: &ConnectionState, _host: &str) -> Option<String> {
    todo!("lamp-vm")
}
