//! Gallery view-model (unit gallery-sync, TASK-072.02). Checklist: Python tests/test_gui_views.py,
//! test_gui_filter_bar.py, test_gui_covers.py (state parts). Selection is global: it survives
//! platform/filter switches and spans all platforms; `set_roms` clears it.
use std::collections::BTreeSet;

use romhop_core::Rom;

use super::selection::RangeSelection;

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

/// Gallery order. `NameAsc` is the default (case-insensitive name).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum SortOrder {
    #[default]
    NameAsc,
    NameDesc,
    /// Newest `Rom::created_at` first; roms without it last.
    RecentlyAdded,
    /// Largest `Rom::fs_size_bytes` first; unknown last.
    FileSize,
    /// Newest `Rom::release_year` first; unknown last.
    ReleaseYear,
}

impl SortOrder {
    pub const ALL: [SortOrder; 5] = [
        SortOrder::NameAsc,
        SortOrder::NameDesc,
        SortOrder::RecentlyAdded,
        SortOrder::FileSize,
        SortOrder::ReleaseYear,
    ];
    /// Label of the sort control: "Name A-Z", "Name Z-A", "Recently added", "File size", "Release year".
    pub fn label(self) -> &'static str {
        match self {
            SortOrder::NameAsc => "Name A-Z",
            SortOrder::NameDesc => "Name Z-A",
            SortOrder::RecentlyAdded => "Recently added",
            SortOrder::FileSize => "File size",
            SortOrder::ReleaseYear => "Release year",
        }
    }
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
    selected: RangeSelection<i64>,
    filter: GalleryFilter,
    sort: SortOrder,
}

/// `wanted` empty = no filter; else the rom must carry at least one of the wanted values.
fn any_match(have: &[String], wanted: &[String]) -> bool {
    wanted.is_empty() || wanted.iter().any(|w| have.iter().any(|h| h == w))
}

/// Larger first, `None` after every `Some`.
fn desc_none_last<T: Ord>(a: &Option<T>, b: &Option<T>) -> std::cmp::Ordering {
    match (a, b) {
        (Some(x), Some(y)) => y.cmp(x),
        (Some(_), None) => std::cmp::Ordering::Less,
        (None, Some(_)) => std::cmp::Ordering::Greater,
        (None, None) => std::cmp::Ordering::Equal,
    }
}

impl GalleryVm {
    pub fn new() -> Self {
        Self::default()
    }
    /// Replace the library; clears the selection.
    pub fn set_roms(&mut self, roms: Vec<Rom>, downloaded: impl IntoIterator<Item = i64>) {
        self.roms = roms;
        self.downloaded = downloaded.into_iter().collect();
        self.selected.reset();
    }
    pub fn sort(&self) -> SortOrder {
        self.sort
    }
    /// Changes the order of `visible()` and of shift-click ranges.
    pub fn set_sort(&mut self, sort: SortOrder) {
        self.sort = sort;
    }
    /// Distinct region names of the loaded library, sorted (filter chips). Same for languages and tags.
    pub fn available_regions(&self) -> Vec<String> {
        self.distinct(|r| &r.regions)
    }
    pub fn available_languages(&self) -> Vec<String> {
        self.distinct(|r| &r.languages)
    }
    pub fn available_tags(&self) -> Vec<String> {
        self.distinct(|r| &r.tags)
    }
    fn distinct(&self, field: impl Fn(&Rom) -> &Vec<String>) -> Vec<String> {
        let set: BTreeSet<&String> = self.roms.iter().flat_map(|r| field(r).iter()).collect();
        set.into_iter().cloned().collect()
    }
    /// Roms passing the filter, in `sort` order.
    fn ordered(&self) -> Vec<&Rom> {
        let mut v: Vec<&Rom> = self.roms.iter().filter(|r| self.passes(r)).collect();
        let name = |r: &Rom| r.name.to_lowercase();
        // Stable sorts; ties fall back to name A-Z. `None` always sorts last.
        v.sort_by(|a, b| {
            match self.sort {
                SortOrder::NameAsc => name(a).cmp(&name(b)),
                SortOrder::NameDesc => name(b).cmp(&name(a)),
                SortOrder::RecentlyAdded => desc_none_last(&a.created_at, &b.created_at),
                SortOrder::FileSize => desc_none_last(&a.fs_size_bytes, &b.fs_size_bytes),
                SortOrder::ReleaseYear => desc_none_last(&a.release_year, &b.release_year),
            }
            .then_with(|| name(a).cmp(&name(b)))
        });
        v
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
    /// Tiles passing the filter, in `sort` order.
    pub fn visible(&self) -> Vec<Tile> {
        self.ordered().into_iter().map(|r| self.tile(r)).collect()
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
    /// Toggle one rom's selection. Returns the new selected state. Unknown ids stay unselected.
    pub fn toggle(&mut self, rom_id: i64) -> bool {
        self.click(rom_id, false)
    }
    /// Checkbox click (Python `_on_toggle`), see [`RangeSelection::click`]. Ranges span the
    /// *visible* tiles only. Returns the new state of `rom_id`; unknown ids stay unselected.
    pub fn click(&mut self, rom_id: i64, shift: bool) -> bool {
        if !self.knows(rom_id) {
            return false;
        }
        let order: Vec<i64> = self.ordered().into_iter().map(|r| r.id).collect();
        self.selected.click(rom_id, shift, &order, |_| false)
    }
    /// Shift key went up: the next shift-click starts a new range.
    pub fn shift_released(&mut self) {
        self.selected.shift_released();
    }
    pub fn is_selected(&self, rom_id: i64) -> bool {
        self.selected.contains(&rom_id)
    }
    /// Selected roms across all platforms (not only visible ones), library order.
    pub fn selected_roms(&self) -> Vec<Rom> {
        self.roms
            .iter()
            .filter(|r| self.selected.contains(&r.id))
            .cloned()
            .collect()
    }
    pub fn selection_count(&self) -> usize {
        self.selected.len()
    }
    pub fn clear_selection(&mut self) {
        self.selected.clear();
    }
    /// Select every currently visible rom (keeps selections on other platforms).
    pub fn select_visible(&mut self) {
        let ids: Vec<i64> = self.roms.iter().filter(|r| self.passes(r)).map(|r| r.id).collect();
        for id in ids {
            self.selected.set(id, true);
        }
    }
    /// True when there is at least one visible rom and all of them are selected.
    pub fn all_visible_selected(&self) -> bool {
        let mut any = false;
        for r in self.roms.iter().filter(|r| self.passes(r)) {
            if !self.selected.contains(&r.id) {
                return false;
            }
            any = true;
        }
        any
    }
    pub fn is_downloaded(&self, rom_id: i64) -> bool {
        self.downloaded.contains(&rom_id)
    }
    /// Mark after a finished download (ribbon appears without reload).
    pub fn mark_downloaded(&mut self, rom_id: i64) {
        self.downloaded.insert(rom_id);
    }
    /// Unmark after roms were removed from the local library (ribbon goes away without reload).
    pub fn mark_removed(&mut self, rom_ids: &[i64]) {
        for id in rom_ids {
            self.downloaded.remove(id);
        }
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

/// Columns for a gallery in a window `window_w` px wide. While the detail panel is shown it takes
/// `PANEL_W` off the right, so the grid must fit in what is left.
pub fn gallery_columns(window_w: f32, panel_open: bool) -> usize {
    columns_for_width(if panel_open {
        window_w - super::detail::PANEL_W
    } else {
        window_w
    })
}

/// Rows needed for `count` tiles at `cols` columns.
pub fn rows_for(count: usize, cols: usize) -> usize {
    count.div_ceil(cols.max(1))
}

/// What the gallery shows when the library load fails.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoadFailure {
    /// App not set up (no URL or token): empty state with setup actions, no toast.
    NotConfigured,
    /// Configured but the load failed: inline error with Retry, plus a toast.
    Error(String),
}

/// Decide empty state vs error. `should_auto_launch` is the shell's "connection incomplete" rule.
pub fn classify_load_failure(settings: &romhop_core::config::Settings, has_token: bool, error: &str) -> LoadFailure {
    if super::wizard::should_auto_launch(settings, has_token) {
        LoadFailure::NotConfigured
    } else {
        LoadFailure::Error(error.to_string())
    }
}

#[cfg(test)]
mod load_failure_tests {
    use super::*;
    use romhop_core::config::{Settings, default_settings};

    #[test]
    fn missing_url_or_token_is_not_configured() {
        let empty = default_settings();
        assert_eq!(classify_load_failure(&empty, true, "boom"), LoadFailure::NotConfigured);
        let url = Settings {
            romm_url: "http://x".into(),
            ..default_settings()
        };
        assert_eq!(classify_load_failure(&url, false, "boom"), LoadFailure::NotConfigured);
    }

    #[test]
    fn configured_failure_is_an_error() {
        let url = Settings {
            romm_url: "http://x".into(),
            ..default_settings()
        };
        assert_eq!(
            classify_load_failure(&url, true, "boom"),
            LoadFailure::Error("boom".into())
        );
    }
}

#[cfg(test)]
mod width_tests {
    use super::*;

    #[test]
    fn panel_takes_space_from_the_grid() {
        let w = 1200.;
        assert!(gallery_columns(w, true) < gallery_columns(w, false));
        assert_eq!(gallery_columns(w, false), columns_for_width(w));
        assert_eq!(gallery_columns(w, true), columns_for_width(w - 320.));
    }

    #[test]
    fn grid_never_wider_than_space_left() {
        for w in [300., 700., 1024., 1200., 1920.] {
            let cols = gallery_columns(w, true);
            let used = 2. * PAD + cols as f32 * TILE_W + (cols - 1) as f32 * GAP;
            assert!(cols == 1 || used <= w - 320., "w={w} cols={cols}");
        }
    }

    #[test]
    fn tiny_window_still_one_column() {
        assert_eq!(gallery_columns(100., true), 1);
    }
}
