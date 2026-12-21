//! Scan result dialog view-model (unit scan, TASK-072.09). Checklist: Python tests/test_gui_scan_dialog.py.
use crate::services::ScanSummary;

#[derive(Debug)]
pub struct ScanVm {
    summary: ScanSummary,
}

impl ScanVm {
    pub fn new(summary: ScanSummary) -> Self {
        Self { summary }
    }
    /// e.g. "Matched 4 games. 1 not found in RomM."
    pub fn headline(&self) -> String {
        todo!("scan: headline {:?}", self.summary)
    }
    /// Unmatched names, sorted.
    pub fn unmatched(&self) -> Vec<String> {
        todo!("scan: unmatched")
    }
}
