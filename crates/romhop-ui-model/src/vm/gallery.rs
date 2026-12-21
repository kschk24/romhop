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
    /// Shift-range anchor (Python `_anchor`): last plain click.
    anchor: Option<i64>,
    /// Shift was released since the last click: the next shift-click re-anchors (Python `_shift_rearmed`).
    shift_rearmed: bool,
}

/// `wanted` empty = no filter; else the rom must carry at least one of the wanted values.
fn any_match(have: &[String], wanted: &[String]) -> bool {
    wanted.is_empty() || wanted.iter().any(|w| have.iter().any(|h| h == w))
}

impl GalleryVm {
    pub fn new() -> Self {
        Self::default()
    }
    /// Replace the library; clears the selection.
    pub fn set_roms(&mut self, roms: Vec<Rom>, downloaded: impl IntoIterator<Item = i64>) {
        self.roms = roms;
        self.downloaded = downloaded.into_iter().collect();
        self.selected.clear();
        self.anchor = None;
        self.shift_rearmed = false;
    }
    pub fn filter(&self) -> &GalleryFilter {
        &self.filter
    }
    pub fn set_filter(&mut self, filter: GalleryFilter) {
        self.filter = filter;
    }
    fn passes(&self, rom: &Rom) -> bool {
        let f = &self.filter;
        let q = f.search.trim().to_lowercase();
        (q.is_empty() || rom.name.to_lowercase().contains(&q))
            && f.platform.as_ref().is_none_or(|p| &rom.platform_slug == p)
            && (!f.downloaded_only || self.downloaded.contains(&rom.id))
            && any_match(&rom.regions, &f.regions)
            && any_match(&rom.languages, &f.languages)
            && any_match(&rom.tags, &f.tags)
    }
    fn tile(&self, rom: &Rom) -> Tile {
        Tile {
            rom: rom.clone(),
            selected: self.selected.contains(&rom.id),
            downloaded: self.downloaded.contains(&rom.id),
            platform_slug: rom.platform_slug.clone(),
        }
    }
    /// Tiles passing the filter, in library order.
    pub fn visible(&self) -> Vec<Tile> {
        self.roms.iter().filter(|r| self.passes(r)).map(|r| self.tile(r)).collect()
    }
    /// Number of tiles passing the filter (cheap; no clones).
    pub fn visible_count(&self) -> usize {
        self.roms.iter().filter(|r| self.passes(r)).count()
    }
    /// Distinct platform slugs with rom counts, sorted by slug (filter bar platform choices).
    pub fn platforms(&self) -> Vec<(String, usize)> {
        let mut counts = std::collections::BTreeMap::<String, usize>::new();
        for r in &self.roms {
            *counts.entry(r.platform_slug.clone()).or_default() += 1;
        }
        counts.into_iter().collect()
    }
    fn knows(&self, rom_id: i64) -> bool {
        self.roms.iter().any(|r| r.id == rom_id)
    }
    fn set_selected(&mut self, rom_id: i64, on: bool) {
        if on {
            self.selected.insert(rom_id);
        } else {
            self.selected.remove(&rom_id);
        }
    }
    /// Toggle one rom's selection. Returns the new selected state. Unknown ids stay unselected.
    pub fn toggle(&mut self, rom_id: i64) -> bool {
        self.click(rom_id, false)
    }
    /// Checkbox click (Python `_on_toggle`). Plain click toggles `rom_id` and anchors there.
    /// Shift-click applies the clicked tile's new state to every *visible* tile between the anchor
    /// and `rom_id`; the anchor stays fixed for the whole Shift hold. After [`Self::shift_released`]
    /// the first shift-click re-anchors (single toggle), so a new range can leave a gap.
    /// Returns the new state of `rom_id`.
    pub fn click(&mut self, rom_id: i64, shift: bool) -> bool {
        if !self.knows(rom_id) {
            return false;
        }
        let on = !self.selected.contains(&rom_id);
        let order: Vec<i64> = self.roms.iter().filter(|r| self.passes(r)).map(|r| r.id).collect();
        let anchor_pos = self.anchor.filter(|a| *a != rom_id).and_then(|a| order.iter().position(|id| *id == a));
        let target_pos = order.iter().position(|id| *id == rom_id);
        match (shift && !self.shift_rearmed, anchor_pos, target_pos) {
            (true, Some(a), Some(t)) => {
                let (lo, hi) = if a <= t { (a, t) } else { (t, a) };
                for id in order[lo..=hi].to_vec() {
                    self.set_selected(id, on);
                }
            }
            _ => {
                self.set_selected(rom_id, on);
                self.anchor = Some(rom_id);
            }
        }
        self.shift_rearmed = false;
        on
    }
    /// Shift key went up: the next shift-click starts a new range.
    pub fn shift_released(&mut self) {
        self.shift_rearmed = true;
    }
    pub fn is_selected(&self, rom_id: i64) -> bool {
        self.selected.contains(&rom_id)
    }
    /// Selected roms across all platforms (not only visible ones), library order.
    pub fn selected_roms(&self) -> Vec<Rom> {
        self.roms.iter().filter(|r| self.selected.contains(&r.id)).cloned().collect()
    }
    pub fn selection_count(&self) -> usize {
        self.selected.len()
    }
    pub fn clear_selection(&mut self) {
        self.selected.clear();
        self.anchor = None;
    }
    pub fn is_downloaded(&self, rom_id: i64) -> bool {
        self.downloaded.contains(&rom_id)
    }
    /// Mark after a finished download (ribbon appears without reload).
    pub fn mark_downloaded(&mut self, rom_id: i64) {
        self.downloaded.insert(rom_id);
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
    // n tiles need n*TILE_W + (n-1)*GAP <= usable. Negative/NaN saturate to 0 via `as`; max(1) floors.
    let usable = width - 2. * PAD;
    (((usable + GAP) / (TILE_W + GAP)).floor() as usize).max(1)
}

/// Rows needed for `count` tiles at `cols` columns.
pub fn rows_for(count: usize, cols: usize) -> usize {
    count.div_ceil(cols.max(1))
}
