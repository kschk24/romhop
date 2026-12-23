//! App shell: one window in the stripe frame (`frame`), tabs (Library / Settings / Activity), main
//! area per [`Route`], footer (download bar, lamp, sync), update banner in the header, toasts and
//! the dialog host. Drains the event channel every 50 ms on the UI thread and
//! hands each event to every screen's `on_event`; handles `OpenDialog`, `CloseDialog`, `Navigate`,
//! `PullRequested` (`screens::conflict::start_pull`), `SettingsSaved` (re-resolves the theme),
//! `ToggleDownloads`, `Sync(State)` (tray status), `ShowWindow`, `Quit` itself. Without a tray, closing the
//! window quits.
use std::time::{Duration, Instant};

use gpui::{
    AnyView, App, Context, Entity, FocusHandle, FontWeight, IntoElement, KeyBinding, Render, Role, Window, actions,
    div, prelude::*, px,
};
use romhop_ui_model::vm::layout;
use romhop_ui_model::vm::sync::status_class;
use romhop_ui_model::vm::tray::TrayVm;
use romhop_ui_model::vm::wizard::should_auto_launch;
use romhop_ui_model::{AppEvent, CancelToken, ConnectionState, DialogRequest, EventReceiver, Route};

use crate::Ui;
use crate::covers::CoverLoader;
use crate::frame;
use crate::platform::Tray;
use romhop_ui_model::vm::motion::{PanelSlide, Shift};

use crate::screens::{
    activity::ActivityLogView,
    conflict::{ConflictDialog, start_pull},
    connection::ConnectionLamp,
    detail::DetailPanel,
    download::DownloadBar,
    downloads::DownloadsView,
    gallery::GalleryView,
    remove::RemoveDialog,
    scan::ScanDialog,
    settings::SettingsView,
    sync::SyncIndicator,
    toast::ToastHost,
    update::UpdateBanner,
    upload::UploadDialog,
    whats_new::WhatsNewDialog,
    wizard::WizardDialog,
};
use crate::theme::{Theme, text_root, theme};
use crate::widgets::inert::inert_if;
use crate::widgets::{Button, focus};
use crate::window_chrome;

/// The dialog currently shown. Dialogs get events too (upload progress).
pub enum ActiveDialog {
    Wizard(Entity<WizardDialog>),
    Upload(Entity<UploadDialog>),
    Scan(Entity<ScanDialog>),
    Conflict(Entity<ConflictDialog>),
    Remove(Entity<RemoveDialog>),
    WhatsNew(Entity<WhatsNewDialog>),
}

actions!(dialog, [DialogCancel]);
actions!(downloads, [CloseDownloads]);

/// Key contexts of the two layers of the main area, which tell where the focus is.
const SCREEN: &str = "Screen";
const DOWNLOADS: &str = "DownloadsPanel";

impl ActiveDialog {
    /// An upload batch runs in this dialog.
    fn uploading(&self, cx: &App) -> bool {
        match self {
            Self::Upload(e) => e.read(cx).is_running(),
            Self::Scan(e) => e.read(cx).is_running(),
            _ => false,
        }
    }

    /// The dialog's cancel action, run by Escape.
    fn cancel(&self, cx: &mut App) {
        match self {
            ActiveDialog::Wizard(e) => e.update(cx, |v, cx| v.cancel(cx)),
            ActiveDialog::Upload(e) => e.update(cx, |v, cx| v.cancel(cx)),
            ActiveDialog::Scan(e) => e.update(cx, |v, cx| v.cancel(cx)),
            ActiveDialog::Conflict(e) => e.update(cx, |v, cx| v.cancel(cx)),
            ActiveDialog::Remove(e) => e.update(cx, |v, cx| v.cancel(cx)),
            ActiveDialog::WhatsNew(e) => e.update(cx, |v, cx| v.cancel(cx)),
        }
    }

    fn view(&self) -> AnyView {
        match self {
            ActiveDialog::Wizard(e) => e.clone().into(),
            ActiveDialog::Upload(e) => e.clone().into(),
            ActiveDialog::Scan(e) => e.clone().into(),
            ActiveDialog::Conflict(e) => e.clone().into(),
            ActiveDialog::Remove(e) => e.clone().into(),
            ActiveDialog::WhatsNew(e) => e.clone().into(),
        }
    }
}

pub struct Shell {
    pub ui: Ui,
    /// Changed through [`Shell::navigate`].
    pub route: Route,
    /// Where "Hide downloads" goes back to.
    before_downloads: Route,
    /// The Downloads panel on its way, and when it set out.
    slide: Option<(PanelSlide, Instant)>,
    /// The route of the last frame.
    drawn_route: Route,
    /// The focus the Downloads panel took from the screen under it, which gets it back.
    under: Option<(Route, FocusHandle)>,
    pub downloads: Entity<DownloadsView>,
    pub gallery: Entity<GalleryView>,
    pub detail: Entity<DetailPanel>,
    pub download: Entity<DownloadBar>,
    pub sync: Entity<SyncIndicator>,
    pub lamp: Entity<ConnectionLamp>,
    pub settings: Entity<SettingsView>,
    pub activity_log: Entity<ActivityLogView>,
    pub toasts: Entity<ToastHost>,
    pub update: Entity<UpdateBanner>,
    /// Open dialog, if any.
    pub dialog: Option<ActiveDialog>,
    /// A closed dialog whose upload still runs: it keeps getting events and `Upload…` shows it
    /// again, so there is never a second batch and it can always be stopped (spec §12.1).
    pub running_upload: Option<ActiveDialog>,
    /// Focus scope of the dialog host: the focus stays inside it while a dialog is open.
    pub dialog_focus: FocusHandle,
    /// Set by `open_dialog`: the next render moves the focus in.
    dialog_opened: bool,
    /// What had the focus before the first dialog opened.
    return_focus: Option<FocusHandle>,
    /// Conflict requests waiting while another dialog is open.
    pub queued: Vec<DialogRequest>,
    /// The app was updated: "What's new" opens when the window is first shown.
    whats_new_due: bool,
    pub tray: Option<Box<dyn Tray>>,
    /// Tray menu/tooltip state, fed by every event.
    pub tray_vm: TrayVm,
    /// Set on quit: the download queue stops.
    downloads_quit: CancelToken,
    downloads_thread: Option<std::thread::JoinHandle<()>>,
}

impl Shell {
    /// Builds every screen, opens the wizard when `vm::wizard::should_auto_launch`, starts draining `events`.
    pub fn new(ui: Ui, events: EventReceiver, tray: Option<Box<dyn Tray>>, cx: &mut Context<Self>) -> Self {
        let covers = CoverLoader::app(ui.services.library.clone());
        let mut shell = Self {
            route: Route::Library,
            before_downloads: Route::Library,
            slide: None,
            drawn_route: Route::Library,
            under: None,
            downloads: cx.new(|cx| DownloadsView::new(ui.clone(), covers.clone(), cx)),
            gallery: cx.new(|cx| GalleryView::new(ui.clone(), covers, cx)),
            detail: cx.new(|cx| DetailPanel::new(ui.clone(), cx)),
            download: cx.new(|cx| DownloadBar::new(ui.clone(), cx)),
            sync: cx.new(|cx| SyncIndicator::new(ui.clone(), cx)),
            lamp: cx.new(|cx| ConnectionLamp::new(ui.clone(), cx)),
            settings: cx.new(|cx| SettingsView::new(ui.clone(), cx)),
            activity_log: cx.new(|cx| ActivityLogView::new(ui.clone(), cx)),
            toasts: cx.new(|cx| ToastHost::new(ui.clone(), cx)),
            update: cx.new(|cx| UpdateBanner::new(ui.clone(), cx)),
            dialog: None,
            running_upload: None,
            dialog_focus: cx.focus_handle(),
            dialog_opened: false,
            return_focus: None,
            queued: Vec::new(),
            // Asked now, before the wizard can write settings.
            whats_new_due: ui.services.settings.whats_new_due(),
            tray,
            tray_vm: TrayVm::new(),
            downloads_quit: CancelToken::new(),
            downloads_thread: None,
            ui,
        };
        shell.run_downloads(cx);
        // Later pushes only happen on change, and sync may stay off for the whole run.
        if let Some(tray) = &shell.tray {
            tray.set_tooltip(&shell.tray_vm.tooltip());
            tray.set_menu(&shell.tray_vm.entries(), false);
        }
        let detail = shell.detail.clone();
        shell.gallery.update(cx, |g, cx| g.watch_detail(&detail, cx));
        let grid = shell.gallery.read(cx).grid_focus();
        shell.detail.update(cx, |d, _| d.return_focus = Some(grid));
        let gallery = shell.gallery.clone();
        shell.downloads.update(cx, |d, cx| d.watch_covers(&gallery, cx));
        // Escape leaves the Downloads screen wherever the focus is. A binding without a context wins over
        // the others, so everywhere else, and while a dialog is open, it passes the key on.
        cx.bind_keys([KeyBinding::new("escape", CloseDownloads, None)]);
        let this = cx.weak_entity();
        App::on_action(cx, move |_: &CloseDownloads, cx: &mut App| {
            // During a drag Escape ends the drag only.
            if cx.has_active_drag()
                && let Some(window) = cx.active_window()
            {
                // Deferred: the window is already borrowed.
                cx.defer(move |cx| {
                    window.update(cx, |_, window, cx| cx.stop_active_drag(window)).ok();
                });
                return;
            }
            let left = this.update(cx, |shell, cx| {
                let leave = shell.route == Route::Downloads && shell.dialog.is_none();
                if leave {
                    shell.navigate(shell.before_downloads, cx);
                }
                leave
            });
            if !left.unwrap_or(false) {
                cx.propagate();
            }
        });
        // Panel shows/hides: the main row re-lays out.
        cx.observe(&detail, |_, _, cx| cx.notify()).detach();
        cx.bind_keys([KeyBinding::new("escape", DialogCancel, Some("Dialog"))]);
        let settings = shell.ui.services.settings.load();
        if should_auto_launch(&settings, shell.ui.services.settings.has_token()) {
            shell.open_dialog(DialogRequest::Wizard, cx);
        }
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_millis(50)).await;
                let alive = this.update(cx, |shell, cx| {
                    for ev in events.drain() {
                        shell.handle(ev, None, cx);
                    }
                });
                if alive.is_err() {
                    break;
                }
            }
        })
        .detach();
        shell
    }

    /// Start the download queue, once for the life of the app.
    fn run_downloads(&mut self, cx: &mut Context<Self>) {
        let downloads = self.ui.services.downloads.clone();
        self.tray_vm.on_event(&AppEvent::Downloads(downloads.state()));
        let (events, quit) = (self.ui.events.clone(), self.downloads_quit.clone());
        // Its own thread: `run` lasts as long as the app and would keep one of GPUI's few workers busy.
        let spawned = std::thread::Builder::new()
            .name("downloads".into())
            .spawn(move || downloads.run(&events, &quit));
        match spawned {
            Ok(thread) => self.downloads_thread = Some(thread),
            Err(e) => log::error!("cannot start the download thread: {e}"),
        }
        // Not waited for: a stalled download must not hold up the exit.
        cx.on_app_quit(|shell, _| {
            shell.downloads_quit.cancel();
            std::future::ready(())
        })
        .detach();
    }

    /// Wait for `run` to return (public for tests: the fake's returns at once).
    pub fn join_downloads(&mut self) {
        if let Some(thread) = self.downloads_thread.take() {
            let _ = thread.join();
        }
    }

    /// Dispatch one event (shell's own handling first, then every screen).
    pub fn handle(&mut self, event: AppEvent, window: Option<&mut Window>, cx: &mut Context<Self>) {
        let _ = window;
        // Events queue up: one sent before a click must not replace what the click did.
        let event = match event {
            AppEvent::Downloads(_) => AppEvent::Downloads(self.ui.services.downloads.state()),
            other => other,
        };
        match event {
            AppEvent::OpenDialog(req) => return self.open_dialog(req, cx),
            AppEvent::CloseDialog => {
                if let Some(d) = self.dialog.take()
                    && d.uploading(cx)
                {
                    self.running_upload = Some(d);
                }
                self.open_next(cx);
                return cx.notify();
            }
            AppEvent::Navigate(route) => return self.navigate(route, cx),
            AppEvent::ToggleDownloads => {
                let route = if self.route == Route::Downloads {
                    self.before_downloads
                } else {
                    Route::Downloads
                };
                return self.navigate(route, cx);
            }
            AppEvent::PullRequested(ids) => return start_pull(&self.ui, ids, cx),
            // Re-entrancy: Shell is mid-update here and `show_window` updates/opens the window whose root
            // view is this Shell. Run it after the current update ends.
            AppEvent::ShowWindow => {
                cx.defer(crate::show_window);
                return;
            }
            // Not while hidden in the tray. The screens see the event below.
            AppEvent::WindowVisible(true) if std::mem::take(&mut self.whats_new_due) => {
                self.open_dialog(DialogRequest::WhatsNew, cx)
            }
            // Screens see Quit first (sync cancels its watcher), then the app exits below.
            AppEvent::Quit => self.downloads_quit.cancel(),
            AppEvent::Connection(ConnectionState::Ok) => self.ui.services.downloads.connection_restored(),
            AppEvent::SettingsSaved(ref s) => {
                self.ui.services.downloads.settings_changed();
                cx.set_global(Theme::resolve(&s.theme, &s.theme_mode, cx.window_appearance()));
                cx.notify();
            }
            _ => {}
        }
        let ev = &event;
        self.gallery.update(cx, |v, cx| v.on_event(ev, cx));
        self.detail.update(cx, |v, cx| v.on_event(ev, cx));
        self.download.update(cx, |v, cx| v.on_event(ev, cx));
        self.downloads.update(cx, |v, cx| v.on_event(ev, cx));
        self.sync.update(cx, |v, cx| v.on_event(ev, cx));
        self.lamp.update(cx, |v, cx| v.on_event(ev, cx));
        self.settings.update(cx, |v, cx| v.on_event(ev, cx));
        self.activity_log.update(cx, |v, cx| v.on_event(ev, cx));
        self.toasts.update(cx, |v, cx| v.on_event(ev, cx));
        self.update.update(cx, |v, cx| v.on_event(ev, cx));
        match &self.dialog {
            Some(ActiveDialog::Wizard(e)) => e.update(cx, |v, cx| v.on_event(ev, cx)),
            Some(ActiveDialog::Upload(e)) => e.update(cx, |v, cx| v.on_event(ev, cx)),
            Some(ActiveDialog::Scan(e)) => e.update(cx, |v, cx| v.on_event(ev, cx)),
            Some(ActiveDialog::Conflict(e)) => e.update(cx, |v, cx| v.on_event(ev, cx)),
            Some(ActiveDialog::Remove(e)) => e.update(cx, |v, cx| v.on_event(ev, cx)),
            // Static text.
            Some(ActiveDialog::WhatsNew(_)) | None => {}
        }
        match &self.running_upload {
            Some(ActiveDialog::Upload(e)) => e.update(cx, |v, cx| v.on_event(ev, cx)),
            Some(ActiveDialog::Scan(e)) => e.update(cx, |v, cx| v.on_event(ev, cx)),
            _ => {}
        }
        if self.running_upload.as_ref().is_some_and(|d| !d.uploading(cx)) {
            self.running_upload = None;
            if self.dialog.is_none() {
                self.open_next(cx);
                cx.notify();
            }
        }
        // The sync indicator's vm is the truth for sync state (it also folds in `Stopped`, restarts and
        // toggles); the tray follows it for icon colour, tooltip and the Start/Stop menu entry.
        let before = (self.tray_vm.sync_running(), self.tray_vm.tooltip());
        // Read first: `on_event` already stores the state of a sync event.
        let state_before = self.tray_vm.sync_state();
        self.tray_vm.on_event(ev);
        let sync_state = self.sync.read(cx).vm().state();
        self.tray_vm.set_sync_state(sync_state);
        if let Some(tray) = &self.tray {
            if state_before != Some(sync_state) {
                tray.set_status(status_class(sync_state));
            }
            if before != (self.tray_vm.sync_running(), self.tray_vm.tooltip()) {
                tray.set_tooltip(&self.tray_vm.tooltip());
                tray.set_menu(&self.tray_vm.entries(), self.tray_vm.sync_running());
            }
        }
        if matches!(event, AppEvent::Quit) {
            cx.quit();
        }
    }

    /// Show another screen in the main area. The Downloads panel slides over it, and back.
    pub fn navigate(&mut self, route: Route, cx: &mut Context<Self>) {
        let (was, is) = (self.route == Route::Downloads, route == Route::Downloads);
        if is && !was {
            self.before_downloads = self.route;
            self.downloads.update(cx, |d, cx| d.open(cx));
            // Its menu is painted above everything, also above the panel which covers the Library.
            self.gallery.update(cx, |g, cx| g.hide_filters(cx));
        }
        if was && !is {
            self.downloads.update(cx, |d, _| d.leave());
        }
        if was != is {
            let now = cx.background_executor().now();
            let slide = match self.slide {
                Some((slide, start)) if !slide.done(now.duration_since(start)) => {
                    slide.reverse(now.duration_since(start))
                }
                _ => PanelSlide::new(is),
            };
            self.slide = (!cx.reduce_motion()).then_some((slide, now));
            if !is && self.slide.is_none() {
                self.downloads.update(cx, |d, _| d.cancel_covers());
            }
        }
        self.route = route;
        let open = route == Route::Downloads;
        self.download.update(cx, |d, cx| d.set_open(open, cx));
        cx.notify();
    }

    /// One dialog at a time; a request arriving while one is open waits in `queued`.
    pub fn open_dialog(&mut self, request: DialogRequest, cx: &mut Context<Self>) {
        if self.dialog.is_some() {
            self.queued.push(request);
            return;
        }
        if self.running_upload.is_some() {
            match request {
                DialogRequest::Upload => {
                    self.dialog = self.running_upload.take();
                    self.dialog_opened = true;
                    return cx.notify();
                }
                // A scan result offers its own upload: it waits for the running batch.
                DialogRequest::ScanResult(_) => return self.queued.push(request),
                _ => {}
            }
        }
        let ui = self.ui.clone();
        self.dialog = Some(match request {
            DialogRequest::Wizard => ActiveDialog::Wizard(cx.new(|cx| WizardDialog::new(ui, cx))),
            DialogRequest::Upload => ActiveDialog::Upload(cx.new(|cx| UploadDialog::new(ui, cx))),
            DialogRequest::ScanResult(summary) => ActiveDialog::Scan(cx.new(|cx| ScanDialog::new(ui, summary, cx))),
            DialogRequest::Conflict(req) => ActiveDialog::Conflict(cx.new(|cx| ConflictDialog::new(ui, req, cx))),
            DialogRequest::Remove(roms) => ActiveDialog::Remove(cx.new(|cx| RemoveDialog::new(ui, roms, cx))),
            DialogRequest::WhatsNew => ActiveDialog::WhatsNew(cx.new(|cx| WhatsNewDialog::new(ui, cx))),
        });
        self.dialog_opened = true;
        cx.notify();
    }

    /// Open the first waiting dialog that may open now.
    fn open_next(&mut self, cx: &mut Context<Self>) {
        let blocked = self.running_upload.is_some();
        if let Some(i) = self
            .queued
            .iter()
            .position(|r| !(blocked && matches!(r, DialogRequest::ScanResult(_))))
        {
            let next = self.queued.remove(i);
            self.open_dialog(next, cx);
        }
    }

    /// Keys follow the eye: what the Downloads panel covers, or a panel on its way out, gets none.
    fn manage_layers(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let focused_in = |name, window: &Window| window.context_stack().iter().any(|c| c.contains(name));
        let (route, was) = (self.route, std::mem::replace(&mut self.drawn_route, self.route));
        if route == Route::Downloads {
            // Also during the slide: Tab reaches what is still drawn.
            if (was != route || self.slide.is_some()) && focused_in(SCREEN, window) {
                if was != route {
                    self.under = window.focused(cx).map(|focus| (was, focus));
                }
                window.blur(cx);
            }
            return;
        }
        if (was == Route::Downloads || self.slide.is_some()) && focused_in(DOWNLOADS, window) {
            window.blur(cx);
        }
        if was == Route::Downloads
            && let Some((_, focus)) = self.under.take().filter(|(under, _)| *under == route)
            && window.focused(cx).is_none()
        {
            window.focus(&focus, cx);
        }
    }

    /// Move the focus into a newly opened dialog, keep it there, and give it back on close.
    fn manage_focus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.dialog.is_none() {
            if let Some(focus) = self.return_focus.take() {
                window.focus(&focus, cx);
            }
            return;
        }
        if std::mem::take(&mut self.dialog_opened) {
            if self.return_focus.is_none() {
                self.return_focus = window.focused(cx);
            }
            window.focus(&self.dialog_focus, cx);
            // The dialog's controls exist once this frame is drawn. A dialog that focused one of them
            // itself keeps its choice.
            let host = self.dialog_focus.clone();
            window.on_next_frame(move |window, cx| {
                if host.is_focused(window) {
                    window.focus_next(cx);
                }
            });
        } else if !self.dialog_focus.contains_focused(window, cx) {
            // The focused control went away or got disabled.
            window.focus(&self.dialog_focus, cx);
        }
    }

    /// Tab / Shift+Tab inside a dialog: skip everything outside it.
    fn tab_in_dialog(&self, step: fn(&mut Window, &mut App), window: &mut Window, cx: &mut App) {
        // Bounded: a dialog without any tab stop would otherwise go around forever.
        for _ in 0..1000 {
            step(window, cx);
            if self.dialog_focus.contains_focused(window, cx) {
                return;
            }
        }
        window.focus(&self.dialog_focus, cx);
    }

    /// One of the three route tabs. The active one runs down into the content panel, which is
    /// painted after it.
    fn tab(&self, index: usize, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let t = theme(cx);
        let (label, route, fill, fg) = [
            ("Library", Route::Library, t.olive, t.on_olive),
            ("Settings", Route::Settings, t.yellow, t.ink),
            ("Activity", Route::ActivityLog, t.orange, t.ink),
        ][index];
        let active = self.route == route;
        let height = if active {
            layout::TAB_ACTIVE_BOTTOM - layout::TAB_TOP
        } else {
            layout::TAB_H
        };
        div()
            .id(("tab", index))
            .absolute()
            .left(px(layout::TAB_X + index as f32 * layout::TAB_STEP))
            .top(px(layout::TAB_TOP))
            .w(px(layout::TAB_W))
            .h(px(height))
            .rounded(px(t.radius_sm))
            .bg(fill)
            .text_color(fg)
            .text_size(px(t.font_size_sm))
            .when(active, |s| s.font_weight(FontWeight::BOLD))
            .when(!active, |s| s.hover(|s| s.h(px(layout::TAB_H + 3.))))
            .cursor_pointer()
            .tab_index(0)
            .focus_visible(move |s| s.shadow(focus::ring(&t, t.panel)))
            .role(Role::Tab)
            .aria_label(label)
            .aria_selected(active)
            .on_click(cx.listener(move |this, _, _, cx| this.navigate(route, cx)))
            .child(
                div()
                    .h(px(layout::TAB_H))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(label),
            )
    }
}

impl Render for Shell {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.manage_layers(window, cx);
        self.manage_focus(window, cx);
        // Another screen or a dialog over the list: a row can no longer be dropped there.
        if self.route != Route::Downloads || self.dialog.is_some() {
            self.downloads.update(cx, |d, cx| d.end_drag(window, cx));
        }
        let t = theme(cx);
        let w = f32::from(window.viewport_size().width);
        // A bar or panel of the frame.
        let panel = || div().bg(t.panel).rounded(px(t.radius));
        let bar = |left: f32, width: f32, height: f32| panel().absolute().left(px(left)).w(px(width)).h(px(height));
        let bars = [
            bar(56., w - 78.67, 40.).top(px(12.)),
            bar(layout::SIDE, layout::content_width(w), 36.).top(px(60.)),
            bar(22.67, w - 78.67, 40.).bottom(px(12.)),
        ];
        // The tab, banner and footer groups cover the window so their children can be placed in it;
        // they have no hitbox of their own.
        let group = |order: isize| div().absolute().inset_0().tab_group().tab_index(order);
        let tabs = group(1)
            .child(self.tab(0, cx))
            .child(self.tab(1, cx))
            .child(self.tab(2, cx))
            .child(div().absolute().right(px(layout::SIDE + 4.)).top(px(64.)).child(
                Button::new("open-upload", "Upload…").on_click(cx.listener(|this, _, _, cx| {
                    this.open_dialog(DialogRequest::Upload, cx);
                })),
            ));
        let banner = group(2).child(
            div()
                .absolute()
                .left(px(layout::BANNER_X))
                .right(px(layout::SIDE))
                .top(px(12.))
                .h(px(40.))
                .flex()
                .items_center()
                .justify_end()
                .overflow_hidden()
                .child(self.update.clone()),
        );
        // `occlude`: the active tab behind the panel must not get its clicks.
        let main_panel = |view: AnyView| panel().flex_1().min_w_0().overflow_hidden().occlude().child(view);
        // How much of the main area the Downloads panel covers from below.
        let elapsed = self
            .slide
            .map(|(_, start)| cx.background_executor().now().duration_since(start));
        if self.slide.zip(elapsed).is_some_and(|((slide, _), e)| slide.done(e)) {
            self.slide = None;
            if self.route != Route::Downloads {
                self.downloads.update(cx, |d, _| d.cancel_covers());
            }
        }
        let open = self.route == Route::Downloads;
        let openness = match self.slide.zip(elapsed) {
            Some(((slide, _), elapsed)) => {
                window.request_animation_frame();
                slide.openness(elapsed)
            }
            None => f32::from(u8::from(open)),
        };
        // The screen under the panel, or in its place.
        let under = if open { self.before_downloads } else { self.route };
        let enter = self.detail.read(cx).enter_shift(cx);
        if under == Route::Library && enter != Shift::NONE {
            window.request_animation_frame();
        }
        let layer = || div().absolute().left_0().w_full().flex().gap(px(layout::PANEL_GAP));
        let screen = (!open || self.slide.is_some()).then(|| {
            let screen = layer().top_0().h_full().key_context(SCREEN);
            let screen =
                match under {
                    Route::Library => screen.child(main_panel(self.gallery.clone().into())).children(
                        self.detail.read(cx).is_open().then(|| {
                            panel()
                                .flex_none()
                                .w(px(layout::PANEL_W))
                                .overflow_hidden()
                                .occlude()
                                .relative()
                                .left(px(enter.dx))
                                .opacity(enter.opacity)
                                .child(self.detail.clone())
                        }),
                    ),
                    Route::Settings => screen.child(main_panel(self.settings.clone().into())),
                    Route::ActivityLog => screen.child(main_panel(self.activity_log.clone().into())),
                    Route::Downloads => {
                        debug_assert!(under != Route::Downloads, "the panel is never its own background");
                        screen
                    }
                };
            inert_if(open, screen)
        });
        let height = f32::from(window.viewport_size().height) - layout::CONTENT_TOP - layout::CONTENT_BOTTOM;
        let downloads = (open || self.slide.is_some()).then(|| {
            let sliding = layer()
                .debug_selector(|| "downloads-panel".into())
                .top(px((height * (1. - openness)).round()))
                .h(px(height))
                .key_context(DOWNLOADS)
                .child(main_panel(self.downloads.clone().into()))
                // Panel on panel has no edge of its own: on the way it gets one.
                .children(self.slide.is_some().then(|| {
                    div()
                        .absolute()
                        .inset_0()
                        .rounded(px(t.radius))
                        .border_t_2()
                        .border_color(t.border_strong)
                }));
            inert_if(!open, sliding)
        });
        let content = div()
            .tab_group()
            .tab_index(3)
            .absolute()
            .left(px(layout::SIDE))
            .right(px(layout::SIDE))
            .top(px(layout::CONTENT_TOP))
            .bottom(px(layout::CONTENT_BOTTOM))
            // The panel comes out of the footer: nothing of it shows below the main area.
            .when(self.slide.is_some(), |s| s.overflow_hidden())
            .children(screen)
            .children(downloads);
        let footer = group(4).child(
            div()
                .absolute()
                // Room for the hover background of the download part, which reaches past its content.
                .left(px(layout::SIDE - 8.))
                .pl(px(8.))
                .bottom(px(12.))
                .w(px(layout::footer_right(w) - layout::SIDE + 8.))
                .h(px(40.))
                .flex()
                .items_center()
                .gap_3()
                .overflow_hidden()
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .overflow_hidden()
                        .ml(px(-8.))
                        .pl(px(8.))
                        .child(self.download.clone()),
                )
                .child(self.lamp.clone())
                .child(self.sync.clone()),
        );
        // The toasts move with the panel, so their place does not jump.
        let side_panel = under == Route::Library && self.detail.read(cx).is_open();
        let between = |a: f32, b: f32| (a + (b - a) * openness).round();
        let toasts = div()
            .tab_group()
            .tab_index(5)
            .absolute()
            .top(px(between(
                layout::toast_top(under == Route::Library),
                layout::toast_top(false),
            )))
            .right(px(between(layout::toast_right(side_panel), layout::toast_right(false))))
            .child(self.toasts.clone());
        let drag = window_chrome::drag_area(window, cx);
        let chrome = window_chrome::controls(window, cx);
        let corner = window_chrome::corner_radius(window, cx);
        let dialog = self.dialog.as_ref().map(|d| {
            div()
                .absolute()
                .inset_0()
                .flex()
                .items_center()
                .justify_center()
                // Dialogs are at most W-160 by H-120.
                .px(px(80.))
                .py(px(60.))
                .bg(t.scrim)
                .rounded(px(corner))
                .occlude()
                .key_context("Dialog")
                .track_focus(&self.dialog_focus)
                .on_action(cx.listener(|this, _: &focus::FocusNext, window, cx| {
                    this.tab_in_dialog(|w, cx| w.focus_next(cx), window, cx);
                }))
                .on_action(cx.listener(|this, _: &focus::FocusPrev, window, cx| {
                    this.tab_in_dialog(|w, cx| w.focus_prev(cx), window, cx);
                }))
                .on_action(cx.listener(|this, _: &DialogCancel, _, cx| {
                    if let Some(d) = &this.dialog {
                        d.cancel(cx);
                    }
                }))
                .child(d.view())
        });
        // Paint order (spec §5.1): background, bars, tabs, panels, footer, banner, toasts, scrim,
        // dialog, stripes.
        text_root(div(), cx)
            .relative()
            .size_full()
            .bg(t.bg)
            .rounded(px(corner))
            .children(bars)
            .child(drag)
            .child(tabs)
            .child(content)
            .child(footer)
            .child(banner)
            .child(toasts)
            .children(dialog)
            .child(frame::stripes(&t))
            .child(chrome)
    }
}
