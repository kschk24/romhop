//! Screen `detail`. Shape and rules: see `crate` docs. View-model: `romhop_ui_model::vm::detail`.
use gpui::{Context, IntoElement, Render, Window, div, prelude::*};
use romhop_ui_model::AppEvent;

use crate::Ui;

/// Fixed-width side panel. Handles `RomFocused` (fetches `rom_detail` via `run_bg`), `LibraryLoaded`, `Download(ItemFinished)`. Actions: Download -> `DownloadRequested`, Pull -> `PullRequested`, Open in RomM / Open folder -> `ui.platform`.
pub struct DetailPanel {
    pub ui: Ui,
}

impl DetailPanel {
    pub fn new(ui: Ui, cx: &mut Context<Self>) -> Self {
        let _ = cx;
        Self { ui }
    }

    pub fn on_event(&mut self, event: &AppEvent, cx: &mut Context<Self>) {
        let _ = (event, cx); // todo: detail
    }
}

impl Render for DetailPanel {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div().child("todo: DetailPanel")
    }
}
