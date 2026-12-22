//! Footer download area (spec §8). Use `crate::human_size`/`human_speed`.
//!
//! - While a batch runs: position, bytes, speed and the queue behind it, over a bar. Unknown item size
//!   (`total` `None`/0) shows bytes so far and no fraction.
//! - A failed item becomes a line for the activity log; the batch goes on, and the failures are counted
//!   in the result at the end, so a later game cannot hide them.
//! - The result goes away when the selection changes or a new batch starts.
//! - Cancel stops the whole batch; "Cancel all" (TASK-072.26) also drops the queue. A queued update
//!   shows in the banner, not here.
//! - "Remove (N)" counts selected roms that are downloaded (TASK-074); hidden at 0.
use std::collections::BTreeSet;

use super::upload::sizes;
use crate::events::{DownloadEvent, QueueEvent};
use crate::{human_size, human_speed};

/// Width of one character of the 12 px footer text (JetBrains Mono).
const CHAR_W: f32 = 7.2;

/// Characters that fit on the line above the bar, in a footer `content_w` wide. What stands beside it
/// is the lamp and sync button (glyph only and "Sync" when `compact`), Cancel and maybe "Cancel all".
pub fn row_chars(content_w: f32, compact: bool, cancelling: bool, cancel_all: bool) -> usize {
    let status = if compact { 96. } else { 282. };
    let cancel = if cancelling { 110. } else { 72. };
    let all = if cancel_all { 108. } else { 0. };
    ((content_w - status - cancel - all - 28.) / CHAR_W).max(0.) as usize
}

/// What the last batch left behind.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outcome {
    pub text: String,
    /// Some games failed: shown as an error, with "Details".
    pub failed: bool,
}

#[derive(Debug, Default)]
pub struct DownloadVm {
    running: bool,
    /// Current item: rom id, name, 1-based index, batch size.
    item: Option<(i64, String, usize, usize)>,
    /// Current item: bytes done, size if known, bytes per second.
    bytes: Option<(u64, Option<u64>, f64)>,
    result: Option<Outcome>,
    cancelling: bool,
    queue_pending: usize,
    /// Items of the running batch not yet finished, the current one included.
    batch_left: usize,
    update_queued: bool,
    selected_ids: Vec<i64>,
    downloaded: BTreeSet<i64>,
}

impl DownloadVm {
    pub fn new() -> Self {
        Self::default()
    }

    /// Folds one event in. A failed item returns the line for the activity log.
    pub fn apply(&mut self, event: &DownloadEvent) -> Option<String> {
        match event {
            DownloadEvent::BatchStarted { total } => {
                self.batch_left = *total;
                self.running = true;
                self.cancelling = false;
                self.item = None;
                self.bytes = None;
                self.result = None;
            }
            DownloadEvent::ItemStarted {
                rom_id,
                name,
                index,
                total,
            } => {
                // The next game: Cancel applies to it anew.
                self.cancelling = false;
                self.batch_left = (*total + 1).saturating_sub(*index);
                self.item = Some((*rom_id, name.clone(), *index, *total));
                self.bytes = None;
            }
            DownloadEvent::Progress {
                done,
                total,
                bytes_per_sec,
                ..
            } => self.bytes = Some((*done, total.filter(|t| *t > 0), *bytes_per_sec)),
            DownloadEvent::ItemFinished { rom_id, .. } => {
                self.downloaded.insert(*rom_id);
            }
            DownloadEvent::ItemFailed { rom_id, message } => {
                let name = match &self.item {
                    Some((id, name, ..)) if id == rom_id => name.clone(),
                    _ => format!("rom {rom_id}"),
                };
                return Some(format!("Download of {name} failed: {message}"));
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
                self.bytes = None;
                let mut text = if *cancelled {
                    "Download cancelled".to_string()
                } else if *failed > 0 {
                    format!("{failed} failed, {completed} downloaded")
                } else {
                    format!("{completed} downloaded")
                };
                if *skipped > 0 && !*cancelled {
                    text += &format!(", {skipped} already local");
                }
                self.result = Some(Outcome {
                    text,
                    failed: *failed > 0 && !*cancelled,
                });
            }
        }
        None
    }

    /// Queue state from `AppEvent::Queue`.
    pub fn apply_queue(&mut self, event: &QueueEvent) {
        if let QueueEvent::Changed { pending, update_queued } = event {
            self.queue_pending = *pending;
            self.update_queued = *update_queued;
        }
    }

    /// "2/5 Frog Quest".
    pub fn running_label(&self) -> String {
        match &self.item {
            Some((_, name, index, total)) => format!("{index}/{total} {name}"),
            None => "Starting download\u{2026}".into(),
        }
    }

    /// The numbers right of the label, shortened so that both fit into `max_chars`: the queue goes
    /// first, then the speed, then everything but the percentage. The view cuts the name after that.
    pub fn numbers(&self, max_chars: usize) -> String {
        let room = max_chars.saturating_sub(self.running_label().chars().count() + 2);
        let fits = |s: &String| s.chars().count() <= room;
        let waiting = self.waiting();
        let queued = (waiting > 0).then(|| format!("{waiting} queued"));
        let Some((done, total, rate)) = self.bytes else {
            return queued.filter(fits).unwrap_or_default();
        };
        let amounts = match total {
            Some(total) => sizes(done, total),
            None => human_size(done),
        };
        let with_speed = format!("{amounts} \u{b7} {}", human_speed(rate));
        let full = queued.map(|q| format!("{with_speed} \u{b7} {q}"));
        if let Some(s) = full.into_iter().chain([with_speed, amounts.clone()]).find(fits) {
            return s;
        }
        match total {
            Some(total) => format!("{}%", u128::from(done) * 100 / u128::from(total)),
            None => amounts,
        }
    }

    /// 0..=1 of the current game; `None` when its size is unknown.
    pub fn fraction(&self) -> Option<f32> {
        match self.bytes {
            None => Some(0.),
            Some((done, total, _)) => total.map(|t| (done as f64 / t as f64).min(1.) as f32),
        }
    }

    /// The last batch's result, until the selection changes or a new batch starts.
    pub fn result(&self) -> Option<Outcome> {
        self.result.clone()
    }

    /// Queued games the running batch does not already cover (all of them while idle).
    fn waiting(&self) -> usize {
        self.queue_pending
            .saturating_sub(if self.running { self.batch_left } else { 0 })
    }

    /// Games waiting although no batch runs (it was cancelled).
    pub fn queued_left(&self) -> Option<String> {
        (!self.running && self.queue_pending > 0)
            .then(|| format!("{} queued, continue at the next start", self.queue_pending))
    }

    /// Shown when there is nothing else to show.
    pub fn idle_hint(&self) -> Option<&'static str> {
        (!self.running && self.selected_ids.is_empty() && self.result.is_none() && self.queue_pending == 0)
            .then_some("Select games to download")
    }

    pub fn cancel_all_visible(&self) -> bool {
        if self.running {
            // Cancel takes one entry, so this is for when there is more than that.
            self.queue_pending > 1 || self.update_queued && !self.cancelling
        } else {
            self.queue_pending > 0
        }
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

    /// Current selection by id.
    pub fn set_selected_ids(&mut self, ids: Vec<i64>) {
        if ids != self.selected_ids {
            self.result = None;
        }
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

    pub fn is_running(&self) -> bool {
        self.running
    }

    /// Download button shown: not running and something selected.
    pub fn can_start(&self) -> bool {
        !self.running && !self.selected_ids.is_empty()
    }

    /// "Download (N)".
    pub fn button_label(&self) -> String {
        format!("Download ({})", self.selected_ids.len())
    }

    /// The game being downloaded, once known.
    pub fn current_id(&self) -> Option<i64> {
        self.item.as_ref().map(|(id, ..)| *id)
    }

    /// Cancel clicked: the view cancels the current game; the button then shows "Cancelling…" and is
    /// disabled until the next game starts or `BatchFinished`. Returns false when there is nothing to cancel.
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

    pub fn is_cancelling(&self) -> bool {
        self.cancelling
    }

    pub fn cancel_label(&self) -> &'static str {
        if self.cancelling {
            "Cancelling\u{2026}"
        } else {
            "Cancel"
        }
    }
}
