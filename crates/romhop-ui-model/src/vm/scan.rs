//! Scan result dialog view-model (units scan-vm / scan-dialog, TASK-072.09, TASK-072.14 #8).
//! Checklist: Python tests/test_gui_scan_dialog.py (src/romhop/gui/scan_result_dialog.py).
use crate::services::{ScanSummary, UnmatchedGame, UploadCandidate};

#[derive(Debug)]
pub struct ScanVm {
    summary: ScanSummary,
}

impl ScanVm {
    pub fn new(summary: ScanSummary) -> Self {
        Self { summary }
    }
    /// e.g. "Matched 4 games. 1 not found in RomM." plus "N name collision(s)." when `collisions > 0`.
    pub fn headline(&self) -> String {
        format!(
            "Matched {} games. {} not found in RomM.",
            self.summary.matched,
            self.summary.unmatched.len()
        )
    }
    /// Unmatched games sorted by name; every index below refers to this order.
    pub fn unmatched(&self) -> Vec<UnmatchedGame> {
        let mut games = self.summary.unmatched.clone();
        games.sort_by(|a, b| a.game_name.cmp(&b.game_name));
        games
    }
    /// Collisions section text (`None` when there are none).
    pub fn collisions_text(&self) -> Option<String> {
        todo!("scan-vm")
    }
    /// Line under an unmatched game: its system plus the hint "rescan in RomM or rename".
    pub fn unmatched_line(&self, _index: usize) -> String {
        todo!("scan-vm")
    }
    /// Checkbox click on the sorted list; `shift` selects a range (shared `RangeSelection`). Returns the new state.
    pub fn click(&mut self, _index: usize, _shift: bool) -> bool {
        todo!("scan-vm")
    }
    pub fn shift_released(&mut self) {
        todo!("scan-vm")
    }
    pub fn is_selected(&self, _index: usize) -> bool {
        todo!("scan-vm")
    }
    pub fn select_all(&mut self) {
        todo!("scan-vm")
    }
    /// Selected games as upload candidates (same path as the Upload dialog).
    pub fn selected_candidates(&self) -> Vec<UploadCandidate> {
        todo!("scan-vm")
    }
    /// "Uploading <name> (i/n)…" from `UploadEvent::ItemStarted`.
    pub fn progress_text(&self) -> Option<String> {
        todo!("scan-vm")
    }
    /// Feed one upload event (progress, per-item log line, finished). Returns true when the view must repaint.
    pub fn on_upload_event(&mut self, _event: &crate::events::UploadEvent) -> bool {
        todo!("scan-vm")
    }
    /// Per-item log lines so far.
    pub fn log(&self) -> &[String] {
        todo!("scan-vm")
    }
    /// An item failed because its platform does not exist in RomM: prompt text "Create platform <x>?", else `None`.
    pub fn platform_create_prompt(&self) -> Option<String> {
        todo!("scan-vm")
    }
}
