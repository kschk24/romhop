//! Screen `conflict`. Shape and rules: see `crate` docs. View-model: `romhop_ui_model::vm::conflict`.
use gpui::{Context, IntoElement, Render, Window, div, prelude::*};
use romhop_ui_model::AppEvent;

use crate::Ui;

/// Shows both times, Keep local / Use remote; sends the choice on `request.reply` then emits `CloseDialog`.
pub struct ConflictDialog {
    pub ui: Ui,
}

impl ConflictDialog {
    pub fn new(ui: Ui, request: romhop_ui_model::vm::conflict::ConflictRequest, cx: &mut Context<Self>) -> Self {
        let _ = (cx, request);
        Self { ui }
    }

    pub fn on_event(&mut self, event: &AppEvent, cx: &mut Context<Self>) {
        let _ = (event, cx); // todo: conflict
    }
}

impl Render for ConflictDialog {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div().child("todo: ConflictDialog")
    }
}

/// Run a pull in the background for `rom_ids`; conflicts are asked through
/// `vm::conflict::ask_blocking` (dialog via `OpenDialog(Conflict)`), summary as an activity line.
/// Called by the shell on `AppEvent::PullRequested`.
pub fn start_pull(ui: &Ui, rom_ids: Vec<i64>) {
    let _ = (ui.services.pull.clone(), rom_ids);
    todo!("conflict: start_pull")
}
