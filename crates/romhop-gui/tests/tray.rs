//! The tray gets the full menu at launch, not only after the first sync state change.
use std::sync::{Arc, Mutex};
use std::time::Duration;

use gpui::TestAppContext;
use romhop_gui::Ui;
use romhop_gui::platform::{NullPlatform, Tray};
use romhop_gui::shell::Shell;
use romhop_gui::theme::Theme;
use romhop_ui_model::fakes::Fakes;
use romhop_ui_model::vm::sync::StatusClass;
use romhop_ui_model::vm::tray::{TrayEntry, TrayVm};
use romhop_ui_model::{AppEvent, SyncEvent, SyncState};

#[derive(Default, Clone)]
struct FakeTray(Arc<Mutex<Vec<TrayEntry>>>);

impl Tray for FakeTray {
    fn set_status(&self, _: StatusClass) {}
    fn set_menu(&self, entries: &[TrayEntry], _: bool) {
        *self.0.lock().unwrap() = entries.to_vec();
    }
}

#[gpui::test]
fn the_tray_offers_the_full_menu_right_after_launch(cx: &mut TestAppContext) {
    let (events, rx) = romhop_ui_model::channel();
    let ui = Ui {
        services: Fakes::new().services(),
        events,
        platform: Arc::new(NullPlatform),
    };
    cx.update(|cx| {
        cx.set_global(Theme::moss_dark());
        cx.set_global(ui.clone());
    });
    let tray = FakeTray::default();
    let menu = tray.0.clone();
    let (_shell, cx) = cx.add_window_view(|_, cx| Shell::new(ui, rx, Some(Box::new(tray)), cx));
    cx.run_until_parked();

    assert_eq!(*menu.lock().unwrap(), TrayVm::new().entries());
}

#[derive(Default, Clone)]
struct StatusTray(Arc<Mutex<Option<StatusClass>>>);

impl Tray for StatusTray {
    fn set_status(&self, status: StatusClass) {
        *self.0.lock().unwrap() = Some(status);
    }
}

#[gpui::test]
fn the_tray_icon_follows_a_sync_state_event(cx: &mut TestAppContext) {
    let (events, rx) = romhop_ui_model::channel();
    let ui = Ui {
        services: Fakes::new().services(),
        events,
        platform: Arc::new(NullPlatform),
    };
    cx.update(|cx| {
        cx.set_global(Theme::moss_dark());
        cx.set_global(ui.clone());
    });
    let tray = StatusTray::default();
    let status = tray.0.clone();
    let sink = ui.events.clone();
    let (_shell, cx) = cx.add_window_view(|_, cx| Shell::new(ui, rx, Some(Box::new(tray)), cx));
    // `Error` is applied even while the toggle is off, so no watch run is needed.
    sink.emit(AppEvent::Sync(SyncEvent::State(SyncState::Error)));
    for _ in 0..3 {
        cx.executor().advance_clock(Duration::from_millis(100));
        cx.run_until_parked();
    }

    assert_eq!(*status.lock().unwrap(), Some(StatusClass::Error));
}
