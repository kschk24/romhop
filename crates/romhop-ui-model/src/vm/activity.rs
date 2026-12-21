//! Toasts + activity log view-model (unit activity, TASK-072.11). Checklist: Python
//! tests/test_gui_toast.py, test_gui_activity_log.py.
use std::time::{Duration, SystemTime};

use chrono::{DateTime, Local};

use crate::events::ActivityEvent;

/// How long a toast stays visible.
pub const TOAST_TTL: Duration = Duration::from_secs(4);
/// At most this many toasts stacked; oldest dropped first.
pub const MAX_TOASTS: usize = 3;

#[derive(Debug, Default)]
pub struct ActivityVm {
    /// Chronological (oldest first); `history()` reverses it.
    history: Vec<ActivityEvent>,
    /// Live toasts, arrival order. Error toasts never expire.
    toasts: Vec<ActivityEvent>,
}

impl ActivityVm {
    pub fn new() -> Self {
        Self::default()
    }

    /// Record in history and show as toast. Over `MAX_TOASTS`, the oldest toast is dropped.
    pub fn push(&mut self, event: ActivityEvent) {
        self.history.push(event.clone());
        self.toasts.push(event);
        if self.toasts.len() > MAX_TOASTS {
            let extra = self.toasts.len() - MAX_TOASTS;
            self.toasts.drain(..extra);
        }
    }

    /// Session history, newest first.
    pub fn history(&self) -> Vec<ActivityEvent> {
        self.history.iter().rev().cloned().collect()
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

/// Log line, e.g. "14:03:12  Synced foo.srm" (local time).
pub fn log_line(event: &ActivityEvent) -> String {
    let local: DateTime<Local> = event.timestamp.into();
    format!("{}  {}", local.format("%H:%M:%S"), event.message)
}

/// Host (and port) of a RomM URL for log lines: scheme, userinfo, path, query and fragment are
/// dropped, so a token embedded in the URL can never reach the log. `None` when nothing is left.
pub fn url_host(url: &str) -> Option<String> {
    let rest = url.trim();
    let rest = rest.split_once("://").map_or(rest, |(_, r)| r);
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    let host = authority.rsplit('@').next().unwrap_or("");
    (!host.is_empty()).then(|| host.to_string())
}

/// Activity line after the setup wizard finished.
pub fn connected_line(url: &str) -> String {
    match url_host(url) {
        Some(host) => format!("Connected to {host}"),
        None => "Connected to RomM".into(),
    }
}

/// Activity line after the sync toggle changed.
pub fn sync_toggle_line(enabled: bool) -> &'static str {
    if enabled { "Sync turned on" } else { "Sync turned off" }
}

#[cfg(test)]
mod line_tests {
    use super::*;

    #[test]
    fn host_strips_scheme_path_and_credentials() {
        assert_eq!(
            url_host("https://romm.example.com/").as_deref(),
            Some("romm.example.com")
        );
        assert_eq!(
            url_host("http://192.168.1.5:8080/api?x=1").as_deref(),
            Some("192.168.1.5:8080")
        );
        assert_eq!(
            url_host("https://user:s3cret@romm.lan/path").as_deref(),
            Some("romm.lan")
        );
        assert_eq!(url_host("romm.lan").as_deref(), Some("romm.lan"));
        assert_eq!(url_host("  "), None);
    }

    #[test]
    fn lines() {
        assert_eq!(connected_line("https://romm.lan/"), "Connected to romm.lan");
        assert_eq!(connected_line(""), "Connected to RomM");
        assert!(!connected_line("https://u:tok@romm.lan").contains("tok"));
        assert_eq!(sync_toggle_line(true), "Sync turned on");
        assert_eq!(sync_toggle_line(false), "Sync turned off");
    }
}
