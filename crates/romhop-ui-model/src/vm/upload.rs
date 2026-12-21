//! Upload dialog view-model (unit upload, TASK-072.08). Checklist: Python tests/test_gui_upload_dialog.py.
//! The platform filter must filter the list fully (TASK-063); "select all" acts on visible rows only.
use crate::events::UploadEvent;
use crate::services::UploadCandidate;

#[derive(Debug, Default)]
pub struct UploadVm {
    candidates: Vec<UploadCandidate>,
    checked: Vec<bool>,
    platform: Option<String>,
    running: bool,
    status: String,
}

impl UploadVm {
    pub fn new(candidates: Vec<UploadCandidate>) -> Self {
        todo!("upload: new {}", candidates.len())
    }
    /// `(slug, display name)` distinct, sorted by name.
    pub fn platforms(&self) -> Vec<(String, String)> {
        todo!("upload: platforms {:?}", (&self.candidates, &self.checked, &self.platform))
    }
    pub fn set_platform(&mut self, slug: Option<String>) {
        todo!("upload: set_platform {slug:?}")
    }
    /// Indices into the candidate list, filtered.
    pub fn visible(&self) -> Vec<usize> {
        todo!("upload: visible")
    }
    pub fn candidate(&self, index: usize) -> &UploadCandidate {
        &self.candidates[index]
    }
    pub fn is_checked(&self, index: usize) -> bool {
        todo!("upload: is_checked {index}")
    }
    /// Already-uploaded candidates cannot be checked.
    pub fn toggle(&mut self, index: usize) {
        todo!("upload: toggle {index}")
    }
    pub fn set_all_visible(&mut self, checked: bool) {
        todo!("upload: set_all_visible {checked}")
    }
    pub fn checked(&self) -> Vec<UploadCandidate> {
        todo!("upload: checked")
    }
    pub fn can_start(&self) -> bool {
        todo!("upload: can_start {}", self.running)
    }
    pub fn apply(&mut self, event: &UploadEvent) {
        todo!("upload: apply {event:?} {}", self.status)
    }
    pub fn status_label(&self) -> String {
        todo!("upload: status_label")
    }
}
