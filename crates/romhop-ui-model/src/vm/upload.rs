//! Upload dialog view-model (unit upload, TASK-072.08). Checklist: Python tests/test_gui_upload_dialog.py.
//! The platform filter must filter the list fully (TASK-063); "select all" acts on visible rows only.
use crate::events::UploadEvent;
use crate::human_size;
use crate::services::UploadCandidate;
use crate::vm::selection::RangeSelection;

#[derive(Debug, Default)]
pub struct UploadVm {
    candidates: Vec<UploadCandidate>,
    checked: RangeSelection<usize>,
    platform: Option<String>,
    running: bool,
    status: String,
    /// 1-based position of the running item and the batch size, from the last `ItemStarted`.
    position: Option<(usize, usize)>,
}

impl UploadVm {
    pub fn new(candidates: Vec<UploadCandidate>) -> Self {
        Self {
            candidates,
            checked: RangeSelection::new(),
            platform: None,
            running: false,
            status: String::new(),
            position: None,
        }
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
        self.checked.contains(&index)
    }

    /// Already-uploaded candidates cannot be checked.
    pub fn toggle(&mut self, index: usize) {
        self.click(index, false);
    }

    /// Checkbox click; with `shift` checks/unchecks the visible range from the last plain click.
    /// Already-uploaded rows never change.
    pub fn click(&mut self, index: usize, shift: bool) {
        if self.candidates[index].already_uploaded {
            return;
        }
        let order = self.visible();
        let candidates = &self.candidates;
        self.checked
            .click(index, shift, &order, |i| candidates[*i].already_uploaded);
    }

    /// Shift key went up: the next shift-click starts a new range.
    pub fn shift_released(&mut self) {
        self.checked.shift_released();
    }

    /// Only visible rows change; already-uploaded rows never get checked.
    pub fn set_all_visible(&mut self, checked: bool) {
        for i in self.visible() {
            if !self.candidates[i].already_uploaded {
                self.checked.set(i, checked);
            }
        }
    }

    /// Every checked candidate, in list order, regardless of the current filter.
    pub fn checked(&self) -> Vec<UploadCandidate> {
        self.candidates
            .iter()
            .enumerate()
            .filter(|(i, c)| self.checked.contains(i) && !c.already_uploaded)
            .map(|(_, c)| c.clone())
            .collect()
    }

    pub fn can_start(&self) -> bool {
        !self.running && !self.checked().is_empty()
    }

    pub fn apply(&mut self, event: &UploadEvent) {
        match event {
            UploadEvent::BatchStarted { total } => {
                self.running = true;
                self.position = None;
                self.status = format!("Uploading 0/{total}");
            }
            UploadEvent::ItemStarted {
                index,
                total,
                game_name,
            } => {
                self.position = Some((*index, *total));
                self.status = format!("Uploading {game_name} ({index}/{total})\u{2026}");
            }
            UploadEvent::Progress { game_name, sent, total } => {
                self.status = progress_line(game_name, self.position, *sent, *total);
            }
            UploadEvent::Message { is_error, message } => {
                self.status = if *is_error {
                    format!("Error: {message}")
                } else {
                    message.clone()
                };
            }
            UploadEvent::BatchFinished { cancelled } => {
                self.running = false;
                self.status = if *cancelled {
                    "Upload cancelled".into()
                } else {
                    "Upload finished".into()
                };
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

#[cfg(test)]
mod tests {
    use super::*;

    fn cand(name: &str, slug: &str, uploaded: bool) -> UploadCandidate {
        UploadCandidate {
            game_name: name.into(),
            platform_slug: slug.into(),
            platform_name: slug.to_uppercase(),
            already_uploaded: uploaded,
        }
    }

    #[test]
    fn shift_click_checks_visible_range_skipping_uploaded() {
        let mut vm = UploadVm::new(vec![
            cand("a", "gb", false),
            cand("b", "gb", true),
            cand("c", "gb", false),
            cand("d", "gb", false),
        ]);
        vm.click(0, false);
        vm.click(3, true);
        assert!(vm.is_checked(0) && vm.is_checked(2) && vm.is_checked(3));
        assert!(!vm.is_checked(1));
    }

    #[test]
    fn range_respects_platform_filter() {
        let mut vm = UploadVm::new(vec![
            cand("a", "gb", false),
            cand("b", "nes", false),
            cand("c", "gb", false),
        ]);
        vm.set_platform(Some("gb".into()));
        vm.click(0, false);
        vm.click(2, true);
        assert!(vm.is_checked(0) && vm.is_checked(2));
        assert!(!vm.is_checked(1));
    }
}

/// "Game (2/5) · 1.2 MB / 4.0 MB · 30%": byte progress of the current upload item. Shared by the upload
/// and scan dialogs; `position` is the 1-based (index, total) of the batch when known.
pub fn progress_line(game_name: &str, position: Option<(usize, usize)>, sent: u64, total: u64) -> String {
    let pct = if total == 0 { 100 } else { sent * 100 / total };
    let at = position.map(|(i, n)| format!(" ({i}/{n})")).unwrap_or_default();
    format!(
        "{game_name}{at} \u{b7} {} / {} \u{b7} {pct}%",
        human_size(sent),
        human_size(total)
    )
}
