//! Toast stack view-model (spec §5.5). Checklist: Python tests/test_gui_toast.py.
use std::time::{Duration, Instant};

use crate::events::ActivityEvent;

/// How long an info toast stays visible.
pub const TOAST_TTL: Duration = Duration::from_secs(4);
/// At most this many toasts stacked.
pub const MAX_TOASTS: usize = 3;

#[derive(Debug, Default)]
pub struct ToastVm {
    /// Live toasts and when they appeared, arrival order. Error toasts never expire.
    toasts: Vec<(ActivityEvent, Instant)>,
}

impl ToastVm {
    pub fn new() -> Self {
        Self::default()
    }

    /// Show as toast. With `MAX_TOASTS` up, the oldest info toast makes room. With three unread
    /// errors, a new info toast is left to the activity log and a new error replaces the oldest.
    pub fn push(&mut self, event: ActivityEvent, now: Instant) {
        self.expire(now);
        if self.toasts.len() >= MAX_TOASTS {
            match self.toasts.iter().position(|(t, _)| !t.is_error()) {
                Some(oldest_info) => self.toasts.remove(oldest_info),
                None if event.is_error() => self.toasts.remove(0),
                None => return,
            };
        }
        self.toasts.push((event, now));
    }

    /// Toasts still alive at `now`, arrival order.
    pub fn toasts(&self, now: Instant) -> Vec<ActivityEvent> {
        self.toasts
            .iter()
            .filter(|t| alive(t, now))
            .map(|(event, _)| event.clone())
            .collect()
    }

    /// Drop expired toasts; true if any were dropped (view re-renders). After this call the
    /// stored toasts equal the live ones, so `dismiss_toast` indexes match `toasts(now)`.
    pub fn expire(&mut self, now: Instant) -> bool {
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

/// Error toasts stay until dismissed; info toasts live `TOAST_TTL` from when they appeared.
fn alive((event, since): &(ActivityEvent, Instant), now: Instant) -> bool {
    event.is_error() || now.saturating_duration_since(*since) < TOAST_TTL
}
