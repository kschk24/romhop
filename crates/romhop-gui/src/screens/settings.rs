//! Screen `settings`. Shape and rules: see `crate` docs. View-model: `romhop_ui_model::vm::settings`.
use gpui::{Context, IntoElement, Render, Window, div, prelude::*};
use romhop_ui_model::AppEvent;

use crate::Ui;

/// Schema-generated form (text inputs from `widgets::text_input`, masked token), Save / Cancel / Esc, scan button (runs `services.scan.scan` then emits `OpenDialog(ScanResult)`), sync toggle row. Save: `services.settings.save` (+ `set_token`), then emits `SettingsSaved` and `Activity(SettingsSaved)`.
pub struct SettingsView {
    pub ui: Ui,
}

impl SettingsView {
    pub fn new(ui: Ui, cx: &mut Context<Self>) -> Self {
        let _ = cx;
        Self { ui }
    }

    pub fn on_event(&mut self, event: &AppEvent, cx: &mut Context<Self>) {
        let _ = (event, cx); // todo: settings
    }
}

impl Render for SettingsView {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div().child("todo: SettingsView")
    }
}
