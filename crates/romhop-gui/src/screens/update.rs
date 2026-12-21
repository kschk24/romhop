//! Screen `update`. Shape and rules: see `crate` docs. View-model: `romhop_ui_model::vm::update`.
use gpui::{Context, IntoElement, Render, Window, div, prelude::*};
use romhop_ui_model::AppEvent;

use crate::Ui;

/// Top banner: Update available / downloading / Restart now / Later. Checks on construction when `should_check_on_start(settings.auto_update_check)`. Handles `Update(..)`, `SettingsSaved`.
pub struct UpdateBanner {
    pub ui: Ui,
}

impl UpdateBanner {
    pub fn new(ui: Ui, cx: &mut Context<Self>) -> Self {
        let _ = cx;
        Self { ui }
    }

    pub fn on_event(&mut self, event: &AppEvent, cx: &mut Context<Self>) {
        let _ = (event, cx); // todo: update
    }
}

impl Render for UpdateBanner {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div().child("todo: UpdateBanner")
    }
}
