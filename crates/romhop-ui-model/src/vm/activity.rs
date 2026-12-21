//! Toasts + activity log view-model (unit activity, TASK-072.11). Checklist: Python
//! tests/test_gui_toast.py, test_gui_activity_log.py.
use std::time::{Duration, SystemTime};

use crate::events::ActivityEvent;

/// How long a toast stays visible.
pub const TOAST_TTL: Duration = Duration::from_secs(4);
/// At most this many toasts stacked; oldest dropped first.
pub const MAX_TOASTS: usize = 3;

#[derive(Debug, Default)]
pub struct ActivityVm {
    history: Vec<ActivityEvent>,
    toasts: Vec<ActivityEvent>,
}

impl ActivityVm {
    pub fn new() -> Self {
        Self::default()
    }
    /// Record in history and show as toast.
    pub fn push(&mut self, event: ActivityEvent) {
        todo!("activity: push {event:?} {:?}", (&self.history, &self.toasts))
    }
    /// Session history, newest first.
    pub fn history(&self) -> Vec<ActivityEvent> {
        todo!("activity: history")
    }
    /// Toasts still alive at `now`.
    pub fn toasts(&self, now: SystemTime) -> Vec<ActivityEvent> {
        todo!("activity: toasts {now:?}")
    }
    /// Drop expired toasts; true if any were dropped (view re-renders).
    pub fn expire(&mut self, now: SystemTime) -> bool {
        todo!("activity: expire {now:?}")
    }
    pub fn dismiss_toast(&mut self, index: usize) {
        todo!("activity: dismiss_toast {index}")
    }
}

/// Log line, e.g. "14:03:12  Synced foo.srm" (local time).
pub fn log_line(event: &ActivityEvent) -> String {
    todo!("activity: log_line {event:?}")
}
