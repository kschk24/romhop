//! Detail panel view-model (unit detail, TASK-072.04). Checklist: Python tests/test_gui_detail_panel.py.
//! The panel keeps a fixed width; its size does not change between games.
use romhop_core::Rom;

use crate::human_size;
use crate::services::RomDetail;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DetailAction {
    Download,
    OpenInRomm,
    OpenFolder,
    Pull,
    /// Remove from the local library (TASK-074); only offered for downloaded games.
    Remove,
}

#[derive(Debug, Default)]
pub struct DetailVm {
    rom: Option<Rom>,
    detail: Option<RomDetail>,
    downloaded: bool,
    /// The fetch for the focused game failed.
    failed: bool,
    /// Display name of the platform (from `LibraryService::platform_name`), once resolved.
    platform_name: Option<String>,
    /// The long description is expanded (Show less). Reset whenever another game is focused.
    expanded: bool,
}

/// Description lines shown while collapsed.
pub const SUMMARY_MAX_LINES: usize = 10;
/// Rough characters per wrapped line at `PANEL_W`; used to decide if the toggle is needed.
const CHARS_PER_LINE: usize = 32;

pub use super::layout::PANEL_W;

pub const CLOSE_LABEL: &str = "Close details";
pub const LOADING_TEXT: &str = "Loading details\u{2026}";
pub const FAILED_TEXT: &str = "Details not loaded.";
pub const RETRY_LABEL: &str = "Try again";

/// What stands below the fields.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TextBlock {
    /// `LOADING_TEXT` with a busy indicator.
    Loading,
    /// `FAILED_TEXT` with a `RETRY_LABEL` button.
    Failed,
    Summary(String),
    /// No summary, or no game focused.
    Empty,
}

/// Python `_strip_tags`: `re.sub(r"\s*\([^)]*\)", "")` repeated until stable, then trim.
fn strip_tags(name: &str) -> String {
    let mut out = name.to_string();
    while let Some(open) = out.find('(') {
        // A group without its ')' is not a tag: stop there, the rest stays as is.
        let Some(close_rel) = out[open..].find(')') else {
            break;
        };
        let before = out[..open].trim_end();
        let after = &out[open + close_rel + 1..];
        out = format!("{before}{after}");
    }
    out.trim().to_string()
}

impl DetailVm {
    pub fn new() -> Self {
        Self::default()
    }

    /// Focus a game; previous detail is dropped until `set_detail`.
    pub fn show(&mut self, rom: Rom, downloaded: bool) {
        self.rom = Some(rom);
        self.detail = None;
        self.failed = false;
        self.downloaded = downloaded;
        self.platform_name = None;
        self.expanded = false;
    }

    /// Resolved platform display name; ignored when `rom_id` is no longer the focused game.
    pub fn set_platform_name(&mut self, rom_id: i64, name: String) {
        if self.is_focused(rom_id) {
            self.platform_name = Some(name).filter(|n| !n.is_empty());
        }
    }

    /// True when the description is longer than `SUMMARY_MAX_LINES` wrapped lines, so the
    /// Show more / Show less toggle is needed. Loading and error texts never toggle.
    pub fn summary_collapsible(&self) -> bool {
        if self.failed {
            return false;
        }
        let Some(text) = self.detail.as_ref().and_then(|d| d.summary.as_deref()) else {
            return false;
        };
        let lines: usize = text
            .lines()
            .map(|l| l.chars().count().div_ceil(CHARS_PER_LINE).max(1))
            .sum();
        lines > SUMMARY_MAX_LINES
    }

    /// Description currently clamped to `SUMMARY_MAX_LINES` (collapsible and not expanded).
    pub fn summary_collapsed(&self) -> bool {
        self.summary_collapsible() && !self.expanded
    }

    pub fn toggle_summary(&mut self) {
        self.expanded = !self.expanded;
    }

    /// Toggle label: "Show more" while collapsed, "Show less" while expanded.
    pub fn summary_toggle_label(&self) -> &'static str {
        if self.expanded { "Show less" } else { "Show more" }
    }

    /// Ignored when `rom_id` is no longer the focused game (late response).
    pub fn set_detail(&mut self, rom_id: i64, detail: RomDetail) {
        if self.is_focused(rom_id) {
            self.detail = Some(detail);
            self.failed = false;
        }
    }

    /// Downloaded flag of the focused game changed (a download finished, or the library reloaded).
    pub fn set_downloaded(&mut self, rom_id: i64, downloaded: bool) {
        if self.is_focused(rom_id) {
            self.downloaded = downloaded;
        }
    }

    /// Roms were removed from the local library: the focused game, if among them, is no longer downloaded.
    pub fn mark_removed(&mut self, rom_ids: &[i64]) {
        if self.rom().is_some_and(|r| rom_ids.contains(&r.id)) {
            self.downloaded = false;
        }
    }

    /// Fetched detail of the focused game (`None` while loading or after a failure).
    pub fn detail(&self) -> Option<&RomDetail> {
        self.detail.as_ref()
    }

    /// Ignored when `rom_id` is no longer the focused game (late response).
    pub fn set_failed(&mut self, rom_id: i64) {
        if self.is_focused(rom_id) {
            self.detail = None;
            self.failed = true;
        }
    }

    fn is_focused(&self, rom_id: i64) -> bool {
        self.rom.as_ref().is_some_and(|r| r.id == rom_id)
    }

    pub fn rom(&self) -> Option<&Rom> {
        self.rom.as_ref()
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }

    /// Display name: the rom name without `(...)` groups (USA, Rev 1, ...).
    pub fn title(&self) -> String {
        self.rom.as_ref().map(|r| strip_tags(&r.name)).unwrap_or_default()
    }

    /// `(label, value)` rows: platform, regions, languages, revision, size (human_size), year, genres; empty values omitted.
    pub fn fields(&self) -> Vec<(String, String)> {
        let Some(rom) = self.rom.as_ref() else {
            return Vec::new();
        };
        let mut rows = Vec::new();
        let mut push = |label: &str, value: String| {
            if !value.is_empty() {
                rows.push((label.to_string(), value));
            }
        };
        push(
            "Platform",
            self.platform_name
                .clone()
                .or_else(|| rom.platform_name.clone())
                .unwrap_or_else(|| rom.platform_slug.clone()),
        );
        push("Regions", rom.regions.join(", "));
        push("Languages", rom.languages.join(", "));
        push("Revision", rom.revision.clone().unwrap_or_default());
        if let Some(bytes) = self.detail.as_ref().and_then(|d| d.size_bytes) {
            push("Size", human_size(bytes));
        }
        if let Some(year) = self.detail.as_ref().and_then(|d| d.release_year) {
            push("Year", year.to_string());
        }
        if let Some(d) = self.detail.as_ref() {
            push("Genres", d.genres.join(", "));
        }
        rows
    }

    pub fn text_block(&self) -> TextBlock {
        if self.rom.is_none() {
            return TextBlock::Empty;
        }
        if self.failed {
            return TextBlock::Failed;
        }
        match self.detail.as_ref() {
            None => TextBlock::Loading,
            Some(d) => match d.summary.as_deref() {
                Some(text) if !text.is_empty() => TextBlock::Summary(text.to_string()),
                _ => TextBlock::Empty,
            },
        }
    }

    /// "Try again": back to loading, returns the game to fetch. `None` unless the fetch failed.
    pub fn retry(&mut self) -> Option<Rom> {
        if !std::mem::take(&mut self.failed) {
            return None;
        }
        self.rom.clone()
    }

    /// Enabled actions: Download when not downloaded, OpenFolder/Pull/Remove when downloaded, OpenInRomm when detail loaded.
    /// Order is the Python button order.
    pub fn actions(&self) -> Vec<DetailAction> {
        if self.rom.is_none() {
            return Vec::new();
        }
        let mut out = Vec::new();
        if !self.downloaded {
            out.push(DetailAction::Download);
        }
        if self.downloaded {
            out.push(DetailAction::Pull);
        }
        if self.detail.is_some() {
            out.push(DetailAction::OpenInRomm);
        }
        if self.downloaded {
            out.push(DetailAction::OpenFolder);
            out.push(DetailAction::Remove);
        }
        out
    }
}
