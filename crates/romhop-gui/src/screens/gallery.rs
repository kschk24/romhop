//! Screen `gallery`. Shape and rules: see `crate` docs. View-model: `romhop_ui_model::vm::gallery`.
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui::{
    AnyElement, App, Bounds, ClickEvent, Context, Entity, FocusHandle, Focusable, FontWeight, Global, IntoElement,
    KeyBinding, KeyDownEvent, ModifiersChangedEvent, MouseDownEvent, ObjectFit, Pixels, Render, Role, ScrollStrategy,
    SharedString, Subscription, UniformListScrollHandle, Window, actions, anchored, canvas, deferred, div, img,
    prelude::*, px, uniform_list,
};
use romhop_ui_model::vm::busy;
use romhop_ui_model::vm::gallery::{
    FILTER_GAP, FILTER_SIDE, FILTER_TOP, FilterLayout, GAP, GalleryFilter, GalleryPanel, GalleryVm, Grid, GridMove,
    LABEL_H, LoadFailure, MENU_DROP_W, MENU_LABEL_W, PAD, STATE_TEXT_W, SortOrder, StateAction, StateMessage, Tile,
    VALUES_W, classify_load_failure, count_text, cursor_index, filters_label, grid, grid_move, menu_values_label,
    platform_options, rows_for, values_label,
};
use romhop_ui_model::vm::motion::{self, LayoutChange, Placed, Shift, Transition};
use romhop_ui_model::{ActivityEvent, ActivityKind, AppEvent, BusyKind, DialogRequest, DownloadEvent, Rom, Route};

use crate::Ui;
use crate::covers::{CoverLoader, CoverState, DEFAULT_MEM_BUDGET, ThumbDisk};
use crate::screens::detail::DetailPanel;
use crate::theme::{text_root, theme};
use crate::widgets::busy::busy_indicator;
use crate::widgets::focus::ring;
use crate::widgets::glyph::{Icon, icon, icon_stroked};
use crate::widgets::text_input::{TextInput, TextInputEvent};
use crate::widgets::tooltip::{tooltip, truncated};
use crate::widgets::{Button, Checkbox, DropItem, Dropdown, Picked, Scrollable as _, Scrollbar};

/// Cover worker threads (memory budget: `covers::DEFAULT_MEM_BUDGET`, thumbnails also persist on disk).
const COVER_THREADS: usize = 8;

actions!(gallery_filters, [CloseFilters]);

const FILTERS_CONTEXT: &str = "GalleryFilters";

struct KeysBound;
impl Global for KeysBound {}

fn bind_keys(cx: &mut App) {
    if cx.has_global::<KeysBound>() {
        return;
    }
    cx.set_global(KeysBound);
    cx.bind_keys([KeyBinding::new("escape", CloseFilters, Some(FILTERS_CONTEXT))]);
}

/// The "Filters" menu of the narrower layouts: a panel under its trigger that holds the filters
/// which do not fit row 1.
struct FiltersMenu {
    open: bool,
    /// The trigger, a tab stop.
    trigger: FocusHandle,
    /// The panel itself, when none of its dropdowns can take the focus.
    panel: FocusHandle,
    /// Where the trigger was last painted: a press on it must not count as "outside".
    bounds: Bounds<Pixels>,
}

/// Menu choices of the loaded library, recomputed with it (not per frame).
#[derive(Default)]
struct Options {
    platforms: Vec<(Option<String>, String, usize)>,
    regions: Vec<(String, usize)>,
    languages: Vec<(String, usize)>,
}

/// Virtualized cover grid + filter bar (uses `widgets::text_input` for search, `covers::CoverLoader`). Emits `SelectionChanged` and `RomFocused`; handles `LibraryLoaded`, `Download(ItemFinished)` (ribbon). Loads the library via `run_bg(services.library.list_roms)` on construction and emits `LibraryLoaded`.
pub struct GalleryView {
    pub ui: Ui,
    vm: GalleryVm,
    /// Filtered tiles, recomputed on every model change (not per frame).
    tiles: Vec<Tile>,
    /// Platform slug -> display name (filled off-thread after each load).
    platform_names: HashMap<String, String>,
    search: Entity<TextInput>,
    platform_menu: Entity<Dropdown>,
    region_menu: Entity<Dropdown>,
    language_menu: Entity<Dropdown>,
    sort_menu: Entity<Dropdown>,
    filters: FiltersMenu,
    options: Options,
    covers: Arc<CoverLoader>,
    loading: bool,
    /// A scan runs elsewhere (Settings button, wizard): `Busy { Scanning }`.
    scanning: bool,
    error: Option<String>,
    /// The cached list is shown and the server's is still on its way.
    refreshing: bool,
    /// Load failed because RomM URL/token are missing: show the setup empty state.
    not_configured: bool,
    shift_down: bool,
    /// The grid is one tab stop; the cursor follows the game, not the position.
    grid_focus: FocusHandle,
    scroll: UniformListScrollHandle,
    cursor_id: Option<i64>,
    /// Scroll the cursor's row into view on the next render.
    reveal: bool,
    /// What changed the layout since the last paint, if anything that may animate did.
    cause: Option<LayoutChange>,
    /// The tiles as last painted: where the next transition starts.
    painted: Vec<Placed>,
    /// The running transition and its start.
    moving: Option<(Transition, Instant)>,
    /// Detail panel is showing: it takes `PANEL_W` off the right of the window.
    panel_open: bool,
    /// `(romm_url, roms_root)` the library was loaded with; a `SettingsSaved` that changes it reloads.
    library_key: (String, std::path::PathBuf),
    _subs: Vec<Subscription>,
}

impl GalleryView {
    pub fn new(ui: Ui, cx: &mut Context<Self>) -> Self {
        let search = cx.new(|cx| TextInput::search(cx, "Search games"));
        let sub = cx.subscribe(&search, |this: &mut Self, _, ev: &TextInputEvent, cx| {
            let (TextInputEvent::Changed(text) | TextInputEvent::Submitted(text)) = ev;
            let filter = GalleryFilter {
                search: text.clone(),
                ..this.vm.filter().clone()
            };
            this.set_filter(filter, cx);
        });
        bind_keys(cx);
        let mut subs = vec![sub];
        let platform_menu = cx.new(|cx| Dropdown::new(cx, FilterLayout::Full.platform_w()));
        subs.push(cx.subscribe(&platform_menu, |this: &mut Self, _, p: &Picked, cx| {
            let Some((slug, ..)) = this.options.platforms.get(p.0) else {
                return;
            };
            let filter = GalleryFilter {
                platform: slug.clone(),
                ..this.vm.filter().clone()
            };
            this.set_filter(filter, cx);
        }));
        let region_menu = cx.new(|cx| Dropdown::new(cx, VALUES_W));
        subs.push(cx.subscribe(&region_menu, |this: &mut Self, _, p: &Picked, cx| {
            if let Some((value, _)) = this.options.regions.get(p.0).cloned() {
                this.toggle_value(value, |f| &mut f.regions, cx);
            }
        }));
        let language_menu = cx.new(|cx| Dropdown::new(cx, VALUES_W));
        subs.push(cx.subscribe(&language_menu, |this: &mut Self, _, p: &Picked, cx| {
            if let Some((value, _)) = this.options.languages.get(p.0).cloned() {
                this.toggle_value(value, |f| &mut f.languages, cx);
            }
        }));
        let sort_menu = cx.new(|cx| Dropdown::new(cx, FilterLayout::Full.sort_w()));
        subs.push(cx.subscribe(&sort_menu, |this: &mut Self, _, p: &Picked, cx| {
            if let Some(sort) = SortOrder::ALL.get(p.0) {
                this.set_sort(*sort, cx);
            }
        }));
        let filters = FiltersMenu {
            open: false,
            trigger: cx.focus_handle().tab_stop(true),
            panel: cx.focus_handle(),
            bounds: Bounds::default(),
        };
        let settings_at_start = ui.services.settings.load();
        let covers = Arc::new(CoverLoader::with_options(
            ui.services.library.clone(),
            COVER_THREADS,
            DEFAULT_MEM_BUDGET,
            Some(ThumbDisk::new(romhop_ui_model::thumbs_dir())),
        ));
        let this = Self {
            ui,
            vm: GalleryVm::new(),
            tiles: Vec::new(),
            platform_names: HashMap::new(),
            search,
            platform_menu,
            region_menu,
            language_menu,
            sort_menu,
            filters,
            options: Options::default(),
            covers,
            loading: true,
            scanning: false,
            error: None,
            refreshing: false,
            not_configured: false,
            shift_down: false,
            grid_focus: cx.focus_handle().tab_stop(true),
            scroll: UniformListScrollHandle::new(),
            cursor_id: None,
            reveal: false,
            cause: None,
            painted: Vec::new(),
            moving: None,
            panel_open: false,
            library_key: ui_settings_key(&settings_at_start),
            _subs: subs,
        };
        this.poll_covers(cx);
        this.load_cached_then_reload(cx);
        this
    }

    /// First load only: show the last known list at once, then ask the server.
    fn load_cached_then_reload(&self, cx: &mut Context<Self>) {
        let library = self.ui.services.library.clone();
        crate::run_bg(
            cx,
            move || {
                library.cached_roms().map(|roms| {
                    let downloaded: Vec<i64> = library.downloaded_ids(&roms).into_iter().collect();
                    (roms, downloaded)
                })
            },
            |this, cached, cx| {
                if let Some((roms, downloaded)) = cached {
                    this.refreshing = true;
                    this.ui.events.emit(AppEvent::LibraryLoaded { roms, downloaded });
                }
                this.reload(cx);
            },
        );
    }

    /// Fetch the library off-thread, then broadcast `LibraryLoaded` (this view and the download bar).
    pub fn reload(&self, cx: &mut Context<Self>) {
        self.ui.events.emit(AppEvent::Busy {
            kind: BusyKind::LoadingLibrary,
            active: true,
        });
        let library = self.ui.services.library.clone();
        let settings = self.ui.services.settings.clone();
        crate::run_bg(
            cx,
            move || {
                library
                    .list_roms()
                    .map(|roms| {
                        let downloaded: Vec<i64> = library.downloaded_ids(&roms).into_iter().collect();
                        (roms, downloaded)
                    })
                    .map_err(|e| classify_load_failure(&settings.load(), settings.has_token(), &e.0))
            },
            |this, res, _cx| {
                // A cached grid on screen stays there if the server fails.
                let cached = std::mem::take(&mut this.refreshing);
                match res {
                    Ok((roms, downloaded)) => this.ui.events.emit(AppEvent::LibraryLoaded { roms, downloaded }),
                    Err(failure) => {
                        this.loading = false;
                        this.ui.events.emit(AppEvent::Busy {
                            kind: BusyKind::LoadingLibrary,
                            active: false,
                        });
                        match failure {
                            LoadFailure::NotConfigured => {
                                this.not_configured = true;
                                this.error = None;
                            }
                            LoadFailure::Error(msg) => {
                                this.not_configured = false;
                                this.error = (!cached).then(|| msg.clone());
                                this.ui.events.emit(AppEvent::LibraryFailed(msg.clone()));
                                this.ui
                                    .events
                                    .activity(ActivityKind::Error, format!("Library load failed: {msg}"));
                            }
                        }
                    }
                }
            },
        );
    }

    /// Repaint when cover loads finish. Stops once the view is gone.
    fn poll_covers(&self, cx: &mut Context<Self>) {
        let covers = self.covers.clone();
        let events = self.ui.events.clone();
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_millis(80)).await;
                let ready = !covers.poll_ready().is_empty();
                if let Some(msg) = covers.take_first_error() {
                    events.emit(AppEvent::Activity(ActivityEvent::new(ActivityKind::Error, msg)));
                }
                let alive = this
                    .update(cx, |_, cx| {
                        if ready {
                            cx.notify();
                        }
                    })
                    .is_ok();
                if !alive {
                    break;
                }
            }
        })
        .detach();
    }

    /// Follow the detail panel's visibility so the column count excludes the space it takes.
    pub fn watch_detail(&mut self, detail: &Entity<DetailPanel>, cx: &mut Context<Self>) {
        self.panel_open = detail.read(cx).is_open();
        let sub = cx.observe(detail, |this, detail, cx| {
            let open = detail.read(cx).is_open();
            if open != this.panel_open {
                this.panel_open = open;
                this.cause = Some(LayoutChange::DetailPanel);
                cx.notify();
            }
        });
        self._subs.push(sub);
    }

    fn refresh(&mut self, cx: &mut Context<Self>) {
        self.tiles = self.vm.visible();
        self.options = Options {
            platforms: platform_options(self.vm.platforms(), |slug| self.platform_name(slug)),
            regions: self.vm.region_counts(),
            languages: self.vm.language_counts(),
        };
        cx.notify();
    }

    pub fn grid_focus(&self) -> FocusHandle {
        self.grid_focus.clone()
    }

    /// Puts the keyboard on the grid (tests).
    pub fn focus_grid(&self, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.grid_focus, cx);
    }

    /// Ids of the selected games (tests).
    pub fn selected_ids(&self) -> Vec<i64> {
        self.vm.selected_roms().iter().map(|r| r.id).collect()
    }

    /// The game under the keyboard cursor (tests).
    pub fn cursor_game(&self) -> Option<i64> {
        self.tiles.get(self.cursor()).map(|t| t.rom.id)
    }

    /// How far the grid is scrolled, in px (tests).
    pub fn scrolled(&self) -> f32 {
        f32::from(self.scroll.scrolled())
    }

    /// Current filter state (tests).
    pub fn filter(&self) -> &GalleryFilter {
        self.vm.filter()
    }

    /// The "Filters" menu is showing (tests).
    pub fn filters_open(&self) -> bool {
        self.filters.open
    }

    fn platform_name(&self, slug: &str) -> String {
        self.platform_names
            .get(slug)
            .cloned()
            .unwrap_or_else(|| slug.to_string())
    }

    fn toggle_value(
        &mut self,
        value: String,
        pick: fn(&mut GalleryFilter) -> &mut Vec<String>,
        cx: &mut Context<Self>,
    ) {
        let mut filter = self.vm.filter().clone();
        let list = pick(&mut filter);
        match list.iter().position(|x| *x == value) {
            Some(pos) => {
                list.remove(pos);
            }
            None => list.push(value),
        }
        self.set_filter(filter, cx);
    }

    fn clear_filters(&mut self, cx: &mut Context<Self>) {
        self.covers.cancel_pending();
        self.search.update(cx, |s, cx| s.set_text("", cx));
        self.vm.clear_filters();
        self.cause = Some(LayoutChange::Filter);
        self.refresh(cx);
    }

    fn set_filter(&mut self, filter: GalleryFilter, cx: &mut Context<Self>) {
        self.reveal = self.cursor_id.is_some();
        if &filter == self.vm.filter() {
            return;
        }
        self.cause = Some(if filter.platform != self.vm.filter().platform {
            // Tiles of the old platform left the view: their queued loads are wasted work.
            self.covers.cancel_pending();
            LayoutChange::Platform
        } else if filter.search != self.vm.filter().search {
            LayoutChange::Search
        } else {
            LayoutChange::Filter
        });
        self.vm.set_filter(filter);
        self.refresh(cx);
    }

    fn emit_selection(&self) {
        self.ui.events.emit(AppEvent::SelectionChanged(self.vm.selected_roms()));
    }

    fn on_check(&mut self, rom_id: i64, shift: bool, cx: &mut Context<Self>) {
        self.vm.click(rom_id, shift);
        self.emit_selection();
        self.refresh(cx);
    }

    fn on_modifiers(&mut self, ev: &ModifiersChangedEvent) {
        let shift = ev.modifiers.shift;
        if self.shift_down && !shift {
            self.vm.shift_released();
        }
        self.shift_down = shift;
    }

    pub fn on_event(&mut self, event: &AppEvent, cx: &mut Context<Self>) {
        match event {
            AppEvent::LibraryLoaded { roms, downloaded } => {
                // Still busy after the cached list: the server has not answered yet.
                self.loading = self.refreshing;
                self.error = None;
                self.not_configured = false;
                self.ui.events.emit(AppEvent::Busy {
                    kind: BusyKind::LoadingLibrary,
                    active: self.refreshing,
                });
                self.vm.set_roms(roms.clone(), downloaded.iter().copied());
                // Drop a platform filter whose platform vanished from the new library.
                let platforms = self.vm.platforms();
                let mut filter = self.vm.filter().clone();
                if filter
                    .platform
                    .as_ref()
                    .is_some_and(|p| !platforms.iter().any(|(s, _)| s == p))
                {
                    filter.platform = None;
                    self.vm.set_filter(filter);
                }
                self.prune_filter_values();
                self.load_platform_names(platforms.into_iter().map(|(s, _)| s).collect(), cx);
                self.emit_selection();
                self.refresh(cx);
            }
            AppEvent::SettingsSaved(s) => {
                let key = ui_settings_key(s);
                if key != self.library_key || self.not_configured || self.error.is_some() {
                    self.library_key = key;
                    self.loading = true;
                    self.reload(cx);
                }
            }
            AppEvent::Busy {
                kind: BusyKind::Scanning,
                active,
            } => {
                if self.scanning != *active {
                    self.scanning = *active;
                    cx.notify();
                }
            }
            AppEvent::Download(DownloadEvent::ItemFinished { rom_id, .. }) => {
                self.vm.mark_downloaded(*rom_id);
                self.refresh(cx);
            }
            AppEvent::LocalRemoved(ids) => {
                self.vm.mark_removed(ids);
                self.refresh(cx);
            }
            _ => {}
        }
    }

    /// Drop selected region/language/tag filter values that no longer exist after a reload.
    fn prune_filter_values(&mut self) {
        let keep = |sel: &[String], avail: Vec<String>| -> Vec<String> {
            sel.iter().filter(|v| avail.contains(v)).cloned().collect()
        };
        let f = self.vm.filter().clone();
        let pruned = GalleryFilter {
            regions: keep(&f.regions, self.vm.available_regions()),
            languages: keep(&f.languages, self.vm.available_languages()),
            ..f.clone()
        };
        if pruned != f {
            self.vm.set_filter(pruned);
        }
    }

    fn set_sort(&mut self, sort: SortOrder, cx: &mut Context<Self>) {
        self.reveal = self.cursor_id.is_some();
        if sort != self.vm.sort() {
            self.vm.set_sort(sort);
            self.cause = Some(LayoutChange::Sort);
            self.refresh(cx);
        }
    }

    fn load_platform_names(&self, slugs: Vec<String>, cx: &mut Context<Self>) {
        let library = self.ui.services.library.clone();
        crate::run_bg(
            cx,
            move || {
                slugs
                    .into_iter()
                    .map(|s| (library.platform_name(&s), s))
                    .map(|(n, s)| (s, n))
                    .collect::<HashMap<_, _>>()
            },
            |this, names, cx| {
                this.platform_names = names;
                this.refresh(cx);
            },
        );
    }

    fn platform_label(&self, rom: &Rom) -> String {
        self.platform_names
            .get(&rom.platform_slug)
            .cloned()
            .or_else(|| rom.platform_name.clone())
            .unwrap_or_else(|| rom.platform_slug.clone())
    }

    /// Put labels, rows and widths into the four dropdowns for this layout.
    fn sync_menus(&mut self, layout: FilterLayout, cx: &mut Context<Self>) {
        let filter = self.vm.filter().clone();
        let in_menu = |in_row: bool| !in_row;

        let platform_in_row = layout != FilterLayout::Narrow;
        let set = self
            .options
            .platforms
            .iter()
            .find(|(slug, ..)| *slug == filter.platform);
        let label = set.map(|(_, name, _)| name.clone()).unwrap_or_default();
        let items = self
            .options
            .platforms
            .iter()
            .map(|(slug, name, n)| DropItem::new(name.clone()).count(*n).checked(*slug == filter.platform))
            .collect();
        let width = if in_menu(platform_in_row) {
            MENU_DROP_W
        } else {
            layout.platform_w()
        };
        self.platform_menu.update(cx, |d, cx| {
            d.set_items(items, cx);
            d.set_label(label, filter.platform.is_some(), cx);
            d.set_width(width, cx);
        });

        let values_in_row = layout == FilterLayout::Full;
        for (menu, name, options, selected) in [
            (&self.region_menu, "Regions", &self.options.regions, &filter.regions),
            (
                &self.language_menu,
                "Languages",
                &self.options.languages,
                &filter.languages,
            ),
        ] {
            let label = if in_menu(values_in_row) {
                menu_values_label(selected)
            } else {
                values_label(name, selected)
            };
            let items = options
                .iter()
                .map(|(v, n)| {
                    DropItem::new(v.clone())
                        .count(*n)
                        .checkbox()
                        .checked(selected.contains(v))
                })
                .collect();
            let width = if in_menu(values_in_row) { MENU_DROP_W } else { VALUES_W };
            menu.update(cx, |d, cx| {
                d.set_items(items, cx);
                d.set_label(label, !selected.is_empty(), cx);
                d.set_width(width, cx);
            });
        }

        let sort = self.vm.sort();
        self.sort_menu.update(cx, |d, cx| {
            d.set_items(
                SortOrder::ALL
                    .iter()
                    .map(|s| DropItem::new(s.label()).checked(*s == sort))
                    .collect(),
                cx,
            );
            d.set_label(sort.control_label(layout.narrow()), sort != SortOrder::default(), cx);
            d.set_width(layout.sort_w(), cx);
        });
    }

    /// A dropdown whose label may be cut off: hovering shows all of it.
    fn with_tooltip(id: &'static str, text: String, menu: &Entity<Dropdown>) -> AnyElement {
        div()
            .id(id)
            .flex_none()
            .tooltip(tooltip(text))
            .child(menu.clone())
            .into_any_element()
    }

    fn platform_control(&self) -> AnyElement {
        match &self.vm.filter().platform {
            Some(slug) => Self::with_tooltip("platform-tip", self.platform_name(slug), &self.platform_menu),
            None => self.platform_menu.clone().into_any_element(),
        }
    }

    fn downloaded_checkbox(&self, surface: gpui::Rgba, cx: &mut Context<Self>) -> Checkbox {
        Checkbox::new("downloaded-only", self.vm.filter().downloaded_only)
            .label("Downloaded only")
            .on_surface(surface)
            .on_click(cx.listener(|this, _, _, cx| {
                let f = this.vm.filter().clone();
                this.set_filter(
                    GalleryFilter {
                        downloaded_only: !f.downloaded_only,
                        ..f
                    },
                    cx,
                );
            }))
    }

    fn open_filters(&mut self, layout: FilterLayout, window: &mut Window, cx: &mut Context<Self>) {
        self.filters.open = true;
        let first = if layout == FilterLayout::Narrow {
            Some(&self.platform_menu)
        } else if !self.options.regions.is_empty() {
            Some(&self.region_menu)
        } else if !self.options.languages.is_empty() {
            Some(&self.language_menu)
        } else {
            None
        };
        let focus = first.map_or_else(|| self.filters.panel.clone(), |d| d.focus_handle(cx));
        window.focus(&focus, cx);
        cx.notify();
    }

    fn close_filters(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.filters.open = false;
        window.focus(&self.filters.trigger, cx);
        cx.notify();
    }

    /// Trigger and, while open, the panel of the "Filters" menu.
    fn filters_control(&mut self, layout: FilterLayout, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let t = theme(cx);
        let active = layout.menu_active(self.vm.filter());
        let label: SharedString = filters_label(active).into();
        let open = self.filters.open;
        let ringed = self.filters.trigger.is_focused(window) && window.last_input_was_keyboard();
        let this = cx.entity();
        let trigger = div()
            .id("filters")
            .track_focus(&self.filters.trigger)
            .w(px(VALUES_W))
            .h(px(28.))
            .px(px(10.))
            .flex()
            .items_center()
            .gap_1()
            .rounded(px(t.radius_sm))
            .bg(if open { t.control_hover } else { t.control })
            .cursor_pointer()
            .hover(move |s| s.bg(t.control_hover))
            .when(ringed, |s| s.shadow(ring(&t, t.panel)))
            .role(Role::Button)
            .aria_label(label.clone())
            .aria_expanded(open)
            .on_click(cx.listener(move |this, _, window, cx| {
                if this.filters.open {
                    this.close_filters(window, cx);
                } else {
                    this.open_filters(layout, window, cx);
                }
            }))
            .children((active > 0).then(|| icon_stroked(Icon::Check, t.text, 2.)))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .when(active > 0, |s| s.font_weight(FontWeight::BOLD))
                    .child(label),
            )
            .child(icon(Icon::Down, t.text))
            .child(
                canvas(
                    move |bounds, _, cx| this.update(cx, |g, _| g.filters.bounds = bounds),
                    |_, _, _, _| (),
                )
                .absolute()
                .inset_0(),
            );
        let panel = open.then(|| {
            let row = |name: &'static str, control: AnyElement| {
                div()
                    .flex()
                    .items_center()
                    .child(
                        div()
                            .w(px(MENU_LABEL_W))
                            .flex_none()
                            .text_size(px(t.font_size_sm))
                            .text_color(t.text_dim)
                            .child(name),
                    )
                    .child(control)
            };
            let platform = (layout == FilterLayout::Narrow).then(|| row("Platform", self.platform_control()));
            let regions =
                (!self.options.regions.is_empty()).then(|| row("Regions", self.region_menu.clone().into_any_element()));
            let languages = (!self.options.languages.is_empty())
                .then(|| row("Languages", self.language_menu.clone().into_any_element()));
            let downloaded = self.downloaded_checkbox(t.raised, cx);
            let panel = text_root(div(), cx)
                .id("filters-panel")
                .track_focus(&self.filters.panel)
                .occlude()
                .mt(px(4.))
                .p(px(12.))
                .flex()
                .flex_col()
                .items_start()
                .gap(px(6.))
                .bg(t.raised)
                .border_1()
                .border_color(t.border_strong)
                .rounded(px(t.radius))
                .on_mouse_down_out(cx.listener(|this, ev: &MouseDownEvent, _, cx| {
                    // A press in the menu of one of its dropdowns is outside this panel, too.
                    let nested = [&this.platform_menu, &this.region_menu, &this.language_menu]
                        .iter()
                        .any(|d| d.read(cx).is_open());
                    if !nested && !this.filters.bounds.contains(&ev.position) {
                        this.filters.open = false;
                        cx.notify();
                    }
                }))
                .children(platform)
                .children(regions)
                .children(languages)
                .child(downloaded)
                .child(
                    Button::new("menu-clear-filters", StateAction::ClearFilters.label())
                        .on_surface(t.raised)
                        .on_click(cx.listener(|this, _, _, cx| this.clear_filters(cx))),
                );
            deferred(anchored().snap_to_window_with_margin(px(8.)).child(panel))
        });
        div()
            .when(open, |s| s.key_context(FILTERS_CONTEXT))
            .on_action(cx.listener(|this, _: &CloseFilters, window, cx| this.close_filters(window, cx)))
            .flex_none()
            .flex()
            .flex_col()
            .child(trigger)
            .children(panel)
            .into_any_element()
    }

    /// The two filter rows (spec §6.1). `busy` replaces the count, so the grid never moves.
    fn filter_bar(
        &mut self,
        layout: FilterLayout,
        busy: Option<&'static str>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = theme(cx);
        let regions =
            (layout == FilterLayout::Full && !self.options.regions.is_empty()).then(|| self.region_menu.clone());
        let languages =
            (layout == FilterLayout::Full && !self.options.languages.is_empty()).then(|| self.language_menu.clone());
        let platform = (layout != FilterLayout::Narrow).then(|| self.platform_control());
        let menu = (layout != FilterLayout::Full).then(|| self.filters_control(layout, window, cx));
        let downloaded = (layout == FilterLayout::Full).then(|| self.downloaded_checkbox(t.panel, cx));
        let first = div()
            .flex()
            .items_center()
            .gap(px(FILTER_GAP))
            .child(div().flex_1().min_w_0().child(self.search.clone()))
            .children(platform)
            .children(regions)
            .children(languages)
            .children(menu)
            .children(downloaded);

        let count = match busy {
            Some(label) => busy_indicator("gallery-busy", label, cx),
            None => div()
                .truncate()
                .text_color(t.text_dim)
                .child(count_text(
                    self.vm.total(),
                    self.tiles.len(),
                    self.vm.selection_count(),
                    layout.narrow(),
                ))
                .into_any_element(),
        };
        let select_all = (!self.tiles.is_empty()).then(|| {
            Button::new("select-all", "Select all")
                .ghost()
                .on_click(cx.listener(|this, _, _, cx| {
                    this.vm.select_visible();
                    this.emit_selection();
                    this.refresh(cx);
                }))
        });
        // Always there, so it can be found before anything is selected.
        let clear = Button::new("clear-selection", layout.clear_selection_label())
            .ghost()
            .disabled(self.vm.selection_count() == 0)
            .on_click(cx.listener(|this, _, _, cx| {
                this.vm.clear_selection();
                this.emit_selection();
                this.refresh(cx);
            }));
        let sort = self.vm.sort();
        let sort = Self::with_tooltip("sort-tip", sort.control_label(layout.narrow()), &self.sort_menu);
        let second = div()
            .flex()
            .items_center()
            .h(px(28.))
            .when(!layout.narrow(), |s| s.gap(px(12.)))
            .child(
                div()
                    .min_w_0()
                    .text_size(px(t.font_size_sm))
                    .when(layout.narrow(), |s| s.mr(px(FILTER_GAP)))
                    .child(count),
            )
            .children(select_all)
            .child(clear)
            .child(div().flex_1())
            .child(sort);

        div()
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(FILTER_GAP))
            .px(px(FILTER_SIDE))
            .pt(px(FILTER_TOP))
            .child(first)
            .child(second)
            .into_any_element()
    }

    fn run_action(&mut self, action: StateAction, cx: &mut Context<Self>) {
        match action {
            StateAction::RunWizard => self.ui.events.emit(AppEvent::OpenDialog(DialogRequest::Wizard)),
            StateAction::OpenSettings => self.ui.events.emit(AppEvent::Navigate(Route::Settings)),
            StateAction::UploadLocal => self.ui.events.emit(AppEvent::OpenDialog(DialogRequest::Upload)),
            StateAction::ClearFilters => self.clear_filters(cx),
            StateAction::TryAgain => {
                self.error = None;
                self.loading = true;
                self.reload(cx);
                cx.notify();
            }
        }
    }

    /// An empty or error state: bold line, one sentence, buttons; left-aligned at the grid's top.
    fn state_message(&self, message: StateMessage, below_filters: bool, cx: &mut Context<Self>) -> AnyElement {
        let t = theme(cx);
        let buttons: Vec<Button> = message
            .actions
            .iter()
            .map(|&action| {
                let button = Button::new(action.label(), action.label())
                    .on_click(cx.listener(move |this, _, _, cx| this.run_action(action, cx)));
                if action.primary() { button.primary() } else { button }
            })
            .collect();
        div()
            .px(px(FILTER_SIDE))
            .pt(px(if below_filters { GAP } else { FILTER_SIDE }))
            .flex()
            .flex_col()
            .items_start()
            .gap(px(FILTER_GAP))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .font_weight(FontWeight::BOLD)
                    .when(message.error, |s| {
                        s.text_color(t.error).child(icon(Icon::Alert, t.error))
                    })
                    .child(message.title),
            )
            .child(div().max_w(px(STATE_TEXT_W)).text_color(t.text_dim).child(message.body))
            .child(div().flex().gap(px(FILTER_GAP)).pt_1().children(buttons))
            .into_any_element()
    }

    /// Keys on the focused grid (spec §6.4). `true` = handled.
    fn grid_key(&mut self, ev: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let width = f32::from(window.viewport_size().width);
        let g = grid(width, self.panel_open);
        let cursor = self.cursor();
        let Some(rom) = self.tiles.get(cursor).map(|t| t.rom.clone()) else {
            return false;
        };
        let dir = match ev.keystroke.key.as_str() {
            "left" => GridMove::Left,
            "right" => GridMove::Right,
            "up" => GridMove::Up,
            "down" => GridMove::Down,
            "home" => GridMove::Home,
            "end" => GridMove::End,
            "pageup" => GridMove::PageUp,
            "pagedown" => GridMove::PageDown,
            "enter" => {
                self.cursor_id = Some(rom.id);
                self.ui.events.emit(AppEvent::RomFocused(rom));
                return true;
            }
            "space" => {
                self.cursor_id = Some(rom.id);
                self.on_check(rom.id, ev.keystroke.modifiers.shift, cx);
                return true;
            }
            _ => return false,
        };
        let page_rows = (f32::from(self.scroll.viewport_height()) / g.row_h()) as usize;
        let next = grid_move(cursor, self.tiles.len(), g.cols, page_rows, dir);
        self.cursor_id = self.tiles.get(next).map(|t| t.rom.id);
        self.reveal = true;
        cx.notify();
        true
    }

    /// Index of the keyboard cursor in the visible tiles.
    fn cursor(&self) -> usize {
        cursor_index(self.tiles.iter().map(|t| t.rom.id), self.cursor_id)
    }

    /// The virtualized rows with their scrollbar; one tab stop.
    fn grid_view(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let width = f32::from(window.viewport_size().width);
        let g = grid(width, self.panel_open);
        if std::mem::take(&mut self.reveal) {
            self.scroll
                .scroll_to_item(self.cursor() / g.cols, ScrollStrategy::Nearest);
        }
        let ringed = (self.grid_focus.is_focused(window) && window.last_input_was_keyboard()).then(|| self.cursor());
        let (moving, p, ghosts) = self.step_motion(g, window, cx);
        let scrolled = f32::from(self.scroll.scrolled());
        let list = uniform_list(
            "gallery-rows",
            rows_for(self.tiles.len(), g.cols),
            cx.processor(move |this, range: std::ops::Range<usize>, _window, cx| {
                range
                    .map(|row| {
                        let start = row * g.cols;
                        let end = (start + g.cols).min(this.tiles.len());
                        let mut tiles = Vec::with_capacity(end.saturating_sub(start));
                        for i in start..end {
                            let id = this.tiles[i].rom.id;
                            let shift = moving
                                .as_ref()
                                .map_or(Shift::NONE, |m| m.shift(id, motion::slot(i, g, scrolled), p));
                            tiles.push(this.tile(i, g, ringed == Some(i), shift, cx));
                        }
                        div()
                            .h(px(g.row_h()))
                            .px(px(PAD))
                            .pt(px(GAP))
                            .flex()
                            .gap(px(GAP))
                            .children(tiles)
                    })
                    .collect::<Vec<_>>()
            }),
        )
        .track_scroll(&self.scroll)
        // Room for the ring of a focused tile in the last row.
        .pb(px(GAP))
        .size_full();
        div()
            .id("gallery-grid")
            .relative()
            .flex_1()
            .min_h_0()
            .role(Role::ListBox)
            .aria_label("Games")
            .track_focus(&self.grid_focus)
            .on_key_down(cx.listener(|this, ev: &KeyDownEvent, window, cx| {
                if this.grid_key(ev, window, cx) {
                    cx.stop_propagation();
                }
            }))
            // Under the list: a leaving tile never covers one that stays.
            .overflow_hidden()
            .children(ghosts)
            .child(list)
            .child(Scrollbar::new("gallery-scrollbar", &self.scroll))
            .into_any_element()
    }

    /// Advances the running transition: what the tiles of this frame follow, the progress, and the
    /// leaving tiles. Also records where this frame paints, for the next change to start from.
    fn step_motion(
        &mut self,
        g: Grid,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> (Option<Transition>, f32, Vec<AnyElement>) {
        let now = cx.background_executor().now();
        if let Some(cause) = self.cause.take() {
            let from = std::mem::take(&mut self.painted);
            self.moving = (!cx.reduce_motion())
                .then(|| Transition::new(motion::motion_for(cause), from))
                .flatten()
                .map(|t| (t, now));
        }
        let p = self
            .moving
            .as_ref()
            .map_or(1., |(_, start)| motion::progress(now.duration_since(*start)));
        if p >= 1. {
            self.moving = None;
        } else {
            window.request_animation_frame();
        }
        let moving = self.moving.as_ref().map(|(t, _)| t.clone());

        let scrolled = f32::from(self.scroll.scrolled());
        // Before the first layout the list has no height yet; the window's is an upper bound.
        let mut height = f32::from(self.scroll.viewport_height());
        if height <= 0. {
            height = f32::from(window.viewport_size().height);
        }
        let ids = motion::visible(self.tiles.len(), g, scrolled, height);
        self.painted = ids
            .map(|i| {
                let id = self.tiles[i].rom.id;
                let (x, y) = motion::slot(i, g, scrolled);
                let s = moving.as_ref().map_or(Shift::NONE, |m| m.shift(id, (x, y), p));
                Placed {
                    id,
                    x: x + s.dx,
                    y: y + s.dy,
                }
            })
            .collect();

        let ghosts = match &moving {
            Some(m) => {
                let stays: HashSet<i64> = self.tiles.iter().map(|t| t.rom.id).collect();
                m.leaving(&stays).map(|at| self.ghost(at, g, 1. - p, cx)).collect()
            }
            None => Vec::new(),
        };
        (moving, p, ghosts)
    }

    /// A leaving tile: cover and card only, since it takes no input.
    fn ghost(&self, at: Placed, g: Grid, opacity: f32, cx: &App) -> AnyElement {
        let t = theme(cx);
        let cover = match self.covers.get(at.id) {
            Some(CoverState::Ready(image)) => Some(
                img(image)
                    .w(px(g.tile_w))
                    .h(px(g.cover_h()))
                    .rounded_t(px(t.radius))
                    .object_fit(ObjectFit::Cover),
            ),
            _ => None,
        };
        div()
            .absolute()
            .left(px(at.x))
            .top(px(at.y))
            .w(px(g.tile_w))
            .h(px(g.cover_h() + LABEL_H))
            .rounded(px(t.radius))
            .bg(t.raised)
            .opacity(opacity)
            .children(cover)
            .into_any_element()
    }

    // `use<>`: the element owns its data, so tiles can be built in a loop (see spike).
    fn tile(
        &mut self,
        idx: usize,
        g: Grid,
        ringed: bool,
        shift: Shift,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let t = theme(cx);
        let tile = &self.tiles[idx];
        let rom = tile.rom.clone();
        let (id, selected, downloaded) = (rom.id, tile.selected, tile.downloaded);
        let tile_name = rom.name.clone();
        let cover_state = match self.covers.get(id) {
            Some(state) => state,
            None => {
                self.covers.request(&rom);
                CoverState::Loading
            }
        };
        let (w, h, radius) = (px(g.tile_w), px(g.cover_h()), px(t.radius));
        let cover = match cover_state {
            CoverState::Ready(image) => img(image)
                .w(w)
                .h(h)
                .rounded_t(radius)
                .object_fit(ObjectFit::Cover)
                .into_any_element(),
            other => div()
                .w(w)
                .h(h)
                .rounded_t(radius)
                .bg(t.bg)
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(t.font_size_sm))
                .text_color(t.text_dim)
                .child(if matches!(other, CoverState::Loading) {
                    "Loading\u{2026}"
                } else {
                    "No cover"
                })
                .into_any_element(),
        };
        let badge = |inset: f32| {
            div()
                .absolute()
                .px_1()
                .max_w(px(g.tile_w - 2. * inset))
                .flex()
                .rounded(px(t.radius_sm))
                .text_size(px(t.font_size_sm))
        };
        let pill = badge(6.)
            .top(px(6.))
            .left(px(6.))
            .bg(t.raised)
            .text_color(t.text)
            .child(truncated(("tile-platform", id as u64), self.platform_label(&rom)));
        let ribbon = downloaded.then(|| {
            badge(6.)
                .bottom(px(6.))
                .right(px(6.))
                .bg(t.olive)
                .text_color(t.on_olive)
                .child("Downloaded")
        });
        let check = Checkbox::new(("check", id as u64), selected)
            .aria_label(format!("Select {}", rom.name))
            .on_surface(t.raised)
            .tab_stop(false)
            .on_click(cx.listener(move |this, ev: &ClickEvent, window, cx| {
                cx.stop_propagation();
                window.focus(&this.grid_focus, cx);
                this.cursor_id = Some(id);
                this.on_check(id, ev.modifiers().shift, cx);
            }));
        let group = SharedString::from(format!("tile-{id}"));
        let edge = if selected { t.accent } else { t.raised.alpha(0.) };
        let hover = t.border_strong;
        div()
            .id(("tile", id as u64))
            .group(group.clone())
            .relative()
            .left(px(shift.dx))
            .top(px(shift.dy))
            .opacity(shift.opacity)
            .w(w)
            .flex_none()
            .bg(t.raised)
            .rounded(radius)
            .cursor_pointer()
            .when(ringed, |s| s.shadow(ring(&t, t.panel)))
            .on_click(cx.listener(move |this, _, window, cx| {
                window.focus(&this.grid_focus, cx);
                this.cursor_id = Some(rom.id);
                this.ui.events.emit(AppEvent::RomFocused(rom.clone()));
            }))
            .child(div().relative().w(w).h(h).child(cover).child(pill).children(ribbon))
            .child(
                div()
                    .h(px(LABEL_H))
                    .px_2()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(check)
                    .child(
                        truncated(("tile-name", id as u64), tile_name)
                            .flex_1()
                            .text_size(px(t.font_size_sm)),
                    ),
            )
            // The border lies over the cover, so it takes no room from it.
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .rounded(radius)
                    .border_2()
                    .border_color(edge)
                    .when(!selected, |s| s.group_hover(group, move |s| s.border_color(hover))),
            )
    }
}

impl Render for GalleryView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = theme(cx);
        let width = f32::from(window.viewport_size().width);
        let state = busy::select(!self.not_configured, self.loading, self.scanning, self.error.as_deref());
        let panel = GalleryPanel::select(&state, self.vm.total(), self.tiles.len());
        let layout = FilterLayout::for_window(width, self.panel_open);
        if layout == FilterLayout::Full || !panel.shows_filters() {
            self.filters.open = false;
        }
        let bar = panel.shows_filters().then(|| {
            self.sync_menus(layout, cx);
            self.filter_bar(layout, busy::label(&state), window, cx)
        });
        let platform = self.vm.filter().platform.as_deref().map(|s| self.platform_name(s));
        let shows_grid = panel != GalleryPanel::Blank && panel.message(self.vm.filter(), platform.as_deref()).is_none();
        if !shows_grid {
            // Nothing painted: the next grid has nothing to start from.
            self.painted.clear();
            self.moving = None;
            self.cause = None;
        }
        let body = if let Some(message) = panel.message(self.vm.filter(), platform.as_deref()) {
            self.state_message(message, panel.shows_filters(), cx)
        } else if panel == GalleryPanel::Blank {
            div().into_any_element()
        } else {
            self.grid_view(window, cx)
        };
        div()
            .id("gallery")
            .size_full()
            .flex()
            .flex_col()
            .text_color(t.text)
            .on_modifiers_changed(cx.listener(|this, ev: &ModifiersChangedEvent, _, _| this.on_modifiers(ev)))
            .children(bar)
            .child(body)
    }
}

/// What the library listing depends on: server URL and local roms root (wizard finish, settings edit).
fn ui_settings_key(s: &romhop_ui_model::Settings) -> (String, std::path::PathBuf) {
    (s.romm_url.clone(), s.roms_root.clone())
}
