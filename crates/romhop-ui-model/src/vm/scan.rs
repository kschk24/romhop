//! Scan result dialog view-model (spec §12.3). Batch state and list cursor are shared with
//! [`crate::vm::upload`].
use crate::events::UploadEvent;
use crate::services::{ScanSummary, UnmatchedGame, UploadCandidate};
use crate::vm::menu::Move;
use crate::vm::selection::RangeSelection;
use crate::vm::upload::{Batch, games, list_step};

pub const DIALOG_H: f32 = 500.;
pub const ROW_H: f32 = 44.;

#[derive(Debug)]
pub struct ScanVm {
    summary: ScanSummary,
    /// Unmatched games by name; every index below refers to this order.
    sorted: Vec<UnmatchedGame>,
    /// Platform display name per game.
    names: Vec<String>,
    uploaded: Vec<bool>,
    selected: RangeSelection<usize>,
    batch: Batch,
    /// Row index of every game in the batch.
    order: Vec<usize>,
    cursor: usize,
}

impl ScanVm {
    pub fn new(summary: ScanSummary) -> Self {
        let mut sorted = summary.unmatched.clone();
        sorted.sort_by(|a, b| a.game_name.cmp(&b.game_name));
        Self {
            names: sorted.iter().map(|g| g.system.clone()).collect(),
            uploaded: vec![false; sorted.len()],
            summary,
            sorted,
            selected: RangeSelection::new(),
            batch: Batch::default(),
            order: Vec::new(),
            cursor: 0,
        }
    }

    pub fn headline(&self) -> String {
        format!(
            "{} found in RomM, {} not found.",
            games(self.summary.matched),
            self.sorted.len()
        )
    }

    /// With nothing unmatched: the whole result, and whether it gets a check mark.
    pub fn everything_found(&self) -> Option<(String, bool)> {
        if !self.sorted.is_empty() {
            return None;
        }
        Some(match self.summary.matched {
            0 => ("No games found in your ROMs folder.".into(), false),
            1 => ("The 1 game was found in RomM.".into(), true),
            n => (format!("All {n} games were found in RomM."), true),
        })
    }

    /// The warning about shared file names (`None` without any).
    pub fn collisions_text(&self) -> Option<String> {
        match self.summary.collisions {
            0 => None,
            1 => Some("1 game shares a file name. romhop tells its savegames apart by RetroArch core.".into()),
            n => Some(format!(
                "{n} games share a file name. romhop tells their savegames apart by RetroArch core."
            )),
        }
    }

    /// Shown once above the list.
    pub fn hint(&self) -> &'static str {
        "To add the missing games, upload them here, or rename them to match RomM and scan again."
    }

    pub fn unmatched(&self) -> &[UnmatchedGame] {
        &self.sorted
    }

    /// Second line of a row: the platform's display name, or "In RomM" once uploaded.
    pub fn unmatched_line(&self, index: usize) -> &str {
        if self.uploaded[index] {
            "In RomM"
        } else {
            &self.names[index]
        }
    }

    pub fn set_platform_name(&mut self, index: usize, name: String) {
        if let Some(slot) = self.names.get_mut(index).filter(|_| !name.is_empty()) {
            *slot = name;
        }
    }

    /// A scan knows only the ES-DE folder. The upload candidates know the RomM platform, which
    /// the upload needs when the two differ, and its display name.
    pub fn resolve(&mut self, candidates: &[UploadCandidate]) {
        if self.batch.is_running() {
            return;
        }
        for i in 0..self.sorted.len() {
            let game = &self.sorted[i];
            let named: Vec<_> = candidates.iter().filter(|c| c.game_name == game.game_name).collect();
            let only_one = self.sorted.iter().filter(|g| g.game_name == game.game_name).count() == 1;
            let found = named
                .iter()
                .find(|c| c.platform_slug == game.platform_slug)
                .or_else(|| (only_one && named.len() == 1).then(|| &named[0]));
            if let Some(c) = found {
                self.names[i] = c.platform_name.clone();
                self.sorted[i].platform_slug = c.platform_slug.clone();
            }
        }
    }

    pub fn batch(&self) -> &Batch {
        &self.batch
    }

    pub fn row_disabled(&self, index: usize) -> bool {
        self.batch.is_running() || self.uploaded[index]
    }

    /// Checkbox click; `shift` selects a range.
    pub fn click(&mut self, index: usize, shift: bool) {
        if self.row_disabled(index) {
            return;
        }
        self.cursor = index;
        let order: Vec<usize> = (0..self.sorted.len()).collect();
        let uploaded = &self.uploaded;
        self.selected.click(index, shift, &order, |i| uploaded[*i]);
    }

    pub fn shift_released(&mut self) {
        self.selected.shift_released();
    }

    pub fn cursor(&self) -> usize {
        self.cursor
    }

    pub fn move_cursor(&mut self, dir: Move) {
        self.cursor = list_step(self.cursor, self.sorted.len(), dir);
    }

    pub fn toggle_cursor(&mut self, shift: bool) {
        if self.cursor < self.sorted.len() {
            self.click(self.cursor, shift);
        }
    }

    pub fn is_selected(&self, index: usize) -> bool {
        self.selected.contains(&index)
    }

    pub fn selected_count(&self) -> usize {
        self.selected.len()
    }

    pub fn can_select_all(&self) -> bool {
        (0..self.sorted.len()).any(|i| !self.row_disabled(i))
    }

    pub fn select_all(&mut self) {
        for i in 0..self.sorted.len() {
            if !self.row_disabled(i) {
                self.selected.set(i, true);
            }
        }
    }

    fn selected_indices(&self) -> Vec<usize> {
        (0..self.sorted.len()).filter(|i| self.selected.contains(i)).collect()
    }

    /// Selected games as upload candidates (same path as the Upload dialog).
    pub fn selected_candidates(&self) -> Vec<UploadCandidate> {
        self.selected_indices()
            .iter()
            .map(|i| UploadCandidate {
                platform_name: self.names[*i].clone(),
                ..UploadCandidate::from(&self.sorted[*i])
            })
            .collect()
    }

    /// Starts the batch: the games to hand to the service, `None` when nothing may start.
    pub fn start(&mut self) -> Option<Vec<UploadCandidate>> {
        if self.batch.is_running() || self.selected.is_empty() {
            return None;
        }
        self.order = self.selected_indices();
        let games = self.selected_candidates();
        self.batch.start(games.iter().map(|g| g.game_name.clone()).collect());
        Some(games)
    }

    pub fn stop(&mut self) {
        self.batch.stop();
    }

    /// An uploaded game turns into "In RomM" and loses its check; the others stay checked.
    pub fn apply(&mut self, event: &UploadEvent) {
        if let Some(i) = self.batch.apply(event).map(|k| self.order[k]) {
            self.uploaded[i] = true;
            self.selected.set(i, false);
        }
    }
}
