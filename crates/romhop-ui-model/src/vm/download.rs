//! Download bar view-model (unit download-settings, TASK-072.03). Checklist: Python
//! tests/test_gui_views.py + test_gui_workers.py download parts. Use `crate::human_size`/`human_speed`.
use crate::events::DownloadEvent;

#[derive(Debug, Default)]
pub struct DownloadVm {
    running: bool,
    selection: usize,
    label: String,
    permille: u16,
}

impl DownloadVm {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn apply(&mut self, event: &DownloadEvent) {
        todo!("download: apply {event:?} {}", self.label)
    }
    /// Current gallery selection count (from `AppEvent::SelectionChanged`).
    pub fn set_selection(&mut self, count: usize) {
        todo!("download: set_selection {count} {}", self.selection)
    }
    pub fn is_running(&self) -> bool {
        self.running
    }
    /// Download button enabled: not running and selection > 0.
    pub fn can_start(&self) -> bool {
        todo!("download: can_start")
    }
    /// "Download (N)" idle, "Downloading…" while running.
    pub fn button_label(&self) -> String {
        todo!("download: button_label")
    }
    /// Current item progress 0..=1000 (permille, avoids overflow on huge roms).
    pub fn progress_permille(&self) -> u16 {
        self.permille
    }
    /// Status line, e.g. "2/5 Game — 12.0 MB / 40.0 MB · 1.2 MB/s"; after finish a summary
    /// ("Downloaded 4, 1 failed" / "Cancelled").
    pub fn status_label(&self) -> String {
        todo!("download: status_label")
    }
}
