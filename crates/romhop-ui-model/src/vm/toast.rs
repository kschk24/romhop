//! Toast stack view-model (spec §5.5). Checklist: Python tests/test_gui_toast.py.
use std::time::{Duration, SystemTime};

use crate::events::ActivityEvent;

/// How long an info toast stays visible.
pub const TOAST_TTL: Duration = Duration::from_secs(4);
/// At most this many toasts stacked.
pub const MAX_TOASTS: usize = 3;

#[derive(Debug, Default)]
pub struct ToastVm {
    /// Live toasts, arrival order. Error toasts never expire.
    toasts: Vec<ActivityEvent>,
}

impl ToastVm {
    pub fn new() -> Self {
        Self::default()
    }

    /// Show as toast. With `MAX_TOASTS` up, the oldest info toast makes room. With three unread
    /// errors, a new info toast is left to the activity log and a new error replaces the oldest.
    pub fn push(&mut self, event: ActivityEvent) {
        self.expire(event.timestamp);
        if self.toasts.len() >= MAX_TOASTS {
            match self.toasts.iter().position(|t| !t.is_error()) {
                Some(oldest_info) => self.toasts.remove(oldest_info),
                None if event.is_error() => self.toasts.remove(0),
                None => return,
            };
        }
        self.toasts.push(event);
    }

    /// Toasts still alive at `now`, arrival order.
    pub fn toasts(&self, now: SystemTime) -> Vec<ActivityEvent> {
        self.toasts.iter().filter(|t| alive(t, now)).cloned().collect()
    }

    /// Drop expired toasts; true if any were dropped (view re-renders). After this call the
    /// stored toasts equal the live ones, so `dismiss_toast` indexes match `toasts(now)`.
    pub fn expire(&mut self, now: SystemTime) -> bool {
        let before = self.toasts.len();
        self.toasts.retain(|t| alive(t, now));
        self.toasts.len() != before
    }

    /// Close the toast at `index` (position in the live list). Out of range: no-op.
    pub fn dismiss_toast(&mut self, index: usize) {
        if index < self.toasts.len() {
            self.toasts.remove(index);
        }
    }
}

/// Error toasts stay until dismissed; info toasts live `TOAST_TTL` from their timestamp.
fn alive(event: &ActivityEvent, now: SystemTime) -> bool {
    if event.is_error() {
        return true;
    }
    match now.duration_since(event.timestamp) {
        Ok(age) => age < TOAST_TTL,
        Err(_) => true, // timestamp in the future: not expired yet
    }
}
