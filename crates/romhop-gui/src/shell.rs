//! App shell: one window, header nav (Library / Settings / Activity), main area per [`Route`],
//! bottom bar (download bar + sync indicator), update banner on top, toast overlay, and the dialog
//! host (dimmed backdrop + one dialog). Drains the event channel every 50 ms on the UI thread and
//! hands each event to every screen's `on_event`; handles `OpenDialog`, `CloseDialog`, `Navigate`,
//! `PullRequested` (`screens::conflict::start_pull`), `SettingsSaved` (re-resolves the theme),
//! `Sync(State)` (tray status) itself. Close button hides to tray when a tray exists.
use gpui::{AnyView, Context, Entity, IntoElement, Render, Window};
use romhop_ui_model::{AppEvent, DialogRequest, EventReceiver, Route};

use crate::Ui;
use crate::platform::Tray;
use crate::screens::{
    activity::{ActivityLogView, ToastHost},
    detail::DetailPanel,
    download::DownloadBar,
    gallery::GalleryView,
    settings::SettingsView,
    sync::SyncIndicator,
    update::UpdateBanner,
};

pub struct Shell {
    pub ui: Ui,
    pub route: Route,
    pub gallery: Entity<GalleryView>,
    pub detail: Entity<DetailPanel>,
    pub download: Entity<DownloadBar>,
    pub sync: Entity<SyncIndicator>,
    pub settings: Entity<SettingsView>,
    pub activity_log: Entity<ActivityLogView>,
    pub toasts: Entity<ToastHost>,
    pub update: Entity<UpdateBanner>,
    /// Open dialog, if any.
    pub dialog: Option<AnyView>,
    pub tray: Option<Box<dyn Tray>>,
}

impl Shell {
    /// Builds every screen, opens the wizard when `vm::wizard::should_auto_launch`, starts draining `events`.
    pub fn new(ui: Ui, events: EventReceiver, tray: Option<Box<dyn Tray>>, cx: &mut Context<Self>) -> Self {
        let _ = (ui, events, tray, cx);
        todo!("seam: Shell::new")
    }
    /// Dispatch one event (shell's own handling first, then every screen).
    pub fn handle(&mut self, event: AppEvent, window: Option<&mut Window>, cx: &mut Context<Self>) {
        let _ = (event, window, cx);
        todo!("seam: Shell::handle")
    }
    pub fn open_dialog(&mut self, request: DialogRequest, cx: &mut Context<Self>) {
        let _ = (request, cx);
        todo!("seam: open_dialog")
    }
}

impl Render for Shell {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        use gpui::ParentElement as _;
        gpui::div().child("todo: shell")
    }
}
