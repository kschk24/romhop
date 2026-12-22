//! Screen `activity`. Shape and rules: see `crate` docs. View-model: `romhop_ui_model::vm::activity`.
use gpui::{Context, IntoElement, ParentElement as _, Render, Styled as _, Window, div, prelude::*, px};
use romhop_ui_model::vm::activity::{ActivityVm, log_line};
use romhop_ui_model::{ActivityKind, AppEvent};

use crate::Ui;
use crate::theme::theme;

/// Session activity log page (Route::ActivityLog), newest first.
pub struct ActivityLogView {
    pub ui: Ui,
    pub vm: ActivityVm,
}

impl ActivityLogView {
    pub fn new(ui: Ui, cx: &mut Context<Self>) -> Self {
        let _ = cx;
        Self {
            ui,
            vm: ActivityVm::new(),
        }
    }

    pub fn on_event(&mut self, event: &AppEvent, cx: &mut Context<Self>) {
        if let AppEvent::Activity(ev) = event {
            self.vm.push(ev.clone());
            cx.notify();
        }
    }
}

impl Render for ActivityLogView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = theme(cx);
        let rows = self.vm.history().into_iter().enumerate().map(|(i, ev)| {
            let color = match ev.kind {
                ActivityKind::Error => t.error,
                _ => t.text,
            };
            div()
                .id(("activity-row", i))
                .py_1()
                .text_color(color)
                .child(log_line(&ev))
        });
        div()
            .flex()
            .flex_col()
            .size_full()
            .p_4()
            .gap_1()
            .text_size(px(t.font_size))
            .text_color(t.text)
            .child(div().text_color(t.text_dim).pb_2().child("Activity"))
            .children(rows)
    }
}
