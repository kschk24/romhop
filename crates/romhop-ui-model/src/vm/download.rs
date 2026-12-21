//! Download bar view-model (unit download-settings, TASK-072.03). Checklist: Python
//! tests/test_gui_views.py + test_gui_workers.py download parts. Use `crate::human_size`/`human_speed`.
//!
//! Rules (ported from Python `MainWindow` progress slots and `DownloadWorker`):
//! - Progress is a fixed 0..=1000 permille scale, computed in `u128`, so 4 GiB+ roms never overflow.
//! - Unknown item size (`total` `None`/0) shows bytes so far only; the bar is "busy" (permille 0).
//! - A failed item shows "Failed: <name> — <reason>" in the download area; the batch goes on.
//! - Cancel stops the whole batch; a cancelled batch is not an error ("Cancelled").
//! - The Cancel button exists only while a batch runs; after a click it reads "Cancelling…".
//! - Persistent queue (TASK-072.26): "N queued" shows from `QueueEvent::Changed`; "Cancel all" exists while
//!   a batch runs or anything is queued and also drops the queue.
//! - "Remove (N)" counts selected roms that are downloaded (batch remove, TASK-074); hidden at 0.
use std::collections::BTreeSet;

use crate::events::{DownloadEvent, QueueEvent};
use crate::{human_size, human_speed};

/// Progress scale: 1000 = 100 %.
pub const PROGRESS_SCALE: u16 = 1000;

#[derive(Debug, Default)]
pub struct DownloadVm {
    running: bool,
    selection: usize,
    label: String,
    permille: u16,
    /// Current item: rom id, name, 1-based index, batch size.
    item: Option<(i64, String, usize, usize)>,
    cancelling: bool,
    queue_pending: usize,
    update_queued: bool,
    selected_ids: Vec<i64>,
    downloaded: BTreeSet<i64>,
}

impl DownloadVm {
    pub fn new() -> Self {
        Self::default()
    }

    fn position(&self) -> String {
        match &self.item {
            Some((_, name, index, total)) => format!("{index}/{total} {name}"),
            None => String::new(),
        }
    }

    pub fn apply(&mut self, event: &DownloadEvent) {
        match event {
            DownloadEvent::BatchStarted { .. } => {
                self.running = true;
                self.cancelling = false;
                self.item = None;
                self.permille = 0;
                self.label.clear();
            }
            DownloadEvent::ItemStarted {
                rom_id,
                name,
                index,
                total,
            } => {
                self.item = Some((*rom_id, name.clone(), *index, *total));
                // New game: busy until its first byte count arrives.
                self.permille = 0;
                self.label = self.position();
            }
            DownloadEvent::Progress {
                done,
                total,
                bytes_per_sec,
                ..
            } => {
                let rate = human_speed(*bytes_per_sec);
                match total {
                    Some(t) if *t > 0 => {
                        let p = (*done as u128 * PROGRESS_SCALE as u128 / *t as u128).min(PROGRESS_SCALE as u128);
                        self.permille = p as u16;
                        self.label = format!(
                            "{} — {} / {} · {rate}",
                            self.position(),
                            human_size(*done),
                            human_size(*t)
                        );
                    }
                    _ => {
                        self.permille = 0;
                        self.label = format!("{} — {} · {rate}", self.position(), human_size(*done));
                    }
                }
            }
            DownloadEvent::ItemFinished { rom_id, .. } => {
                self.downloaded.insert(*rom_id);
                self.permille = PROGRESS_SCALE;
            }
            DownloadEvent::ItemFailed { rom_id, message } => {
                let name = match &self.item {
                    Some((id, name, ..)) if id == rom_id => name.clone(),
                    _ => format!("rom {rom_id}"),
                };
                self.label = format!("Failed: {name} — {message}");
            }
            DownloadEvent::BatchFinished {
                completed,
                skipped,
                failed,
                cancelled,
            } => {
                self.running = false;
                self.cancelling = false;
                self.item = None;
                self.permille = 0;
                self.label = if *cancelled {
                    "Cancelled".to_string()
                } else {
                    let mut label = format!("Downloaded {completed}");
                    if *skipped > 0 {
                        label += &format!(", {skipped} already local");
                    }
                    if *failed > 0 {
                        label += &format!(", {failed} failed");
                    }
                    label
                };
            }
        }
    }

    /// Queue state from `AppEvent::Queue`.
    pub fn apply_queue(&mut self, event: &QueueEvent) {
        if let QueueEvent::Changed { pending, update_queued } = event {
            self.queue_pending = *pending;
            self.update_queued = *update_queued;
        }
    }
    /// "3 queued" / "3 queued · update" / "update queued"; empty when nothing is queued.
    pub fn queue_label(&self) -> String {
        match (self.queue_pending, self.update_queued) {
            (0, false) => String::new(),
            (0, true) => "Update queued".to_string(),
            (n, false) => format!("{n} queued"),
            (n, true) => format!("{n} queued · update"),
        }
    }
    /// Cancel all: shown while a batch runs or the queue is not empty.
    pub fn cancel_all_visible(&self) -> bool {
        self.running || self.queue_pending > 0 || self.update_queued
    }
    /// Cancel all clicked: also asks the running batch to stop. Returns whether the batch was told to cancel.
    pub fn request_cancel_all(&mut self) -> bool {
        self.queue_pending = 0;
        self.update_queued = false;
        self.request_cancel()
    }
    /// Toast text for `QueueEvent::Restored`.
    pub fn resumed_message(count: usize) -> String {
        let noun = if count == 1 { "download" } else { "downloads" };
        format!("Resumed {count} queued {noun}")
    }
    /// Library (re)loaded: which rom ids are downloaded.
    pub fn set_downloaded(&mut self, ids: impl IntoIterator<Item = i64>) {
        self.downloaded = ids.into_iter().collect();
    }
    /// Roms removed from the local library.
    pub fn mark_removed(&mut self, ids: &[i64]) {
        for id in ids {
            self.downloaded.remove(id);
        }
    }
    /// Current selection by id; also sets the selection count.
    pub fn set_selected_ids(&mut self, ids: Vec<i64>) {
        self.selection = ids.len();
        self.selected_ids = ids;
    }
    /// Selected rom ids that are downloaded (the batch Remove targets).
    pub fn removable_ids(&self) -> Vec<i64> {
        self.selected_ids
            .iter()
            .copied()
            .filter(|id| self.downloaded.contains(id))
            .collect()
    }
    pub fn remove_visible(&self) -> bool {
        !self.removable_ids().is_empty()
    }
    /// "Remove (N)".
    pub fn remove_label(&self) -> String {
        format!("Remove ({})", self.removable_ids().len())
    }

    /// Current gallery selection count (from `AppEvent::SelectionChanged`).
    pub fn set_selection(&mut self, count: usize) {
        self.selection = count;
    }
    pub fn selection(&self) -> usize {
        self.selection
    }
    pub fn is_running(&self) -> bool {
        self.running
    }
    /// Download button enabled: not running and selection > 0.
    pub fn can_start(&self) -> bool {
        !self.running && self.selection > 0
    }
    /// "Download (N)" idle, "Downloading…" while running.
    pub fn button_label(&self) -> String {
        if self.running {
            "Downloading…".to_string()
        } else {
            format!("Download ({})", self.selection)
        }
    }
    /// Current item progress 0..=1000 (permille, avoids overflow on huge roms).
    pub fn progress_permille(&self) -> u16 {
        self.permille
    }
    /// Status line, e.g. "2/5 Game — 12.0 MB / 40.0 MB · 1.2 MB/s"; after finish a summary
    /// ("Downloaded 4, 1 failed" / "Cancelled").
    pub fn status_label(&self) -> String {
        self.label.clone()
    }
    /// Cancel button shown only while a batch runs.
    pub fn cancel_visible(&self) -> bool {
        self.running
    }
    /// Cancel clicked: the view sets the batch's `CancelToken`; the button then shows "Cancelling…"
    /// and is disabled until `BatchFinished`. Returns false when there is nothing to cancel.
    pub fn request_cancel(&mut self) -> bool {
        if !self.running || self.cancelling {
            return false;
        }
        self.cancelling = true;
        true
    }
    pub fn can_cancel(&self) -> bool {
        self.running && !self.cancelling
    }
    pub fn cancel_label(&self) -> &'static str {
        if self.cancelling { "Cancelling…" } else { "Cancel" }
    }
    /// Start a batch locally, before the service's `BatchStarted` arrives, so a double click
    /// cannot start two batches. Returns false when `can_start` is false.
    pub fn begin(&mut self) -> bool {
        if !self.can_start() {
            return false;
        }
        self.running = true;
        self.cancelling = false;
        self.permille = 0;
        self.label.clear();
        true
    }
}
