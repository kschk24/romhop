//! Screen `download`. Shape and rules: see `crate` docs. View-model: `romhop_ui_model::vm::download`.
use gpui::{Context, IntoElement, Render, Window, div, prelude::*};
use romhop_ui_model::AppEvent;

use crate::Ui;

/// Bottom bar: Download (N) button, progress bar, status, Cancel. Handles `SelectionChanged`, `DownloadRequested`, `Download(..)`. Runs `services.downloads.download` via `run_bg` with its own `CancelToken`.
pub struct DownloadBar {
    pub ui: Ui,
}

impl DownloadBar {
    pub fn new(ui: Ui, cx: &mut Context<Self>) -> Self {
        let _ = cx;
        Self { ui }
    }

    pub fn on_event(&mut self, event: &AppEvent, cx: &mut Context<Self>) {
        let _ = (event, cx); // todo: download
    }
}

impl Render for DownloadBar {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div().child("todo: DownloadBar")
    }
}
