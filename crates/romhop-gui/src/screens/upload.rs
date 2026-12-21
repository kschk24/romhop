//! Screen `upload`. Shape and rules: see `crate` docs. View-model: `romhop_ui_model::vm::upload`.
use gpui::{Context, IntoElement, Render, Window, div, prelude::*};
use romhop_ui_model::AppEvent;

use crate::Ui;

/// Platform filter, checkbox list, select all, Upload/Cancel, progress from `Upload(..)`, crash-safe notice from `interrupted_session`. Close = `CloseDialog`.
pub struct UploadDialog {
    pub ui: Ui,
}

impl UploadDialog {
    pub fn new(ui: Ui, cx: &mut Context<Self>) -> Self {
        let _ = cx;
        Self { ui }
    }

    pub fn on_event(&mut self, event: &AppEvent, cx: &mut Context<Self>) {
        let _ = (event, cx); // todo: upload
    }
}

impl Render for UploadDialog {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div().child("todo: UploadDialog")
    }
}
