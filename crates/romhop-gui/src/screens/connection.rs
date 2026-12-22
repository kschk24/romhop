//! RomM connection lamp in the bottom bar (TASK-072.16). Logic: `romhop_ui_model::vm::connection`.
use gpui::{Context, IntoElement, Render, Task, Window, div, prelude::*, px};
use romhop_ui_model::vm::connection::{POLL_INTERVAL, PollGate, activity_line, host_of, lamp_class, tooltip};
use romhop_ui_model::{ActivityKind, AppEvent, ConnectionState, Route};

use crate::Ui;
use crate::screens::sync::class_color;
use crate::theme::theme;

/// Lamp (reusing `screens::sync::lamp` + `class_color`) with host tooltip. Checks via
/// `SettingsService::test_connection(url, "")` on the background executor at startup, on `SettingsSaved`,
/// `ConnectionCheckRequested`, `LibraryFailed`, and every `POLL_INTERVAL` while the window is visible (`AppEvent::WindowVisible`
/// from the shell: pause while hidden in the tray, re-check once on show). Emits `AppEvent::Connection(..)`
/// and an activity line on class change. Click -> `Navigate(Route::Settings)`.
pub struct ConnectionLamp {
    pub ui: Ui,
    state: ConnectionState,
    /// Last state that was not `Checking`: the "old" side of activity lines, so a poll
    /// (settled -> Checking -> settled) logs only when the class really changed.
    settled: ConnectionState,
    romm_url: String,
    /// A check is running; a request that arrives meanwhile sets `recheck`.
    checking: bool,
    recheck: bool,
    gate: PollGate,
    _poll: Task<()>,
}

impl ConnectionLamp {
    pub fn new(ui: Ui, cx: &mut Context<Self>) -> Self {
        let poll = cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(POLL_INTERVAL).await;
                if this.update(cx, |lamp, cx| lamp.poll(cx)).is_err() {
                    break; // view gone
                }
            }
        });
        let mut lamp = Self {
            ui,
            state: ConnectionState::Unknown,
            settled: ConnectionState::Unknown,
            romm_url: String::new(),
            checking: false,
            recheck: false,
            gate: PollGate::new(true),
            _poll: poll,
        };
        lamp.check(cx);
        lamp
    }

    pub fn on_event(&mut self, event: &AppEvent, cx: &mut Context<Self>) {
        match event {
            AppEvent::SettingsSaved(_) | AppEvent::ConnectionCheckRequested | AppEvent::LibraryFailed(_) => {
                self.check(cx);
            }
            AppEvent::WindowVisible(v) if self.gate.set_visible(*v) && self.gate.poll_due(&self.state) => {
                self.check(cx);
            }
            _ => {}
        }
    }

    /// Periodic poll: skipped while the window is hidden or a check runs.
    fn poll(&mut self, cx: &mut Context<Self>) {
        if self.gate.poll_due(&self.state) {
            self.check(cx);
        }
    }

    fn set_state(&mut self, new: ConnectionState) {
        if new == self.state {
            return;
        }
        self.state = new;
        if self.state == ConnectionState::Checking {
            self.ui.events.emit(AppEvent::Connection(self.state.clone()));
            return;
        }
        let old = std::mem::replace(&mut self.settled, self.state.clone());
        if let Some(line) = activity_line(&old, &self.state, host_of(&self.romm_url)) {
            let kind = if matches!(self.state, ConnectionState::Error(_)) {
                ActivityKind::Error
            } else {
                ActivityKind::SettingsSaved
            };
            self.ui.events.activity(kind, line);
        }
        self.ui.events.emit(AppEvent::Connection(self.state.clone()));
    }

    /// Run `test_connection` off-thread (stored token). Overlapping requests collapse into one re-check.
    fn check(&mut self, cx: &mut Context<Self>) {
        if self.checking {
            self.recheck = true;
            return;
        }
        self.checking = true;
        self.set_state(ConnectionState::Checking);
        let settings = self.ui.services.settings.clone();
        crate::run_bg(
            cx,
            move || {
                let url = settings.load().romm_url;
                let result = settings.test_connection(&url, "");
                (url, result)
            },
            |this: &mut Self, (url, result), cx| {
                this.checking = false;
                this.romm_url = url;
                this.set_state(match result {
                    Ok(()) => ConnectionState::Ok,
                    Err(e) => ConnectionState::Error(e.0),
                });
                if std::mem::take(&mut this.recheck) {
                    this.check(cx);
                }
            },
        );
        cx.notify();
    }
}

/// Plain text tooltip body.
struct TipView(String);

impl Render for TipView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = theme(cx);
        div()
            .px_2()
            .py_1()
            .text_sm()
            .bg(t.panel)
            .text_color(t.text)
            .border_1()
            .border_color(t.border)
            .rounded(px(t.radius))
            .child(self.0.clone())
    }
}

impl Render for ConnectionLamp {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = theme(cx);
        let color = class_color(lamp_class(&self.state), &t);
        let text = tooltip(&self.romm_url, &self.state);
        let tip = text.clone();
        div()
            .id("connection-lamp")
            .flex()
            .items_center()
            .gap_2()
            .cursor_pointer()
            .tooltip(move |_, cx| {
                let tip = tip.clone();
                cx.new(|_| TipView(tip)).into()
            })
            .on_click(cx.listener(|this, _, _, _cx| this.ui.events.emit(AppEvent::Navigate(Route::Settings))))
            .child(div().flex_none().w(px(10.)).h(px(10.)).rounded_full().bg(color))
            .child(
                div()
                    .max_w(px(260.))
                    .text_sm()
                    .text_color(t.text_dim)
                    .truncate()
                    .child(text),
            )
    }
}
