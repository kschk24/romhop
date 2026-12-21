//! Screen `activity`. Shape and rules: see `crate` docs. View-model: `romhop_ui_model::vm::activity`.
use gpui::{Context, IntoElement, Render, Window, div, prelude::*};
use romhop_ui_model::AppEvent;

use crate::Ui;

/// Overlay of current toasts (bottom-right). Handles `Activity(..)`; expiry via a timer. Also sends desktop notifications through `ui.platform.notify` using `vm::notify::notification_for`.
pub struct ToastHost {
    pub ui: Ui,
}

impl ToastHost {
    pub fn new(ui: Ui, cx: &mut Context<Self>) -> Self {
        let _ = cx;
        Self { ui }
    }

    pub fn on_event(&mut self, event: &AppEvent, cx: &mut Context<Self>) {
        let _ = (event, cx); // todo: activity
    }
}

impl Render for ToastHost {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div().child("todo: ToastHost")
    }
}

/// Session activity log page (Route::ActivityLog), newest first.
pub struct ActivityLogView {
    pub ui: Ui,
}

impl ActivityLogView {
    pub fn new(ui: Ui, cx: &mut Context<Self>) -> Self {
        let _ = cx;
        Self { ui }
    }

    pub fn on_event(&mut self, event: &AppEvent, cx: &mut Context<Self>) {
        let _ = (event, cx); // todo: activity
    }
}

impl Render for ActivityLogView {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div().child("todo: ActivityLogView")
    }
}
