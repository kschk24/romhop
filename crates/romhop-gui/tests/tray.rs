//! The tray gets the full menu at launch, not only after the first sync state change.
use std::sync::{Arc, Mutex};

use gpui::TestAppContext;
use romhop_gui::Ui;
use romhop_gui::platform::{NullPlatform, Tray};
use romhop_gui::shell::Shell;
use romhop_gui::theme::Theme;
use romhop_ui_model::fakes::Fakes;
use romhop_ui_model::vm::sync::StatusClass;
use romhop_ui_model::vm::tray::{TrayEntry, TrayVm};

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
