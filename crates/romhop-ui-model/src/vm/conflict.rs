//! Pull conflict dialog view-model (unit conflict, TASK-072.07). Checklist: Python
//! pull_conflict_dialog.py + tests that use it. Both times shown in the LOCAL timezone.
use std::sync::mpsc;
use std::time::SystemTime;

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

impl ConflictVm {
    pub fn new(conflict: PullConflict) -> Self {
        Self { conflict }
    }
    pub fn file_name(&self) -> &str {
        &self.conflict.file_name
    }
    /// e.g. "2026-12-21 14:03" in local time.
    pub fn local_label(&self) -> String {
        todo!("conflict: local_label")
    }
    /// Remote time converted to local; "unknown" when missing or unparsable.
    pub fn remote_label(&self) -> String {
        todo!("conflict: remote_label")
    }
}

/// Blocking resolver for `PullService::pull`: emits `OpenDialog(Conflict)` through `events` and waits
/// for the answer (`KeepLocal` if the dialog is dropped without one).
pub fn ask_blocking(events: &crate::events::EventSink, conflict: &PullConflict) -> ConflictChoice {
    todo!("conflict: ask_blocking {events:?} {conflict:?}")
}
