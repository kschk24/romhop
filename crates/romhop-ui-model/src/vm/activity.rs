//! Activity log view-model (unit activity, TASK-072.11). Checklist: Python
//! tests/test_gui_activity_log.py.

use chrono::{DateTime, Local};

use crate::events::ActivityEvent;

pub const TITLE: &str = "Activity";
pub const SUBTITLE: &str = "Since romhop started, newest first";
pub const EMPTY_TITLE: &str = "Nothing yet";
pub const EMPTY_TEXT: &str = "Downloads, sync and errors from this session appear here.";

#[derive(Debug, Default)]
pub struct ActivityVm {
    /// Chronological (oldest first); `history()` reverses it.
    history: Vec<ActivityEvent>,
}

impl ActivityVm {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push(&mut self, event: ActivityEvent) {
        self.history.push(event);
    }

    pub fn len(&self) -> usize {
        self.history.len()
    }

    pub fn is_empty(&self) -> bool {
        self.history.is_empty()
    }

    /// Row `ix`, newest first.
    pub fn row(&self, ix: usize) -> Option<&ActivityEvent> {
        self.history.iter().rev().nth(ix)
    }

    /// Session history, newest first.
    pub fn history(&self) -> Vec<ActivityEvent> {
        self.history.iter().rev().cloned().collect()
    }
}

/// Time column of a row, e.g. "14:03:12" (local time).
pub fn time_text(event: &ActivityEvent) -> String {
    let local: DateTime<Local> = event.timestamp.into();
    local.format("%H:%M:%S").to_string()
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
