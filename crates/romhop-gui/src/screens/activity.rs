//! Screen `activity`. Shape and rules: see `crate` docs. View-model: `romhop_ui_model::vm::activity`.
use std::time::{Duration, SystemTime};

use gpui::{Context, IntoElement, ParentElement as _, Render, Styled as _, Task, Window, div, prelude::*, px};
use romhop_ui_model::vm::activity::{ActivityVm, log_line};
use romhop_ui_model::vm::notify::notification_for;
use romhop_ui_model::{ActivityKind, AppEvent};

use crate::Ui;
use crate::run_bg;
use crate::theme::theme;

/// How often the toast host checks for expired toasts.
const TICK: Duration = Duration::from_millis(250);

/// Overlay of current toasts (top-right, below the header: never over the bottom bar or a pinned footer). Handles `Activity(..)`; expiry via a timer. Also sends desktop notifications through `ui.platform.notify` using `vm::notify::notification_for`.
pub struct ToastHost {
    pub ui: Ui,
    pub vm: ActivityVm,
    /// `Settings.desktop_notifications`, kept current by `SettingsSaved`.
    notify_enabled: bool,
    /// Window focus as of the last render (`on_event` has no window).
    window_focused: bool,
    _tick: Task<()>,
}

impl ToastHost {
    pub fn new(ui: Ui, cx: &mut Context<Self>) -> Self {
        let notify_enabled = ui.services.settings.load().desktop_notifications;
        let tick = cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(TICK).await;
                if this.update(cx, |host, cx| host.tick(cx)).is_err() {
                    break; // view gone
                }
            }
        });
        Self {
            ui,
            vm: ActivityVm::new(),
            notify_enabled,
            window_focused: true,
            _tick: tick,
        }
    }

    fn tick(&mut self, cx: &mut Context<Self>) {
        if self.vm.expire(SystemTime::now()) {
            cx.notify();
        }
    }

    pub fn on_event(&mut self, event: &AppEvent, cx: &mut Context<Self>) {
        match event {
            AppEvent::Activity(ev) => {
                self.vm.push(ev.clone());
                if let Some(n) = notification_for(ev, self.notify_enabled, self.window_focused) {
                    let platform = self.ui.platform.clone();
                    run_bg(cx, move || platform.notify(&n), |_, _, _| {});
                }
                cx.notify();
            }
            AppEvent::SettingsSaved(settings) => {
                self.notify_enabled = settings.desktop_notifications;
            }
            _ => {}
        }
    }
}

impl Render for ToastHost {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.window_focused = window.is_window_active();
        let now = SystemTime::now();
        // Keep stored toasts equal to the live ones so dismiss indexes match.
        self.vm.expire(now);
        let t = theme(cx);
        let toasts = self.vm.toasts(now).into_iter().enumerate().map(|(i, ev)| {
            let is_error = ev.is_error();
            div()
                .id(("toast", i))
                .flex()
                .items_start()
                .gap_3()
                .w(px(320.))
                .p_3()
                .rounded(px(t.radius))
                .bg(t.panel)
                .border_1()
                .border_color(if is_error { t.error } else { t.border })
                .text_color(if is_error { t.error } else { t.text })
                .text_size(px(t.font_size))
                .child(div().flex_1().min_w_0().child(ev.message.clone()))
                .child(
                    div()
                        .id(("toast-close", i))
                        .flex_none()
                        .px_2()
                        .cursor_pointer()
                        .text_color(t.text_dim)
                        .child("x")
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.vm.dismiss_toast(i);
                            cx.notify();
                        })),
                )
        });
        div()
            .absolute()
            .top(px(52.))
            .right(px(16.))
            .flex()
            .flex_col()
            .gap_2()
            .children(toasts)
    }
}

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
            .bg(t.bg)
            .text_size(px(t.font_size))
            .text_color(t.text)
            .child(div().text_color(t.text_dim).pb_2().child("Activity"))
            .children(rows)
    }
}
