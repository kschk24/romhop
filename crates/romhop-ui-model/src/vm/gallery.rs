//! Gallery view-model (unit gallery-sync, TASK-072.02). Checklist: Python tests/test_gui_views.py,
//! test_gui_filter_bar.py, test_gui_covers.py (state parts). Selection is global: it survives
//! platform/filter switches and spans all platforms; `set_roms` clears it.
use std::collections::BTreeSet;

use romhop_core::Rom;

use super::busy::BusyState;
use super::selection::RangeSelection;

/// Filter bar state. Empty `search` = no text filter (case-insensitive substring of the name);
/// `platform` = RomM slug; `regions`/`languages` match any of the rom's values (empty = no filter).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GalleryFilter {
    pub search: String,
    pub platform: Option<String>,
    pub downloaded_only: bool,
    pub regions: Vec<String>,
    pub languages: Vec<String>,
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
    /// Menu row: "Name A–Z", "Name Z–A", "Recently added", "File size", "Release year".
    pub fn label(self) -> &'static str {
        match self {
            SortOrder::NameAsc => "Name A–Z",
            SortOrder::NameDesc => "Name Z–A",
            SortOrder::RecentlyAdded => "Recently added",
            SortOrder::FileSize => "File size",
            SortOrder::ReleaseYear => "Release year",
        }
    }
    /// Label of the closed sort control; the narrow layouts drop the "Sort:".
    pub fn control_label(self, narrow: bool) -> String {
        if narrow {
            self.label().into()
        } else {
            format!("Sort: {}", self.label())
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
    /// Replace the library; selected games that are still there stay selected.
    pub fn set_roms(&mut self, roms: Vec<Rom>, downloaded: impl IntoIterator<Item = i64>) {
        self.roms = roms;
        self.downloaded = downloaded.into_iter().collect();
        let kept: Vec<i64> = self
            .roms
            .iter()
            .map(|r| r.id)
            .filter(|id| self.selected.contains(id))
            .collect();
        self.selected.reset();
        for id in kept {
            self.selected.set(id, true);
        }
    }
    pub fn sort(&self) -> SortOrder {
        self.sort
    }
    /// Changes the order of `visible()` and of shift-click ranges.
    pub fn set_sort(&mut self, sort: SortOrder) {
        self.sort = sort;
    }
    /// Distinct region names of the loaded library, sorted (filter chips). Same for languages.
    pub fn available_regions(&self) -> Vec<String> {
        self.distinct(|r| &r.regions)
    }
    pub fn available_languages(&self) -> Vec<String> {
        self.distinct(|r| &r.languages)
    }
    /// [`Self::available_regions`] with the number of roms that carry each value (menu rows).
    pub fn region_counts(&self) -> Vec<(String, usize)> {
        self.value_counts(|r| &r.regions)
    }
    pub fn language_counts(&self) -> Vec<(String, usize)> {
        self.value_counts(|r| &r.languages)
    }
    fn value_counts(&self, field: impl Fn(&Rom) -> &Vec<String>) -> Vec<(String, usize)> {
        let mut counts = std::collections::BTreeMap::<&String, usize>::new();
        for v in self.roms.iter().flat_map(|r| field(r).iter()) {
            *counts.entry(v).or_default() += 1;
        }
        counts.into_iter().map(|(v, n)| (v.clone(), n)).collect()
    }
    /// Number of roms in the library, filtered or not.
    pub fn total(&self) -> usize {
        self.roms.len()
    }
    /// Drop the search text and every filter. Sort and selection stay.
    pub fn clear_filters(&mut self) {
        self.filter = GalleryFilter::default();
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

/// Smallest tile; tiles grow from here so a row fills the panel.
pub const TILE_W: f32 = 150.;
/// In a cover's box while there is no picture.
pub const NO_COVER: &str = "No cover";
pub const COVER_LOADING: &str = "Loading\u{2026}";

/// Checkbox and name under the cover.
pub const LABEL_H: f32 = 32.;
/// Cached cover size: sharp up to a 300 px tile.
pub const THUMB_W: f32 = 300.;
pub const THUMB_H: f32 = 400.;
pub const GAP: f32 = 12.;
pub const PAD: f32 = 16.;

/// Columns that fit a viewport `width` px wide (outer `PAD` each side, `GAP` between); at least 1.
pub fn columns_for_width(width: f32) -> usize {
    // n tiles need n*TILE_W + (n-1)*GAP <= usable. Negative/NaN saturate to 0 via `as`; max(1) floors.
    let usable = width - 2. * PAD;
    (((usable + GAP) / (TILE_W + GAP)).floor() as usize).max(1)
}

/// Tile size and columns (spec §6.2).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Grid {
    pub cols: usize,
    pub tile_w: f32,
}

impl Grid {
    /// 3:4 covers.
    pub fn cover_h(self) -> f32 {
        self.tile_w * 4. / 3.
    }
    /// One row with the gap above it.
    pub fn row_h(self) -> f32 {
        self.cover_h() + LABEL_H + GAP
    }
}

/// The grid for a window `window_w` px wide: it lives in the main content panel, which is narrower
/// while the detail panel is shown.
pub fn grid(window_w: f32, panel_open: bool) -> Grid {
    let width = super::layout::main_width(window_w, panel_open);
    let cols = columns_for_width(width);
    let tile_w = ((width - 2. * PAD - (cols - 1) as f32 * GAP) / cols as f32).max(0.);
    Grid { cols, tile_w }
}

/// A key that moves the grid cursor (spec §6.4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GridMove {
    Left,
    Right,
    Up,
    Down,
    Home,
    End,
    PageUp,
    PageDown,
}

/// The new cursor in `len` tiles laid out in rows of `cols`, `page_rows` rows per screen.
pub fn grid_move(cursor: usize, len: usize, cols: usize, page_rows: usize, dir: GridMove) -> usize {
    let Some(last) = len.checked_sub(1) else {
        return 0;
    };
    let cursor = cursor.min(last);
    let cols = cols.max(1);
    // Rows down, staying in the column; a shorter last row takes its last tile.
    let down = |rows: usize| {
        let steps = rows.min(last / cols - cursor / cols);
        (cursor + steps * cols).min(last)
    };
    let up = |rows: usize| cursor - rows.min(cursor / cols) * cols;
    match dir {
        GridMove::Left => cursor.saturating_sub(1),
        GridMove::Right => (cursor + 1).min(last),
        GridMove::Up => up(1),
        GridMove::Down => down(1),
        GridMove::Home => 0,
        GridMove::End => last,
        GridMove::PageUp => up(page_rows.max(1)),
        GridMove::PageDown => down(page_rows.max(1)),
    }
}

/// Where the cursor is after the list changed: on the same game, else on the first tile.
pub fn cursor_index(mut ids: impl Iterator<Item = i64>, id: Option<i64>) -> usize {
    ids.position(|x| Some(x) == id).unwrap_or(0)
}

/// Rows needed for `count` tiles at `cols` columns.
pub fn rows_for(count: usize, cols: usize) -> usize {
    count.div_ceil(cols.max(1))
}

/// Filter rows and states (spec §6.1, §6.5). Padding around the rows, gap between the two.
pub const FILTER_TOP: f32 = 14.;
pub const FILTER_SIDE: f32 = 16.;
pub const FILTER_GAP: f32 = 8.;
/// Region and language dropdowns, and the "Filters" menu trigger.
pub const VALUES_W: f32 = 144.;
/// "Filters" menu: its label column and its dropdowns.
pub const MENU_LABEL_W: f32 = 88.;
pub const MENU_DROP_W: f32 = 164.;
/// Widest line of an empty or error state.
pub const STATE_TEXT_W: f32 = 400.;

/// Which filters sit in row 1; the rest are in the "Filters" menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilterLayout {
    /// Every filter in the row.
    Full,
    /// Platform in the row.
    Mid,
    /// Only the search field.
    Narrow,
}

impl FilterLayout {
    /// From the inner width of the main panel (the panel minus `FILTER_SIDE` on each side).
    pub fn for_inner_width(inner: f32) -> Self {
        if inner >= 720. {
            Self::Full
        } else if inner >= 480. {
            Self::Mid
        } else {
            Self::Narrow
        }
    }
    pub fn for_window(window_w: f32, panel_open: bool) -> Self {
        Self::for_inner_width(super::layout::main_width(window_w, panel_open) - 2. * FILTER_SIDE)
    }
    /// Short labels: "Clear", sort without "Sort:", only the selected count.
    pub fn narrow(self) -> bool {
        self != Self::Full
    }
    pub fn platform_w(self) -> f32 {
        if self == Self::Full { 176. } else { 140. }
    }
    pub fn sort_w(self) -> f32 {
        if self == Self::Full { 176. } else { 116. }
    }
    pub fn clear_selection_label(self) -> &'static str {
        if self.narrow() { "Clear" } else { "Clear selection" }
    }
    /// Filters in the "Filters" menu that are set: platform, regions, languages and "Downloaded
    /// only" count one each; the search text never counts.
    pub fn menu_active(self, f: &GalleryFilter) -> usize {
        let hidden = [
            self == Self::Narrow && f.platform.is_some(),
            self != Self::Full && !f.regions.is_empty(),
            self != Self::Full && !f.languages.is_empty(),
            self != Self::Full && f.downloaded_only,
        ];
        hidden.into_iter().filter(|h| *h).count()
    }
}

pub fn filters_label(active: usize) -> String {
    if active == 0 {
        "Filters".into()
    } else {
        format!("Filters ({active})")
    }
}

/// "412 games", "38 of 412 games", "412 games · 3 selected"; narrow with a selection "3 selected".
pub fn count_text(total: usize, visible: usize, selected: usize, narrow: bool) -> String {
    if narrow && selected > 0 {
        return format!("{selected} selected");
    }
    let noun = if total == 1 { "game" } else { "games" };
    let games = if visible == total {
        format!("{total} {noun}")
    } else {
        format!("{visible} of {total} {noun}")
    };
    if selected > 0 {
        format!("{games} · {selected} selected")
    } else {
        games
    }
}

/// Closed region/language control in the row: "Regions", "Regions (2)".
pub fn values_label(name: &str, selected: &[String]) -> String {
    match selected.len() {
        0 => name.into(),
        n => format!("{name} ({n})"),
    }
}

/// The same control inside the "Filters" menu, where the name stands beside it.
pub fn menu_values_label(selected: &[String]) -> String {
    match selected {
        [] => "All".into(),
        [one] => one.clone(),
        more => format!("{} selected", more.len()),
    }
}

pub const ALL_PLATFORMS: &str = "All platforms";

/// Platform menu rows `(slug, label, count)`: "All platforms" first, then by display name.
pub fn platform_options(
    counts: Vec<(String, usize)>,
    name: impl Fn(&str) -> String,
) -> Vec<(Option<String>, String, usize)> {
    let total = counts.iter().map(|(_, n)| n).sum();
    let mut rows: Vec<_> = counts
        .into_iter()
        .map(|(slug, n)| {
            let label = name(&slug);
            (Some(slug), label, n)
        })
        .collect();
    rows.sort_by_key(|(_, label, _)| label.to_lowercase());
    rows.insert(0, (None, ALL_PLATFORMS.into(), total));
    rows
}

/// What the gallery panel shows under (or instead of) the filter rows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GalleryPanel {
    Grid,
    /// First load or scan with nothing to show yet; the busy line carries the text.
    Blank,
    NotConnected,
    LoadFailed(String),
    /// RomM has no games.
    Empty,
    NoMatch,
}

impl GalleryPanel {
    pub fn select(busy: &BusyState, total: usize, visible: usize) -> Self {
        match busy {
            BusyState::NotConfigured => Self::NotConnected,
            BusyState::Error(e) => Self::LoadFailed(e.clone()),
            BusyState::Loading | BusyState::Scanning if total == 0 => Self::Blank,
            _ if total == 0 => Self::Empty,
            _ if visible == 0 => Self::NoMatch,
            _ => Self::Grid,
        }
    }

    pub fn shows_filters(&self) -> bool {
        !matches!(self, Self::NotConnected | Self::LoadFailed(_) | Self::Empty)
    }

    /// Bold line, sentence and buttons of an empty or error state; `None` for grid and blank.
    /// `filter` and `platform` (display name) are read for [`Self::NoMatch`].
    pub fn message(&self, filter: &GalleryFilter, platform: Option<&str>) -> Option<StateMessage> {
        use StateAction::*;
        let (title, body, actions): (_, String, &'static [StateAction]) = match self {
            Self::Grid | Self::Blank => return None,
            Self::NotConnected => (
                "Not connected to RomM yet",
                "Set up the connection to see your games here.".into(),
                &[RunWizard, OpenSettings],
            ),
            Self::LoadFailed(reason) => (
                "Library not loaded",
                format!(
                    "{}. Check the connection, then try again.",
                    reason.trim_end().trim_end_matches('.')
                ),
                &[TryAgain, OpenSettings],
            ),
            Self::Empty => (
                "No games in RomM yet",
                "Upload local games, or add some in RomM and scan it there.".into(),
                &[UploadLocal],
            ),
            Self::NoMatch => ("No games match", no_match_body(filter, platform), &[ClearFilters]),
        };
        Some(StateMessage {
            title,
            body,
            error: matches!(self, Self::LoadFailed(_)),
            actions,
        })
    }
}

fn no_match_body(filter: &GalleryFilter, platform: Option<&str>) -> String {
    let search = filter.search.trim();
    let search = (!search.is_empty()).then(|| format!(" for “{search}”"));
    let platform = platform.map(|p| format!(" in {p}"));
    if search.is_none() && platform.is_none() {
        return "No game fits these filters.".into();
    }
    format!(
        "Nothing found{}{}.",
        search.unwrap_or_default(),
        platform.unwrap_or_default()
    )
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StateMessage {
    pub title: &'static str,
    pub body: String,
    /// The title is drawn as an error.
    pub error: bool,
    pub actions: &'static [StateAction],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StateAction {
    RunWizard,
    OpenSettings,
    TryAgain,
    UploadLocal,
    ClearFilters,
}

impl StateAction {
    pub fn label(self) -> &'static str {
        match self {
            Self::RunWizard => "Run setup wizard",
            Self::OpenSettings => "Open Settings",
            Self::TryAgain => "Try again",
            Self::UploadLocal => "Upload local games",
            Self::ClearFilters => "Clear filters",
        }
    }
    pub fn primary(self) -> bool {
        matches!(self, Self::RunWizard | Self::UploadLocal | Self::ClearFilters)
    }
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
