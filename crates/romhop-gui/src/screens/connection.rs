//! RomM connection lamp in the bottom bar (TASK-072.16). Logic: `romhop_ui_model::vm::connection`.
use gpui::{Context, IntoElement, Render, Window};
use romhop_ui_model::AppEvent;

use crate::Ui;

/// Lamp (reusing `screens::sync::lamp` + `class_color`) with host tooltip. Checks via
/// `SettingsService::test_connection(url, "")` on the background executor at startup, on `SettingsSaved`,
/// `ConnectionCheckRequested`, `LibraryFailed`, and every `POLL_INTERVAL` while the window is visible (no
/// render for ~2 s = hidden: pause, re-check once on the next render). Emits `AppEvent::Connection(..)`
/// and an activity line on class change. Click -> `Navigate(Route::Settings)`.
pub struct ConnectionLamp {
    pub ui: Ui,
}

impl ConnectionLamp {
    pub fn new(_ui: Ui, _cx: &mut Context<Self>) -> Self {
        todo!("lamp-view")
    }
    pub fn on_event(&mut self, _event: &AppEvent, _cx: &mut Context<Self>) {
        todo!("lamp-view")
    }
}

impl Render for ConnectionLamp {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        gpui::div()
    }
}
