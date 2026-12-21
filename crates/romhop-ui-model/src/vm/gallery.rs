//! Gallery view-model (unit gallery-sync, TASK-072.02). Checklist: Python tests/test_gui_views.py,
//! test_gui_filter_bar.py, test_gui_covers.py (state parts). Selection is global: it survives
//! platform/filter switches and spans all platforms; `set_roms` clears it.
use std::collections::BTreeSet;

use romhop_core::Rom;

/// Filter bar state. Empty `search` = no text filter (case-insensitive substring of the name);
/// `platform` = RomM slug; `regions`/`languages`/`tags` match any of the rom's values (empty = no filter).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GalleryFilter {
    pub search: String,
    pub platform: Option<String>,
    pub downloaded_only: bool,
    pub regions: Vec<String>,
    pub languages: Vec<String>,
    pub tags: Vec<String>,
}

/// One tile as rendered: the rom plus its badges.
#[derive(Debug, Clone, PartialEq)]
pub struct Tile {
    pub rom: Rom,
    pub selected: bool,
    /// Downloaded ribbon.
    pub downloaded: bool,
    /// Platform pill text (display name, filled by the view via `LibraryService::platform_name`).
    pub platform_slug: String,
}

#[derive(Debug, Default)]
pub struct GalleryVm {
    roms: Vec<Rom>,
    downloaded: BTreeSet<i64>,
    selected: BTreeSet<i64>,
    filter: GalleryFilter,
}

impl GalleryVm {
    pub fn new() -> Self {
        Self::default()
    }
    /// Replace the library; clears the selection.
    pub fn set_roms(&mut self, roms: Vec<Rom>, downloaded: impl IntoIterator<Item = i64>) {
        let _ = downloaded.into_iter();
        todo!("gallery: set_roms {} {:?}", roms.len(), (&self.roms, &self.downloaded, &self.selected))
    }
    pub fn filter(&self) -> &GalleryFilter {
        &self.filter
    }
    pub fn set_filter(&mut self, filter: GalleryFilter) {
        todo!("gallery: set_filter {filter:?}")
    }
    /// Tiles passing the filter, in library order.
    pub fn visible(&self) -> Vec<Tile> {
        todo!("gallery: visible")
    }
    /// Distinct platform slugs with rom counts, sorted by slug (filter bar platform choices).
    pub fn platforms(&self) -> Vec<(String, usize)> {
        todo!("gallery: platforms")
    }
    /// Toggle one rom's selection. Returns the new selected state.
    pub fn toggle(&mut self, rom_id: i64) -> bool {
        todo!("gallery: toggle {rom_id}")
    }
    pub fn is_selected(&self, rom_id: i64) -> bool {
        todo!("gallery: is_selected {rom_id}")
    }
    /// Selected roms across all platforms (not only visible ones), library order.
    pub fn selected_roms(&self) -> Vec<Rom> {
        todo!("gallery: selected_roms")
    }
    pub fn selection_count(&self) -> usize {
        todo!("gallery: selection_count")
    }
    pub fn clear_selection(&mut self) {
        todo!("gallery: clear_selection")
    }
    /// Mark after a finished download (ribbon appears without reload).
    pub fn mark_downloaded(&mut self, rom_id: i64) {
        todo!("gallery: mark_downloaded {rom_id}")
    }
}

/// Tile geometry shared by the gallery view and the cover thumbnailer (`romhop_gui::covers`).
pub const TILE_W: f32 = 150.;
pub const COVER_H: f32 = 200.;
pub const ROW_H: f32 = COVER_H + 40.;
pub const GAP: f32 = 12.;
pub const PAD: f32 = 16.;

/// Columns that fit a viewport `width` px wide (outer `PAD` each side, `GAP` between); at least 1.
pub fn columns_for_width(width: f32) -> usize {
    todo!("gallery: columns_for_width {width}")
}
