//! Pull conflict dialog view-model (unit conflict, TASK-072.07). Checklist: Python
//! pull_conflict_dialog.py + tests that use it. Both times shown in the LOCAL timezone.
use std::sync::mpsc;
use std::time::SystemTime;

use chrono::{DateTime, Local, Utc};

use crate::events::{AppEvent, DialogRequest, EventSink};
use crate::services::PullSummary;

#[derive(Debug, Clone, PartialEq)]
pub struct PullConflict {
    pub file_name: String,
    pub local_modified: SystemTime,
    /// RomM ISO-8601 `updated_at`, `None` if unknown.
    pub remote_updated: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConflictChoice {
    KeepLocal,
    UseRemote,
}

/// Dialog request travelling through `AppEvent::OpenDialog`. The pull thread blocks on the paired
/// receiver; the dialog sends exactly one choice (closing the dialog = `KeepLocal`).
#[derive(Debug)]
pub struct ConflictRequest {
    pub conflict: PullConflict,
    pub reply: mpsc::Sender<ConflictChoice>,
}

#[derive(Debug)]
pub struct ConflictVm {
    conflict: PullConflict,
}

/// One of the two saves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Device,
    Romm,
}

const LABEL_FORMAT: &str = "%Y-%m-%d %H:%M";

impl ConflictVm {
    pub fn new(conflict: PullConflict) -> Self {
        Self { conflict }
    }
    pub fn file_name(&self) -> &str {
        &self.conflict.file_name
    }
    /// e.g. "2026-12-21 14:03" in local time.
    pub fn local_label(&self) -> String {
        let utc: DateTime<Utc> = self.conflict.local_modified.into();
        utc.with_timezone(&Local).format(LABEL_FORMAT).to_string()
    }
    /// Remote time converted to local; "Time unknown" when missing or unparsable.
    pub fn remote_label(&self) -> String {
        match self.remote_time() {
            Some(dt) => dt.with_timezone(&Local).format(LABEL_FORMAT).to_string(),
            None => "Time unknown".to_string(),
        }
    }
    /// The later save; `None` when the RomM time is unknown or both are equal.
    pub fn newer(&self) -> Option<Side> {
        let remote = self.remote_time()?.with_timezone(&Utc);
        let local: DateTime<Utc> = self.conflict.local_modified.into();
        match local.cmp(&remote) {
            std::cmp::Ordering::Greater => Some(Side::Device),
            std::cmp::Ordering::Less => Some(Side::Romm),
            std::cmp::Ordering::Equal => None,
        }
    }
    fn remote_time(&self) -> Option<DateTime<chrono::FixedOffset>> {
        DateTime::parse_from_rfc3339(self.conflict.remote_updated.as_deref()?).ok()
    }
}

/// Blocking resolver for `PullService::pull`: emits `OpenDialog(Conflict)` through `events` and waits
/// for the answer (`KeepLocal` if the dialog is dropped without one).
pub fn ask_blocking(events: &EventSink, conflict: &PullConflict) -> ConflictChoice {
    let (reply, answer) = mpsc::channel();
    let request = ConflictRequest {
        conflict: conflict.clone(),
        reply,
    };
    events.emit(AppEvent::OpenDialog(DialogRequest::Conflict(request)));
    answer.recv().unwrap_or(ConflictChoice::KeepLocal)
}

/// Activity line text for a finished pull, same wording as the Python "Pull complete" box.
/// `Missing on RomM` and `Failed` appear only when non-zero.
pub fn summary_line(summary: &PullSummary) -> String {
    let mut text = format!(
        "Written: {}  Skipped: {}  Kept: {}",
        summary.written, summary.skipped, summary.kept
    );
    if summary.missing > 0 {
        text.push_str(&format!("  Missing on RomM: {}", summary.missing));
    }
    if summary.failed > 0 {
        text.push_str(&format!("  Failed: {}", summary.failed));
    }
    text
}
