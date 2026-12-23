//! Pull conflict dialog view-model.
//! Both times are shown in the local timezone.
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

/// Activity line text for a finished pull. Zero counts are left out.
pub fn summary_line(summary: &PullSummary) -> String {
    let written = match summary.written {
        0 => None,
        1 => Some("1 savegame downloaded".to_string()),
        n => Some(format!("{n} savegames downloaded")),
    };
    let count = |n: usize, what: &str| (n > 0).then(|| format!("{n} {what}"));
    let parts: Vec<String> = [
        written,
        count(summary.skipped, "already up to date"),
        count(summary.kept, "kept from this device"),
        count(summary.missing, "missing on RomM"),
        count(summary.failed, "failed"),
    ]
    .into_iter()
    .flatten()
    .collect();
    if parts.is_empty() {
        "No savegames to pull".into()
    } else {
        parts.join(", ")
    }
}
