//! Scan result dialog view-model (units scan-vm / scan-dialog, TASK-072.09, TASK-072.14 #8).
//! Checklist: Python tests/test_gui_scan_dialog.py (src/romhop/gui/scan_result_dialog.py).
use crate::events::UploadEvent;
use crate::services::{ScanSummary, UnmatchedGame, UploadCandidate};
use crate::vm::selection::RangeSelection;
use crate::vm::upload::progress_line;

#[derive(Debug)]
pub struct ScanVm {
    summary: ScanSummary,
    sorted: Vec<UnmatchedGame>,
    selected: RangeSelection<usize>,
    progress: Option<String>,
    log: Vec<String>,
    current: Option<String>,
    /// 1-based (index, total) of the item being uploaded.
    position: Option<(usize, usize)>,
    platform_prompt: Option<String>,
}

impl ScanVm {
    pub fn new(summary: ScanSummary) -> Self {
        let mut sorted = summary.unmatched.clone();
        sorted.sort_by(|a, b| a.game_name.cmp(&b.game_name));
        Self {
            summary,
            sorted,
            selected: RangeSelection::new(),
            progress: None,
            log: Vec::new(),
            current: None,
            position: None,
            platform_prompt: None,
        }
    }
    /// e.g. "Matched 4 games. 1 not found in RomM." plus "N name collision(s)." when `collisions > 0`.
    pub fn headline(&self) -> String {
        let mut text = format!(
            "Matched {} games. {} not found in RomM.",
            self.summary.matched,
            self.summary.unmatched.len()
        );
        match self.summary.collisions {
            0 => {}
            1 => text.push_str(" 1 name collision."),
            n => text.push_str(&format!(" {n} name collisions.")),
        }
        text
    }
    /// Unmatched games sorted by name; every index below refers to this order.
    pub fn unmatched(&self) -> Vec<UnmatchedGame> {
        self.sorted.clone()
    }
    /// Collisions section text (`None` when there are none).
    pub fn collisions_text(&self) -> Option<String> {
        let n = self.summary.collisions;
        (n > 0).then(|| format!("Collisions: {n} (saves disambiguated by core at sync time)"))
    }
    /// Line under an unmatched game: its system plus the hint "rescan in RomM or rename".
    pub fn unmatched_line(&self, index: usize) -> String {
        format!("{} - rescan in RomM or rename", self.sorted[index].system)
    }
    /// Checkbox click on the sorted list; `shift` selects a range (shared `RangeSelection`). Returns the new state.
    pub fn click(&mut self, index: usize, shift: bool) -> bool {
        let order: Vec<usize> = (0..self.sorted.len()).collect();
        self.selected.click(index, shift, &order, |_| false)
    }
    pub fn shift_released(&mut self) {
        self.selected.shift_released();
    }
    pub fn is_selected(&self, index: usize) -> bool {
        self.selected.contains(&index)
    }
    pub fn select_all(&mut self) {
        for i in 0..self.sorted.len() {
            self.selected.set(i, true);
        }
    }
    /// Selected games as upload candidates (same path as the Upload dialog).
    pub fn selected_candidates(&self) -> Vec<UploadCandidate> {
        self.sorted
            .iter()
            .enumerate()
            .filter(|(i, _)| self.selected.contains(i))
            .map(|(_, g)| UploadCandidate::from(g))
            .collect()
    }
    /// "Uploading <name> (i/n)…" from `UploadEvent::ItemStarted`, then byte progress from `Progress`.
    pub fn progress_text(&self) -> Option<String> {
        self.progress.clone()
    }
    /// Feed one upload event (progress, per-item log line, finished). Returns true when the view must repaint.
    pub fn on_upload_event(&mut self, event: &UploadEvent) -> bool {
        match event {
            UploadEvent::BatchStarted { .. } => {
                self.log.clear();
                self.platform_prompt = None;
                true
            }
            UploadEvent::ItemStarted {
                index,
                total,
                game_name,
            } => {
                self.progress = Some(format!("Uploading {game_name} ({index}/{total})\u{2026}"));
                self.current = Some(game_name.clone());
                self.position = Some((*index, *total));
                self.platform_prompt = None;
                true
            }
            UploadEvent::Progress { game_name, sent, total } => {
                self.progress = Some(progress_line(game_name, self.position, *sent, *total));
                true
            }
            UploadEvent::Message { is_error, message } => {
                if *is_error {
                    self.log.push(format!("Error: {message}"));
                    if missing_platform(message) {
                        self.platform_prompt = self.current_slug().map(|s| format!("Create platform {s}?"));
                    }
                } else {
                    self.log.push(message.clone());
                }
                true
            }
            UploadEvent::BatchFinished { cancelled } => {
                self.progress = None;
                self.current = None;
                self.position = None;
                self.log
                    .push(if *cancelled { "Cancelled" } else { "Upload complete" }.into());
                true
            }
        }
    }
    /// Per-item log lines so far.
    pub fn log(&self) -> &[String] {
        &self.log
    }
    /// An item failed because its platform does not exist in RomM: prompt text "Create platform <x>?", else `None`.
    pub fn platform_create_prompt(&self) -> Option<String> {
        self.platform_prompt.clone()
    }

    fn current_slug(&self) -> Option<&str> {
        let name = self.current.as_deref()?;
        self.sorted
            .iter()
            .find(|g| g.game_name == name)
            .map(|g| g.platform_slug.as_str())
    }
}

/// Core error text for an upload whose platform is absent from RomM.
fn missing_platform(message: &str) -> bool {
    let m = message.to_lowercase();
    m.contains("platform") && (m.contains("not found") || m.contains("does not exist") || m.contains("missing"))
}
