//! Screen `gallery`. Shape and rules: see `crate` docs. View-model: `romhop_ui_model::vm::gallery`.
use gpui::{Context, IntoElement, Render, Window, div, prelude::*};
use romhop_ui_model::AppEvent;

use crate::Ui;

/// Virtualized cover grid + filter bar (uses `widgets::text_input` for search, `covers::CoverLoader`). Emits `SelectionChanged` and `RomFocused`; handles `LibraryLoaded`, `Download(ItemFinished)` (ribbon). Loads the library via `run_bg(services.library.list_roms)` on construction and emits `LibraryLoaded`.
pub struct GalleryView {
    pub ui: Ui,
}

impl GalleryView {
    pub fn new(ui: Ui, cx: &mut Context<Self>) -> Self {
        let _ = cx;
        Self { ui }
    }

    pub fn on_event(&mut self, event: &AppEvent, cx: &mut Context<Self>) {
        let _ = (event, cx); // todo: gallery
    }
}

impl Render for GalleryView {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div().child("todo: GalleryView")
    }
}
