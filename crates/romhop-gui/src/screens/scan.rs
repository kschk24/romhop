//! Screen `scan`. Shape and rules: see `crate` docs. View-model: `romhop_ui_model::vm::scan`.
use gpui::{Context, IntoElement, Render, Window, div, prelude::*};
use romhop_ui_model::AppEvent;
use romhop_ui_model::vm::scan::ScanVm;

use crate::Ui;
use crate::widgets::{button, dialog_frame};

/// Scan summary + unmatched list, OK = `CloseDialog`.
pub struct ScanDialog {
    pub ui: Ui,
    vm: ScanVm,
}

impl ScanDialog {
    pub fn new(ui: Ui, summary: romhop_ui_model::ScanSummary, cx: &mut Context<Self>) -> Self {
        let _ = cx;
        Self {
            ui,
            vm: ScanVm::new(summary),
        }
    }

    pub fn on_event(&mut self, event: &AppEvent, cx: &mut Context<Self>) {
        let _ = (event, cx); // scan dialog reacts to no events
    }
}

impl Render for ScanDialog {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut body = div().flex().flex_col().child(self.vm.headline());
        for game in self.vm.unmatched() {
            body = body.child(div().child(game.game_name));
        }
        let ok = button("scan-ok", "OK", true, cx).on_click(cx.listener(|this, _, _, _| {
            this.ui.events.emit(AppEvent::CloseDialog);
        }));
        dialog_frame("Scan results", body.into_any_element(), vec![ok.into_any_element()], cx)
    }
}
