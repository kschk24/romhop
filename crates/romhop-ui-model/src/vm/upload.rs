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
        let checked = vec![false; candidates.len()];
        Self { candidates, checked, platform: None, running: false, status: String::new() }
    }

    /// `(slug, display name)` distinct, sorted by name.
    pub fn platforms(&self) -> Vec<(String, String)> {
        let mut out: Vec<(String, String)> = Vec::new();
        for c in &self.candidates {
            if !out.iter().any(|(slug, _)| *slug == c.platform_slug) {
                out.push((c.platform_slug.clone(), c.platform_name.clone()));
            }
        }
        out.sort_by(|a, b| a.1.to_lowercase().cmp(&b.1.to_lowercase()).then(a.0.cmp(&b.0)));
        out
    }

    pub fn set_platform(&mut self, slug: Option<String>) {
        self.platform = slug;
    }

    /// Active filter: `None` = all platforms.
    pub fn platform(&self) -> Option<&str> {
        self.platform.as_deref()
    }

    /// Indices into the candidate list, filtered.
    pub fn visible(&self) -> Vec<usize> {
        self.candidates
            .iter()
            .enumerate()
            .filter(|(_, c)| self.platform.as_ref().is_none_or(|slug| *slug == c.platform_slug))
            .map(|(i, _)| i)
            .collect()
    }

    pub fn candidate(&self, index: usize) -> &UploadCandidate {
        &self.candidates[index]
    }

    pub fn is_checked(&self, index: usize) -> bool {
        self.checked[index]
    }

    /// Already-uploaded candidates cannot be checked.
    pub fn toggle(&mut self, index: usize) {
        if self.candidates[index].already_uploaded {
            return;
        }
        self.checked[index] = !self.checked[index];
    }

    /// Only visible rows change; already-uploaded rows never get checked.
    pub fn set_all_visible(&mut self, checked: bool) {
        for i in self.visible() {
            if !self.candidates[i].already_uploaded {
                self.checked[i] = checked;
            }
        }
    }

    /// Every checked candidate, in list order, regardless of the current filter.
    pub fn checked(&self) -> Vec<UploadCandidate> {
        self.candidates
            .iter()
            .zip(&self.checked)
            .filter(|(c, on)| **on && !c.already_uploaded)
            .map(|(c, _)| c.clone())
            .collect()
    }

    pub fn can_start(&self) -> bool {
        !self.running && !self.checked().is_empty()
    }

    pub fn apply(&mut self, event: &UploadEvent) {
        match event {
            UploadEvent::BatchStarted { total } => {
                self.running = true;
                self.status = format!("Uploading 0/{total}");
            }
            UploadEvent::ItemStarted { index, total, game_name } => {
                self.status = format!("Uploading {index}/{total}: {game_name}");
            }
            UploadEvent::Progress { game_name, sent, total } => {
                let pct = if *total == 0 { 100 } else { sent * 100 / total };
                self.status = format!("{game_name}: {pct}%");
            }
            UploadEvent::Message { is_error, message } => {
                self.status = if *is_error { format!("Error: {message}") } else { message.clone() };
            }
            UploadEvent::BatchFinished { cancelled } => {
                self.running = false;
                self.status = if *cancelled { "Upload cancelled".into() } else { "Upload finished".into() };
            }
        }
    }

    /// Latest progress/status line; when idle and nothing happened yet, the selection count.
    pub fn status_label(&self) -> String {
        if self.running || !self.status.is_empty() {
            self.status.clone()
        } else {
            format!("{} selected", self.checked().len())
        }
    }
}
