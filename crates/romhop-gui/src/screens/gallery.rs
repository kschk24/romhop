//! Screen `gallery`. Shape and rules: see `crate` docs. View-model: `romhop_ui_model::vm::gallery`.
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use gpui::{
    AnyElement, Context, Entity, IntoElement, ModifiersChangedEvent, ObjectFit, Render, SharedString, Subscription,
    Window, div, img, prelude::*, px, uniform_list,
};
use romhop_ui_model::vm::busy::{self, BusyState};
use romhop_ui_model::vm::gallery::{
    COVER_H, GAP, GalleryFilter, GalleryVm, LoadFailure, PAD, ROW_H, SortOrder, TILE_W, Tile, classify_load_failure,
    gallery_columns, rows_for,
};
use romhop_ui_model::{ActivityEvent, ActivityKind, AppEvent, BusyKind, DialogRequest, DownloadEvent, Rom, Route};

use crate::Ui;
use crate::covers::{CoverLoader, CoverState, DEFAULT_MEM_BUDGET, ThumbDisk};
use crate::screens::detail::DetailPanel;
use crate::theme::theme;
use crate::widgets::busy::busy_indicator;
use crate::widgets::text_input::{TextInput, TextInputEvent};
use crate::widgets::{Button, ButtonKind, Checkbox};

/// Cover worker threads (memory budget: `covers::DEFAULT_MEM_BUDGET`, thumbnails also persist on disk).
const COVER_THREADS: usize = 8;

/// Virtualized cover grid + filter bar (uses `widgets::text_input` for search, `covers::CoverLoader`). Emits `SelectionChanged` and `RomFocused`; handles `LibraryLoaded`, `Download(ItemFinished)` (ribbon). Loads the library via `run_bg(services.library.list_roms)` on construction and emits `LibraryLoaded`.
pub struct GalleryView {
    pub ui: Ui,
    vm: GalleryVm,
    /// Filtered tiles, recomputed on every model change (not per frame).
    tiles: Vec<Tile>,
    /// Platform slug -> display name (filled off-thread after each load).
    platform_names: HashMap<String, String>,
    search: Entity<TextInput>,
    covers: Arc<CoverLoader>,
    loading: bool,
    /// A scan runs elsewhere (Settings button, wizard): `Busy { Scanning }`.
    scanning: bool,
    error: Option<String>,
    /// Load failed because RomM URL/token are missing: show the setup empty state.
    not_configured: bool,
    shift_down: bool,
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
        let settings_at_start = ui.services.settings.load();
        let covers = Arc::new(CoverLoader::with_options(
            ui.services.library.clone(),
            COVER_THREADS,
            DEFAULT_MEM_BUDGET,
            ThumbDisk::default_location(),
        ));
        let this = Self {
            ui,
            vm: GalleryVm::new(),
            tiles: Vec::new(),
            platform_names: HashMap::new(),
            search,
            covers,
            loading: true,
            scanning: false,
            error: None,
            not_configured: false,
            shift_down: false,
            panel_open: false,
            library_key: ui_settings_key(&settings_at_start),
            _subs: vec![sub],
        };
        this.poll_covers(cx);
        this.reload(cx);
        this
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
            |this, res, _cx| match res {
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
                            this.error = Some(msg.clone());
                            this.ui.events.emit(AppEvent::LibraryFailed(msg.clone()));
                            this.ui
                                .events
                                .activity(ActivityKind::Error, format!("Library load failed: {msg}"));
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
                cx.notify();
            }
        });
        self._subs.push(sub);
    }

    fn refresh(&mut self, cx: &mut Context<Self>) {
        self.tiles = self.vm.visible();
        cx.notify();
    }

    fn set_filter(&mut self, filter: GalleryFilter, cx: &mut Context<Self>) {
        if &filter == self.vm.filter() {
            return;
        }
        if filter.platform != self.vm.filter().platform {
            // Tiles of the old platform left the view: their queued loads are wasted work.
            self.covers.cancel_pending();
        }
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
                self.loading = false;
                self.error = None;
                self.not_configured = false;
                self.ui.events.emit(AppEvent::Busy {
                    kind: BusyKind::LoadingLibrary,
                    active: false,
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
        if sort != self.vm.sort() {
            self.vm.set_sort(sort);
            self.refresh(cx);
        }
    }

    /// One row of toggle chips (`label:` then a chip per value); `None` when the library has no values.
    fn value_row(
        &self,
        prefix: &'static str,
        values: Vec<String>,
        selected: Vec<String>,
        pick: fn(&mut GalleryFilter) -> &mut Vec<String>,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if values.is_empty() {
            return None;
        }
        let t = theme(cx);
        let chips: Vec<AnyElement> = values
            .into_iter()
            .enumerate()
            .map(|(i, v)| {
                let on = selected.contains(&v);
                let label = v.clone();
                Button::new((prefix, i), label)
                    .kind(if on { ButtonKind::Primary } else { ButtonKind::Secondary })
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let mut filter = this.vm.filter().clone();
                        let list = pick(&mut filter);
                        if let Some(pos) = list.iter().position(|x| x == &v) {
                            list.remove(pos);
                        } else {
                            list.push(v.clone());
                        }
                        this.set_filter(filter, cx);
                    }))
                    .into_any_element()
            })
            .collect();
        Some(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap_1()
                .child(div().text_sm().text_color(t.text_dim).child(format!("{prefix}:")))
                .children(chips)
                .into_any_element(),
        )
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
            |this, names, _cx| this.platform_names = names,
        );
    }

    fn platform_label(&self, rom: &Rom) -> String {
        self.platform_names
            .get(&rom.platform_slug)
            .cloned()
            .or_else(|| rom.platform_name.clone())
            .unwrap_or_else(|| rom.platform_slug.clone())
    }

    fn filter_bar(&mut self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let t = theme(cx);
        let current = self.vm.filter().platform.clone();
        let mut chips: Vec<AnyElement> = Vec::new();
        let all = Button::new(
            "platform-all",
            format!(
                "All platforms ({})",
                self.vm.platforms().iter().map(|(_, n)| n).sum::<usize>()
            ),
        )
        .kind(if current.is_none() {
            ButtonKind::Primary
        } else {
            ButtonKind::Secondary
        })
        .on_click(cx.listener(|this, _, _, cx| {
            let filter = GalleryFilter {
                platform: None,
                ..this.vm.filter().clone()
            };
            this.set_filter(filter, cx);
        }));
        chips.push(all.into_any_element());
        for (i, (slug, count)) in self.vm.platforms().into_iter().enumerate() {
            let name = self.platform_names.get(&slug).cloned().unwrap_or_else(|| slug.clone());
            let active = current.as_deref() == Some(slug.as_str());
            chips.push(
                Button::new(("platform", i), format!("{name} ({count})"))
                    .kind(if active {
                        ButtonKind::Primary
                    } else {
                        ButtonKind::Secondary
                    })
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let filter = GalleryFilter {
                            platform: Some(slug.clone()),
                            ..this.vm.filter().clone()
                        };
                        this.set_filter(filter, cx);
                    }))
                    .into_any_element(),
            );
        }
        let downloaded_only = self.vm.filter().downloaded_only;
        let dl = Button::new("downloaded-only", "Downloaded only")
            .kind(if downloaded_only {
                ButtonKind::Primary
            } else {
                ButtonKind::Secondary
            })
            .on_click(cx.listener(|this, _, _, cx| {
                let f = this.vm.filter().clone();
                this.set_filter(
                    GalleryFilter {
                        downloaded_only: !f.downloaded_only,
                        ..f
                    },
                    cx,
                );
            }));
        let select_all = Button::new("select-all", "Select all").on_click(cx.listener(|this, _, _, cx| {
            this.vm.select_visible();
            this.emit_selection();
            this.refresh(cx);
        }));
        let clear = if self.vm.selection_count() > 0 {
            Button::new("clear-selection", "Clear selection")
                .on_click(cx.listener(|this, _, _, cx| {
                    this.vm.clear_selection();
                    this.emit_selection();
                    this.refresh(cx);
                }))
                .into_any_element()
        } else {
            Button::new("clear-selection", "Clear selection")
                .disabled(true)
                .into_any_element()
        };
        let sort_now = self.vm.sort();
        let next_sort = SortOrder::ALL
            [(SortOrder::ALL.iter().position(|s| *s == sort_now).unwrap_or(0) + 1) % SortOrder::ALL.len()];
        let sort_btn = Button::new("sort", format!("Sort: {}", sort_now.label()))
            .on_click(cx.listener(move |this, _, _, cx| this.set_sort(next_sort, cx)));
        let f = self.vm.filter().clone();
        let value_rows: Vec<AnyElement> = [
            self.value_row("Region", self.vm.available_regions(), f.regions, |f| &mut f.regions, cx),
            self.value_row(
                "Language",
                self.vm.available_languages(),
                f.languages,
                |f| &mut f.languages,
                cx,
            ),
        ]
        .into_iter()
        .flatten()
        .collect();
        let summary = format!("{} games · {} selected", self.tiles.len(), self.vm.selection_count());
        div()
            .flex()
            .flex_col()
            .gap_2()
            .px(px(PAD))
            .py_2()
            .border_b_1()
            .border_color(t.border)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(div().w(px(260.)).child(self.search.clone()))
                    .child(dl)
                    .child(select_all)
                    .child(clear)
                    .child(sort_btn)
                    .child(div().flex_1())
                    .child(div().text_sm().text_color(t.text_dim).child(summary)),
            )
            .child(div().flex().flex_wrap().gap_1().children(chips))
            .children(value_rows)
    }

    // `use<>`: the element owns its data, so tiles can be built in a loop (see spike).
    fn tile(&mut self, idx: usize, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let t = theme(cx);
        let tile = &self.tiles[idx];
        let rom = tile.rom.clone();
        let id = rom.id;
        let cover_state = match self.covers.get(id) {
            Some(state) => state,
            None => {
                self.covers.request(&rom);
                CoverState::Loading
            }
        };
        let pill: SharedString = self.platform_label(&rom).into();
        let cover = match cover_state {
            CoverState::Ready(image) => img(image)
                .w(px(TILE_W))
                .h(px(COVER_H))
                .object_fit(ObjectFit::Cover)
                .into_any_element(),
            other => div()
                .w(px(TILE_W))
                .h(px(COVER_H))
                .bg(t.bg)
                .flex()
                .items_center()
                .justify_center()
                .text_xs()
                .text_color(t.text_dim)
                .child(if matches!(other, CoverState::Loading) {
                    "…"
                } else {
                    "No cover"
                })
                .into_any_element(),
        };
        let mut cover_box = div()
            .relative()
            .w(px(TILE_W))
            .h(px(COVER_H))
            .overflow_hidden()
            .child(cover)
            .child(
                div()
                    .absolute()
                    .top_1()
                    .left_1()
                    .px_1()
                    .rounded(px(t.radius))
                    .bg(t.panel)
                    .text_xs()
                    .text_color(t.text)
                    .max_w(px(TILE_W - 8.))
                    .truncate()
                    .child(pill),
            );
        if tile.downloaded {
            cover_box = cover_box.child(
                div()
                    // Bottom of the cover: the pill owns the top edge, a long platform name
                    // ("Game Boy Advance") can never run under the ribbon.
                    .absolute()
                    .bottom_1()
                    .right_1()
                    .px_1()
                    .rounded(px(t.radius))
                    .bg(t.ok)
                    .text_xs()
                    .text_color(t.bg)
                    .child("Downloaded"),
            );
        }
        let selected = tile.selected;
        let check = Checkbox::new(("check", id as u64), selected)
            .aria_label(format!("Select {}", rom.name))
            .on_click(cx.listener(move |this, ev: &gpui::ClickEvent, _, cx| {
                cx.stop_propagation();
                this.on_check(id, ev.modifiers().shift, cx);
            }));
        let name: SharedString = rom.name.clone().into();
        div()
            .id(("tile", id as u64))
            .w(px(TILE_W))
            .flex_none()
            .bg(t.panel)
            .rounded(px(t.radius))
            .overflow_hidden()
            .border_2()
            .border_color(if selected { t.accent } else { t.border })
            .cursor_pointer()
            .hover(move |s| s.border_color(t.accent))
            .on_click(cx.listener(move |this, _, _, _cx| {
                this.ui.events.emit(AppEvent::RomFocused(rom.clone()));
            }))
            .child(cover_box)
            .child(
                div().flex().items_center().gap_1().px_1().py_1().child(check).child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_xs()
                        .text_color(t.text)
                        .truncate()
                        .child(name),
                ),
            )
    }
}

impl Render for GalleryView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = theme(cx);
        let cols = gallery_columns(f32::from(window.viewport_size().width), self.panel_open);
        let rows = rows_for(self.tiles.len(), cols);
        let bar = self.filter_bar(cx);
        let state = busy::select(!self.not_configured, self.loading, self.scanning, self.error.as_deref());
        let busy_banner = busy::label(&state).map(|label| {
            div()
                .px(px(PAD))
                .py_1()
                .border_b_1()
                .border_color(t.border)
                .child(busy_indicator("gallery-busy", label, cx))
        });
        let body = if state == BusyState::NotConfigured {
            div()
                .p_4()
                .flex()
                .flex_col()
                .gap_3()
                .items_start()
                .child(div().text_color(t.text_dim).child("Not connected to RomM yet."))
                .child(
                    div()
                        .flex()
                        .gap_2()
                        .child(
                            Button::new("gallery-setup", "Run setup wizard")
                                .primary()
                                .on_click(cx.listener(|this, _, _, _| {
                                    this.ui.events.emit(AppEvent::OpenDialog(DialogRequest::Wizard))
                                })),
                        )
                        .child(Button::new("gallery-settings", "Open Settings").on_click(
                            cx.listener(|this, _, _, _| this.ui.events.emit(AppEvent::Navigate(Route::Settings))),
                        )),
                )
                .into_any_element()
        } else if let BusyState::Error(err) = &state {
            div()
                .p_4()
                .flex()
                .flex_col()
                .gap_3()
                .items_start()
                .child(
                    div()
                        .text_color(t.error)
                        .child(format!("Could not load library: {err}")),
                )
                .child(
                    Button::new("gallery-retry", "Retry").on_click(cx.listener(|this, _, _, cx| {
                        this.error = None;
                        this.loading = true;
                        this.reload(cx);
                        cx.notify();
                    })),
                )
                .into_any_element()
        } else if self.tiles.is_empty() && matches!(state, BusyState::Loading | BusyState::Scanning) {
            // The banner above carries the animated label; nothing else to show yet.
            div().into_any_element()
        } else if self.tiles.is_empty() {
            div()
                .p_4()
                .text_color(t.text_dim)
                .child("No games match the filter.")
                .into_any_element()
        } else {
            uniform_list(
                "gallery-rows",
                rows,
                cx.processor(move |this, range: std::ops::Range<usize>, _window, cx| {
                    range
                        .map(|row| {
                            let start = row * cols;
                            let end = (start + cols).min(this.tiles.len());
                            let mut tiles = Vec::with_capacity(end.saturating_sub(start));
                            for i in start..end {
                                tiles.push(this.tile(i, cx));
                            }
                            div()
                                .h(px(ROW_H))
                                .px(px(PAD))
                                .pt(px(GAP))
                                .flex()
                                .gap(px(GAP))
                                .children(tiles)
                        })
                        .collect::<Vec<_>>()
                }),
            )
            .flex_1()
            .into_any_element()
        };
        div()
            .id("gallery")
            .size_full()
            .flex()
            .flex_col()
            .bg(t.bg)
            .text_color(t.text)
            .on_modifiers_changed(cx.listener(|this, ev: &ModifiersChangedEvent, _, _| this.on_modifiers(ev)))
            .child(bar)
            .children(busy_banner)
            .child(body)
    }
}

/// What the library listing depends on: server URL and local roms root (wizard finish, settings edit).
fn ui_settings_key(s: &romhop_ui_model::Settings) -> (String, std::path::PathBuf) {
    (s.romm_url.clone(), s.roms_root.clone())
}
