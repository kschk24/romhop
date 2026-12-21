//! Screen `sync`. Shape and rules: see `crate` docs. View-model: `romhop_ui_model::vm::sync`.
use gpui::{Context, IntoElement, Render, Rgba, Window, div, prelude::*, px};
use romhop_ui_model::vm::sync::{StatusClass, SyncVm};
use romhop_ui_model::{AppEvent, CancelToken, Route};

use crate::Ui;
use crate::theme::{Theme, theme};
use crate::widgets::button;

/// Bottom-bar status dot + label + on/off toggle. Owns the running `SyncService::run` (background, own `CancelToken`); starts on construction when `sync_enabled`. Toggle saves `sync_enabled` via `services.settings` and emits `SettingsSaved`. Click on label = `Navigate(Settings)`. Handles `Sync(..)`, `SettingsSaved`.
pub struct SyncIndicator {
    pub ui: Ui,
    vm: SyncVm,
    /// Token of the running watch loop; `None` = not running.
    cancel: Option<CancelToken>,
    /// Bumped per started run, so a finished old run never clears a newer run's token.
    run_id: u64,
}

/// Dot color per status class: grey off, green watching, amber busy, red error.
pub fn class_color(class: StatusClass, t: &Theme) -> Rgba {
    match class {
        StatusClass::Off => t.text_dim,
        StatusClass::Ok => t.ok,
        StatusClass::Busy => t.warn,
        StatusClass::Error => t.error,
    }
}

impl SyncIndicator {
    pub fn new(ui: Ui, cx: &mut Context<Self>) -> Self {
        let settings = ui.services.settings.clone();
        crate::run_bg(cx, move || settings.load().sync_enabled, |this: &mut Self, enabled, cx| {
            if enabled {
                this.start(cx);
            }
        });
        Self { ui, vm: SyncVm::new(false), cancel: None, run_id: 0 }
    }

    pub fn vm(&self) -> &SyncVm {
        &self.vm
    }

    /// Start the watch loop on the background executor (no-op when running).
    fn start(&mut self, cx: &mut Context<Self>) {
        self.vm.set_enabled(true);
        if self.cancel.is_some() {
            return;
        }
        let token = CancelToken::new();
        self.cancel = Some(token.clone());
        let sync = self.ui.services.sync.clone();
        let events = self.ui.events.clone();
        self.run_id += 1;
        let run_id = self.run_id;
        crate::run_bg(cx, move || sync.run(&events, &token), move |this: &mut Self, (), _cx| {
            // Loop returned (cancelled or failed): forget its token unless a newer run replaced it.
            if this.run_id == run_id {
                this.cancel = None;
            }
        });
        cx.notify();
    }

    fn stop(&mut self, cx: &mut Context<Self>) {
        self.vm.set_enabled(false);
        if let Some(token) = self.cancel.take() {
            token.cancel();
        }
        cx.notify();
    }

    /// Toggle click: start/stop, then persist `sync_enabled` and broadcast `SettingsSaved`.
    pub fn set_enabled(&mut self, enabled: bool, cx: &mut Context<Self>) {
        if enabled {
            self.start(cx);
        } else {
            self.stop(cx);
        }
        let settings = self.ui.services.settings.clone();
        crate::run_bg(
            cx,
            move || {
                let mut s = settings.load();
                s.sync_enabled = enabled;
                settings.save(&s).map(|()| s)
            },
            |this: &mut Self, res, _cx| match res {
                Ok(s) => this.ui.events.emit(AppEvent::SettingsSaved(Box::new(s))),
                Err(e) => this.ui.events.activity(romhop_ui_model::ActivityKind::Error, format!("Could not save sync setting: {e}")),
            },
        );
    }

    pub fn on_event(&mut self, event: &AppEvent, cx: &mut Context<Self>) {
        match event {
            AppEvent::Sync(ev) => {
                self.vm.apply(ev);
                cx.notify();
            }
            // Settings view saved: reconcile (our own save matches already and is a no-op).
            AppEvent::SettingsSaved(s) if s.sync_enabled != self.vm.enabled() => {
                if s.sync_enabled {
                    self.start(cx);
                } else {
                    self.stop(cx);
                }
            }
            AppEvent::Quit => {
                if let Some(token) = self.cancel.take() {
                    token.cancel();
                }
            }
            _ => {}
        }
    }
}

impl Render for SyncIndicator {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = theme(cx);
        let enabled = self.vm.enabled();
        let color = class_color(self.vm.class(), &t);
        let toggle = button("sync-toggle", if enabled { "Sync: on" } else { "Sync: off" }, enabled, cx)
            .on_click(cx.listener(move |this, _, _, cx| this.set_enabled(!enabled, cx)));
        div()
            .flex()
            .items_center()
            .gap_2()
            .child(
                div()
                    .id("sync-status")
                    .flex()
                    .items_center()
                    .gap_1()
                    .cursor_pointer()
                    .max_w(px(360.))
                    .on_click(cx.listener(|this, _, _, _cx| this.ui.events.emit(AppEvent::Navigate(Route::Settings))))
                    .child(div().flex_none().w(px(10.)).h(px(10.)).rounded_full().bg(color))
                    .child(div().text_sm().text_color(t.text_dim).truncate().child(self.vm.label())),
            )
            .child(toggle)
    }
}
