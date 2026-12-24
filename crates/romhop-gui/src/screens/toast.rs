//! Screen `toast`. Shape and rules: see `crate` docs. View-model: `romhop_ui_model::vm::toast`.
use std::time::Duration;

use gpui::{Context, IntoElement, Render, Role, Task, Window, div, prelude::*, px};
use romhop_ui_model::vm::notify::notification_for;
use romhop_ui_model::vm::toast::ToastVm;
use romhop_ui_model::{AppEvent, ConnectionState};

use crate::Ui;
use crate::run_bg;
use crate::theme::theme;
use crate::widgets::focus::ring;
use crate::widgets::glyph::{Icon, icon_stroked};

/// How often the toast host checks for expired toasts.
const TICK: Duration = Duration::from_millis(250);

/// The stack of current toasts; the shell positions it (spec §5.5). Handles `Activity(..)`; expiry via a timer. Also sends desktop notifications through `ui.platform.notify` using `vm::notify::notification_for`.
pub struct ToastHost {
    pub ui: Ui,
    pub vm: ToastVm,
    /// `Settings.desktop_notifications`, kept current by `SettingsSaved`.
    notify_enabled: bool,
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
            vm: ToastVm::new(),
            notify_enabled,
            _tick: tick,
        }
    }

    fn tick(&mut self, cx: &mut Context<Self>) {
        if self.vm.expire(cx.background_executor().now()) {
            cx.notify();
        }
    }

    pub fn on_event(&mut self, event: &AppEvent, cx: &mut Context<Self>) {
        match event {
            AppEvent::Activity(ev) if self.vm.announces(ev) => {
                self.vm.push(ev.clone(), cx.background_executor().now());
                // Read focus now: a window closed to the tray no longer renders, so a cached value goes stale.
                let focused = cx.active_window().is_some();
                if let Some(n) = notification_for(ev, self.notify_enabled, focused) {
                    let platform = self.ui.platform.clone();
                    run_bg(cx, move || platform.notify(&n), |_, _, _| {});
                }
                cx.notify();
            }
            AppEvent::Connection(ConnectionState::Ok) => self.vm.connected(),
            AppEvent::SettingsSaved(settings) => {
                self.notify_enabled = settings.desktop_notifications;
            }
            _ => {}
        }
    }
}

impl Render for ToastHost {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let now = cx.background_executor().now();
        // Keep stored toasts equal to the live ones so dismiss indexes match.
        self.vm.expire(now);
        let t = theme(cx);
        let toasts = self.vm.toasts(now).into_iter().enumerate().map(|(i, ev)| {
            let (mark, color, edge, edge_w) = if ev.is_error() {
                (Icon::Alert, t.error, t.error, 1.5)
            } else {
                (Icon::Info, t.text_dim, t.border_strong, 1.)
            };
            let toast = div()
                .id(("toast", i))
                .flex()
                .items_start()
                .gap_2()
                .w(px(320.))
                .p_2()
                .rounded(px(t.radius))
                .bg(t.raised)
                .border(px(edge_w))
                .border_color(edge)
                .text_color(t.text)
                .text_size(px(t.font_size))
                .occlude();
            toast
                .child(div().flex_none().pt_1().child(icon_stroked(mark, color, 1.5)))
                .child(div().flex_1().min_w_0().pt(px(3.)).child(ev.message.clone()))
                .child(
                    div()
                        .id(("toast-close", i))
                        .flex_none()
                        .size(px(24.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(px(t.radius_sm))
                        .bg(t.raised)
                        .cursor_pointer()
                        .role(Role::Button)
                        .aria_label("Dismiss")
                        .tab_index(0)
                        .hover(move |s| s.bg(t.control))
                        .focus_visible(move |s| s.shadow(ring(&t, t.raised)))
                        .child(icon_stroked(Icon::Close, t.text_dim, 1.5))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.vm.dismiss_toast(i);
                            cx.notify();
                        })),
                )
        });
        div().flex().flex_col().gap_2().children(toasts)
    }
}
