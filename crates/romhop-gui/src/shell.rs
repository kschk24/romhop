//! App shell: one window, header nav (Library / Settings / Activity), main area per [`Route`],
//! bottom bar (download bar + sync indicator), update banner on top, toast overlay, and the dialog
//! host (dimmed backdrop + one dialog). Drains the event channel every 50 ms on the UI thread and
//! hands each event to every screen's `on_event`; handles `OpenDialog`, `CloseDialog`, `Navigate`,
//! `PullRequested` (`screens::conflict::start_pull`), `SettingsSaved` (re-resolves the theme),
//! `Sync(State)` (tray status), `ShowWindow`, `Quit` itself. Without a tray, closing the window quits.
use std::time::Duration;

use gpui::{AnyView, Context, Entity, IntoElement, Render, Window, div, prelude::*};
use romhop_ui_model::vm::sync::status_class;
use romhop_ui_model::vm::tray::TrayVm;
use romhop_ui_model::vm::wizard::should_auto_launch;
use romhop_ui_model::{AppEvent, DialogRequest, EventReceiver, Route};

use crate::Ui;
use crate::platform::Tray;
use crate::screens::{
    activity::{ActivityLogView, ToastHost},
    conflict::{ConflictDialog, start_pull},
    connection::ConnectionLamp,
    detail::DetailPanel,
    download::DownloadBar,
    gallery::GalleryView,
    remove::RemoveDialog,
    scan::ScanDialog,
    settings::SettingsView,
    sync::SyncIndicator,
    update::UpdateBanner,
    upload::UploadDialog,
    wizard::WizardDialog,
};
use crate::theme::{Theme, text_root, theme};
use crate::widgets::{Button, ButtonKind};

/// The dialog currently shown. Dialogs get events too (upload progress).
pub enum ActiveDialog {
    Wizard(Entity<WizardDialog>),
    Upload(Entity<UploadDialog>),
    Scan(Entity<ScanDialog>),
    Conflict(Entity<ConflictDialog>),
    Remove(Entity<RemoveDialog>),
}

impl ActiveDialog {
    fn view(&self) -> AnyView {
        match self {
            ActiveDialog::Wizard(e) => e.clone().into(),
            ActiveDialog::Upload(e) => e.clone().into(),
            ActiveDialog::Scan(e) => e.clone().into(),
            ActiveDialog::Conflict(e) => e.clone().into(),
            ActiveDialog::Remove(e) => e.clone().into(),
        }
    }
}

pub struct Shell {
    pub ui: Ui,
    pub route: Route,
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
    /// Conflict requests waiting while another dialog is open.
    pub queued: Vec<DialogRequest>,
    pub tray: Option<Box<dyn Tray>>,
    /// Tray menu/tooltip state, fed by every event.
    pub tray_vm: TrayVm,
}

impl Shell {
    /// Builds every screen, opens the wizard when `vm::wizard::should_auto_launch`, starts draining `events`.
    pub fn new(ui: Ui, events: EventReceiver, tray: Option<Box<dyn Tray>>, cx: &mut Context<Self>) -> Self {
        let mut shell = Self {
            route: Route::Library,
            gallery: cx.new(|cx| GalleryView::new(ui.clone(), cx)),
            detail: cx.new(|cx| DetailPanel::new(ui.clone(), cx)),
            download: cx.new(|cx| DownloadBar::new(ui.clone(), cx)),
            sync: cx.new(|cx| SyncIndicator::new(ui.clone(), cx)),
            lamp: cx.new(|cx| ConnectionLamp::new(ui.clone(), cx)),
            settings: cx.new(|cx| SettingsView::new(ui.clone(), cx)),
            activity_log: cx.new(|cx| ActivityLogView::new(ui.clone(), cx)),
            toasts: cx.new(|cx| ToastHost::new(ui.clone(), cx)),
            update: cx.new(|cx| UpdateBanner::new(ui.clone(), cx)),
            dialog: None,
            queued: Vec::new(),
            tray,
            tray_vm: TrayVm::new(),
            ui,
        };
        let detail = shell.detail.clone();
        shell.gallery.update(cx, |g, cx| g.watch_detail(&detail, cx));
        // Panel shows/hides: the main row re-lays out.
        cx.observe(&detail, |_, _, cx| cx.notify()).detach();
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

    /// Dispatch one event (shell's own handling first, then every screen).
    pub fn handle(&mut self, event: AppEvent, window: Option<&mut Window>, cx: &mut Context<Self>) {
        let _ = window;
        match event {
            AppEvent::OpenDialog(req) => return self.open_dialog(req, cx),
            AppEvent::CloseDialog => {
                self.dialog = None;
                if !self.queued.is_empty() {
                    let next = self.queued.remove(0);
                    self.open_dialog(next, cx);
                }
                return cx.notify();
            }
            AppEvent::Navigate(route) => {
                self.route = route;
                return cx.notify();
            }
            AppEvent::PullRequested(ids) => return start_pull(&self.ui, ids, cx),
            // Re-entrancy: Shell is mid-update here and `show_window` updates/opens the window whose root
            // view is this Shell. Run it after the current update ends.
            AppEvent::ShowWindow => {
                cx.defer(crate::show_window);
                return;
            }
            // Screens see Quit first (sync cancels its watcher), then the app exits below.
            AppEvent::Quit => {}
            AppEvent::SettingsSaved(ref s) => {
                cx.set_global(Theme::resolve(&s.theme, &s.theme_mode, cx.window_appearance()));
                cx.notify();
            }
            _ => {}
        }
        let ev = &event;
        self.gallery.update(cx, |v, cx| v.on_event(ev, cx));
        self.detail.update(cx, |v, cx| v.on_event(ev, cx));
        self.download.update(cx, |v, cx| v.on_event(ev, cx));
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
            None => {}
        }
        // The sync indicator's vm is the truth for sync state (it also folds in `Stopped`, restarts and
        // toggles); the tray follows it for icon colour, tooltip and the Start/Stop menu entry.
        let before = (self.tray_vm.sync_running(), self.tray_vm.tooltip());
        self.tray_vm.on_event(ev);
        let sync_state = self.sync.read(cx).vm().state();
        let state_changed = self.tray_vm.set_sync_state(sync_state);
        if let Some(tray) = &self.tray {
            if state_changed {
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

    /// One dialog at a time; a request arriving while one is open waits in `queued`.
    pub fn open_dialog(&mut self, request: DialogRequest, cx: &mut Context<Self>) {
        if self.dialog.is_some() {
            self.queued.push(request);
            return;
        }
        let ui = self.ui.clone();
        self.dialog = Some(match request {
            DialogRequest::Wizard => ActiveDialog::Wizard(cx.new(|cx| WizardDialog::new(ui, cx))),
            DialogRequest::Upload => ActiveDialog::Upload(cx.new(|cx| UploadDialog::new(ui, cx))),
            DialogRequest::ScanResult(summary) => ActiveDialog::Scan(cx.new(|cx| ScanDialog::new(ui, summary, cx))),
            DialogRequest::Conflict(req) => ActiveDialog::Conflict(cx.new(|cx| ConflictDialog::new(ui, req, cx))),
            DialogRequest::Remove(roms) => ActiveDialog::Remove(cx.new(|cx| RemoveDialog::new(ui, roms, cx))),
        });
        cx.notify();
    }

    fn nav(
        &self,
        id: &'static str,
        label: &'static str,
        route: Route,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        Button::new(id, label)
            .kind(if self.route == route {
                ButtonKind::Primary
            } else {
                ButtonKind::Secondary
            })
            .on_click(cx.listener(move |this, _, _, cx| {
                this.route = route;
                cx.notify();
            }))
    }
}

impl Render for Shell {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = theme(cx);
        let main = match self.route {
            Route::Library => div()
                .flex()
                .flex_1()
                .min_h_0()
                .child(div().flex_1().min_w_0().overflow_hidden().child(self.gallery.clone()))
                .children(self.detail.read(cx).is_open().then(|| self.detail.clone())),
            Route::Settings => div().flex_1().min_h_0().child(self.settings.clone()),
            Route::ActivityLog => div().flex_1().min_h_0().child(self.activity_log.clone()),
        };
        let header = div()
            .flex()
            .items_center()
            .gap_2()
            .px_3()
            .py_2()
            .border_b_1()
            .border_color(t.border)
            .child(
                div()
                    .text_color(t.accent)
                    .font_weight(gpui::FontWeight::BOLD)
                    .mr_4()
                    .child("romhop"),
            )
            .child(self.nav("nav-library", "Library", Route::Library, cx))
            .child(self.nav("nav-settings", "Settings", Route::Settings, cx))
            .child(self.nav("nav-activity", "Activity", Route::ActivityLog, cx))
            .child(div().flex_1())
            .child(
                Button::new("open-upload", "Upload…").on_click(cx.listener(|this, _, _, cx| {
                    this.open_dialog(DialogRequest::Upload, cx);
                })),
            );
        let bottom = div()
            .flex()
            .items_center()
            .gap_3()
            .px_3()
            .py_2()
            .border_t_1()
            .border_color(t.border)
            .child(div().flex_1().child(self.download.clone()))
            .child(self.lamp.clone())
            .child(self.sync.clone());
        let dialog = self.dialog.as_ref().map(|d| {
            div()
                .absolute()
                .inset_0()
                .flex()
                .items_center()
                .justify_center()
                .bg(t.scrim)
                .occlude()
                .child(d.view())
        });
        text_root(div(), cx)
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .bg(t.bg)
            .child(self.update.clone())
            .child(header)
            .child(main)
            .child(bottom)
            .child(self.toasts.clone())
            .children(dialog)
    }
}
