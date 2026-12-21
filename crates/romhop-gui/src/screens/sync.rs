//! Screen `sync`. Shape and rules: see `crate` docs. View-model: `romhop_ui_model::vm::sync`.
use gpui::{Context, IntoElement, Render, Window, div, prelude::*};
use romhop_ui_model::AppEvent;

use crate::Ui;

/// Bottom-bar status dot + label + on/off toggle. Owns the running `SyncService::run` (background, own `CancelToken`); starts on construction when `sync_enabled`. Toggle saves `sync_enabled` via `services.settings` and emits `SettingsSaved`. Click on label = `Navigate(Settings)`. Handles `Sync(..)`, `SettingsSaved`.
pub struct SyncIndicator {
    pub ui: Ui,
}

impl SyncIndicator {
    pub fn new(ui: Ui, cx: &mut Context<Self>) -> Self {
        let _ = cx;
        Self { ui }
    }

    pub fn on_event(&mut self, event: &AppEvent, cx: &mut Context<Self>) {
        let _ = (event, cx); // todo: sync
    }
}

impl Render for SyncIndicator {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div().child("todo: SyncIndicator")
    }
}
