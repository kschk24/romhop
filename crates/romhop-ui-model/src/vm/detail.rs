//! Detail panel view-model (unit detail, TASK-072.04). Checklist: Python tests/test_gui_detail_panel.py.
//! The panel keeps a fixed width; its size does not change between games.
use romhop_core::Rom;

use crate::services::RomDetail;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DetailAction {
    Download,
    OpenInRomm,
    OpenFolder,
    Pull,
}

#[derive(Debug, Default)]
pub struct DetailVm {
    rom: Option<Rom>,
    detail: Option<RomDetail>,
    downloaded: bool,
}

/// Fixed panel width in px.
pub const PANEL_W: f32 = 320.;

impl DetailVm {
    pub fn new() -> Self {
        Self::default()
    }
    /// Focus a game; previous detail is dropped until `set_detail`.
    pub fn show(&mut self, rom: Rom, downloaded: bool) {
        todo!("detail: show {} {downloaded} {:?}", rom.id, (&self.rom, &self.detail, self.downloaded))
    }
    /// Ignored when `rom_id` is no longer the focused game (late response).
    pub fn set_detail(&mut self, rom_id: i64, detail: RomDetail) {
        todo!("detail: set_detail {rom_id} {detail:?}")
    }
    pub fn rom(&self) -> Option<&Rom> {
        self.rom.as_ref()
    }
    pub fn clear(&mut self) {
        todo!("detail: clear")
    }
    pub fn title(&self) -> String {
        todo!("detail: title")
    }
    /// `(label, value)` rows: platform, regions, languages, revision, size (human_size), year, genres; empty values omitted.
    pub fn fields(&self) -> Vec<(String, String)> {
        todo!("detail: fields")
    }
    pub fn summary(&self) -> Option<String> {
        todo!("detail: summary")
    }
    /// Enabled actions: Download when not downloaded, OpenFolder/Pull when downloaded, OpenInRomm when detail loaded.
    pub fn actions(&self) -> Vec<DetailAction> {
        todo!("detail: actions")
    }
}
