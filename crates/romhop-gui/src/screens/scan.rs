//! Screen `scan`. Shape and rules: see `crate` docs. View-model: `romhop_ui_model::vm::scan`.
use gpui::{Context, IntoElement, Render, Window, div, prelude::*};
use romhop_ui_model::AppEvent;

use crate::Ui;

/// Scan summary + unmatched list, OK = `CloseDialog`.
pub struct ScanDialog {
    pub ui: Ui,
}

impl ScanDialog {
    pub fn new(ui: Ui, summary: romhop_ui_model::ScanSummary, cx: &mut Context<Self>) -> Self {
        let _ = (cx, summary);
        Self { ui }
    }

    pub fn on_event(&mut self, event: &AppEvent, cx: &mut Context<Self>) {
        let _ = (event, cx); // todo: scan
    }
}

impl Render for ScanDialog {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div().child("todo: ScanDialog")
    }
}
