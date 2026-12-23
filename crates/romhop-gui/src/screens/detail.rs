//! Screen `detail`. Shape and rules: see `crate` docs. View-model: `romhop_ui_model::vm::detail`.
//! It has no cover header (`crate::covers` owns image loading). Look: redesign spec §7.
use std::collections::BTreeSet;
use std::path::PathBuf;

use std::time::Instant;

use gpui::{
    App, ClickEvent, Context, FocusHandle, FontWeight, IntoElement, KeyBinding, Render, Role, ScrollHandle, Window,
    actions, div, point, prelude::*, px,
};
use romhop_ui_model::vm::detail::{
    CLOSE_LABEL, DetailAction, DetailVm, FAILED_TEXT, LOADING_TEXT, PANEL_W, RETRY_LABEL, SUMMARY_MAX_LINES, TextBlock,
};
use romhop_ui_model::vm::motion::{self, Shift};
use romhop_ui_model::{ActivityKind, AppEvent, DialogRequest, Rom};

use crate::Ui;
use crate::platform::{Platform, PlatformError, PlatformResult};
use crate::run_bg;
use crate::theme::{prose, theme};
use crate::widgets::busy::busy_indicator;
use crate::widgets::focus::ring;
use crate::widgets::glyph::{Icon, icon, icon_stroked};
use crate::widgets::tooltip::tooltip;
use crate::widgets::{Button, ButtonKind, Scrollbar};

actions!(detail, [CloseDetail]);

/// Key context of the panel: Escape closes it while the focus is inside.
const CONTEXT: &str = "DetailPanel";
const PAD: f32 = 16.;
const LABEL_W: f32 = 84.;
/// Lines of the title before it is cut.
const TITLE_LINES: usize = 3;

/// Fixed-width side panel. Handles `RomFocused` (fetches `rom_detail` via `run_bg`), `LibraryLoaded`, `GameLocal`. Actions: Download -> `DownloadRequested`, Pull -> `PullRequested`, Open in RomM / Open folder -> `ui.platform`.
pub struct DetailPanel {
    pub ui: Ui,
    vm: DetailVm,
    /// Ids of every downloaded rom (library load + finished items).
    downloaded: BTreeSet<i64>,
    /// Focus of the panel itself (not a tab stop): a click or "Try again" keeps Escape working.
    focus: FocusHandle,
    scroll: ScrollHandle,
    /// When the panel last went from closed to open: the start of its slide-in.
    opened_at: Option<Instant>,
    /// Where the focus goes on close (the grid).
    pub return_focus: Option<FocusHandle>,
}

impl DetailPanel {
    pub fn new(ui: Ui, cx: &mut Context<Self>) -> Self {
        cx.bind_keys([KeyBinding::new("escape", CloseDetail, Some(CONTEXT))]);
        Self {
            ui,
            vm: DetailVm::new(),
            downloaded: BTreeSet::new(),
            focus: cx.focus_handle(),
            scroll: ScrollHandle::new(),
            opened_at: None,
            return_focus: None,
        }
    }

    /// A game is focused: the panel takes `PANEL_W` and draws. Otherwise it takes no space.
    pub fn is_open(&self) -> bool {
        self.vm.rom().is_some()
    }

    /// How to draw the panel frame this frame. Only opening moves: another game in an open panel,
    /// or coming back to the Library tab, shows at once.
    pub fn enter_shift(&self, cx: &App) -> Shift {
        match self.opened_at {
            Some(at) if !cx.reduce_motion() => motion::panel_enter(cx.background_executor().now().duration_since(at)),
            _ => Shift::NONE,
        }
    }

    pub fn on_event(&mut self, event: &AppEvent, cx: &mut Context<Self>) {
        match event {
            AppEvent::RomFocused(rom) => self.focus(rom.clone(), cx),
            AppEvent::LibraryLoaded { downloaded, .. } => {
                self.downloaded = downloaded.iter().copied().collect();
                if let Some(id) = self.vm.rom().map(|r| r.id) {
                    self.vm.set_downloaded(id, self.downloaded.contains(&id));
                    cx.notify();
                }
            }
            AppEvent::GameLocal { rom_id } => {
                self.downloaded.insert(*rom_id);
                self.vm.set_downloaded(*rom_id, true);
                cx.notify();
            }
            AppEvent::LocalRemoved(ids) => {
                for id in ids {
                    self.downloaded.remove(id);
                }
                self.vm.mark_removed(ids);
                cx.notify();
            }
            _ => {}
        }
    }

    /// Show `rom` and fetch its detail in the background; a late answer for another game is dropped
    /// by the view-model.
    fn focus(&mut self, rom: Rom, cx: &mut Context<Self>) {
        let downloaded = self.downloaded.contains(&rom.id);
        let rom_id = rom.id;
        if !self.is_open() {
            self.opened_at = Some(cx.background_executor().now());
        }
        self.vm.show(rom.clone(), downloaded);
        self.scroll.set_offset(point(px(0.), px(0.)));
        cx.notify();
        let names = self.ui.services.library.clone();
        let slug = rom.platform_slug.clone();
        run_bg(
            cx,
            move || names.platform_name(&slug),
            move |this: &mut Self, name, cx| {
                this.vm.set_platform_name(rom_id, name);
                cx.notify();
            },
        );
        self.fetch(rom, cx);
    }

    fn fetch(&mut self, rom: Rom, cx: &mut Context<Self>) {
        let library = self.ui.services.library.clone();
        let rom_id = rom.id;
        run_bg(
            cx,
            move || library.rom_detail(&rom),
            move |this: &mut Self, result, cx| {
                match result {
                    Ok(detail) => this.vm.set_detail(rom_id, detail),
                    Err(_) => this.vm.set_failed(rom_id),
                }
                cx.notify();
            },
        );
    }

    /// Puts the keyboard into the panel (tests).
    pub fn focus_panel(&self, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus, cx);
    }

    /// What stands below the fields (tests).
    pub fn text_block(&self) -> TextBlock {
        self.vm.text_block()
    }

    /// "Show more" / "Show less".
    pub fn toggle_summary(&mut self, cx: &mut Context<Self>) {
        self.vm.toggle_summary();
        cx.notify();
    }

    /// "Try again" after a failed fetch.
    pub fn retry(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(rom) = self.vm.retry() {
            // The button goes away: hold the focus in the panel.
            window.focus(&self.focus, cx);
            cx.notify();
            self.fetch(rom, cx);
        }
    }

    fn act(&mut self, action: DetailAction, cx: &mut Context<Self>) {
        let Some(rom) = self.vm.rom().cloned() else {
            return;
        };
        match action {
            DetailAction::Download => self.ui.events.emit(AppEvent::DownloadRequested(vec![rom])),
            DetailAction::Pull => self.ui.events.emit(AppEvent::PullRequested(vec![rom.id])),
            DetailAction::Remove => self
                .ui
                .events
                .emit(AppEvent::OpenDialog(DialogRequest::Remove(vec![rom]))),
            DetailAction::OpenInRomm => {
                if let Some(detail) = self.vm.detail() {
                    let url = detail.romm_url.clone();
                    self.platform_call(cx, move |p| p.open_url(&url));
                }
            }
            DetailAction::OpenFolder => {
                let dir: Option<PathBuf> = self.vm.detail().and_then(|d| d.local_dir.clone());
                match dir {
                    None => self
                        .ui
                        .events
                        .activity(ActivityKind::Error, "No local folder known for this game"),
                    // `is_dir` stats the disk: do it off the UI thread with the open call.
                    Some(dir) => self.platform_call(cx, move |p| {
                        if !dir.is_dir() {
                            return Err(PlatformError::Other(format!(
                                "Folder does not exist: {}",
                                dir.display()
                            )));
                        }
                        p.open_folder(&dir)
                    }),
                }
            }
        }
    }

    /// Platform call on the background executor; a failure goes to the activity log.
    fn platform_call(
        &self,
        cx: &mut Context<Self>,
        call: impl FnOnce(&dyn Platform) -> PlatformResult<()> + Send + 'static,
    ) {
        let platform = self.ui.platform.clone();
        let events = self.ui.events.clone();
        run_bg(
            cx,
            move || call(platform.as_ref()),
            move |_: &mut Self, result, _| {
                if let Err(e) = result {
                    events.activity(ActivityKind::Error, e.to_string());
                }
            },
        );
    }

    fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let had_focus = self.focus.contains_focused(window, cx);
        self.vm.clear();
        if let Some(grid) = self.return_focus.as_ref().filter(|_| had_focus) {
            window.focus(grid, cx);
        }
        cx.notify();
    }

    fn action_button(&self, action: DetailAction, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let (id, label, kind) = match action {
            DetailAction::Download => ("detail-download", "Download", ButtonKind::Primary),
            DetailAction::Pull => ("detail-pull", "Pull savegames", ButtonKind::Secondary),
            DetailAction::OpenInRomm => ("detail-romm", "Open in RomM", ButtonKind::Secondary),
            DetailAction::OpenFolder => ("detail-folder", "Open containing folder", ButtonKind::Secondary),
            DetailAction::Remove => (
                "detail-remove",
                "Remove from this device\u{2026}",
                ButtonKind::GhostDanger,
            ),
        };
        let button = Button::new(id, label)
            .kind(kind)
            .width(PANEL_W - 2. * PAD)
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.act(action, cx);
            }));
        // Remove stands apart: 16 px instead of 8.
        div().when(action == DetailAction::Remove, |d| d.mt_2()).child(button)
    }

    /// Title (at most `TITLE_LINES` lines) and the close button; stays while the body scrolls.
    fn header(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let t = theme(cx);
        let title = self.vm.title();
        let close = div()
            .id("detail-close")
            .flex_none()
            .size(px(24.))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(t.radius_sm))
            .bg(t.panel)
            .cursor_pointer()
            .tab_index(0)
            .hover(move |s| s.bg(t.control))
            .focus_visible(move |s| s.shadow(ring(&t, t.panel)))
            .role(Role::Button)
            .aria_label(CLOSE_LABEL)
            .tooltip(tooltip(CLOSE_LABEL))
            .child(icon_stroked(Icon::Close, t.text_dim, 1.5))
            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.close(window, cx)));
        div()
            .flex_none()
            .flex()
            .items_start()
            .gap_2()
            .px(px(PAD))
            .pt(px(PAD))
            .pb_2()
            .child(
                div()
                    .id("detail-title")
                    .flex_1()
                    .min_w_0()
                    .text_size(px(t.font_size_title))
                    .font_weight(FontWeight::BOLD)
                    .line_clamp(TITLE_LINES)
                    .text_ellipsis()
                    .tooltip(tooltip(title.clone()))
                    .child(title),
            )
            .child(close)
    }

    /// Fields and the text below them.
    fn body(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let t = theme(cx);
        let mut body = div()
            .id("detail-scroll")
            .track_scroll(&self.scroll)
            .overflow_y_scroll()
            .size_full()
            .px(px(PAD))
            // Room for the focus ring of the last button.
            .pt_1()
            .pb_3();
        for (label, value) in self.vm.fields() {
            body = body.child(
                div()
                    .flex()
                    .items_start()
                    .mb_2()
                    .child(
                        div()
                            .flex_none()
                            .w(px(LABEL_W))
                            .text_size(px(t.font_size_sm))
                            .text_color(t.text_dim)
                            .child(label),
                    )
                    .child(div().flex_1().min_w_0().child(value)),
            );
        }
        // Buttons in here sit in a row of their own, so they keep their width.
        match self.vm.text_block() {
            TextBlock::Empty => {}
            TextBlock::Loading => {
                body = body.child(div().mt_3().child(busy_indicator("detail-loading", LOADING_TEXT, cx)));
            }
            TextBlock::Failed => {
                body = body
                    .child(
                        div()
                            .mt_3()
                            .flex()
                            .items_center()
                            .gap_2()
                            .text_color(t.error)
                            .child(icon(Icon::Alert, t.error))
                            .child(FAILED_TEXT),
                    )
                    .child(
                        div().mt_2().flex().child(
                            Button::new("detail-retry", RETRY_LABEL)
                                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.retry(window, cx))),
                        ),
                    );
            }
            TextBlock::Summary(summary) => {
                let mut text = prose(div(), cx)
                    .mt_3()
                    .line_height(px(20.))
                    .text_color(t.text_dim)
                    .child(summary);
                if self.vm.summary_collapsed() {
                    text = text.line_clamp(SUMMARY_MAX_LINES).text_ellipsis();
                }
                body = body.child(text);
                if self.vm.summary_collapsible() {
                    let toggle = Button::new("detail-summary-toggle", self.vm.summary_toggle_label())
                        .ghost()
                        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.toggle_summary(cx)));
                    // The ghost's padding would indent the label: pull it back.
                    body = body.child(div().mt_2().ml(px(-12.)).flex().child(toggle));
                }
            }
        }
        div()
            .relative()
            .flex_1()
            .min_h_0()
            .child(body)
            .child(Scrollbar::new("detail-scrollbar", &self.scroll))
    }
}

impl Render for DetailPanel {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = theme(cx);
        if self.vm.rom().is_none() {
            // No game focused: no width, no background.
            return div();
        }
        let mut footer = div()
            .flex_none()
            .flex()
            .flex_col()
            .gap_2()
            .p(px(PAD))
            .border_t_1()
            .border_color(t.border);
        for action in self.vm.actions() {
            footer = footer.child(self.action_button(action, cx));
        }
        div()
            .flex()
            .flex_col()
            .flex_none()
            .w(px(PANEL_W))
            .h_full()
            .text_color(t.text)
            .key_context(CONTEXT)
            .track_focus(&self.focus)
            .on_action(cx.listener(|this, _: &CloseDetail, window, cx| this.close(window, cx)))
            .child(self.header(cx))
            .child(self.body(cx))
            .child(footer)
    }
}
