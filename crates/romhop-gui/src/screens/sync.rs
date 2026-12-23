//! Screen `sync`. Shape and rules: see `crate` docs. View-model: `romhop_ui_model::vm::sync`.
use gpui::{Context, IntoElement, Render, Window};
use romhop_ui_model::vm::activity::sync_toggle_line;
use romhop_ui_model::vm::layout;
use romhop_ui_model::vm::sync::{SettingsAction, StatusClass, SyncVm};
use romhop_ui_model::{ActivityKind, AppEvent, CancelToken};

use crate::Ui;
use crate::widgets::Button;
use crate::widgets::glyph::Status;

/// Footer sync button: status glyph and text, click toggles. Owns the running `SyncService::run` (background, own `CancelToken`); starts on construction when `sync_enabled`. Toggle saves `sync_enabled` via `services.settings` and emits `SettingsSaved`. The last message is its tooltip. Handles `Sync(..)`, `SettingsSaved`.
pub struct SyncIndicator {
    pub ui: Ui,
    vm: SyncVm,
    /// Token of the running watch loop; `None` = not running.
    cancel: Option<CancelToken>,
    /// Bumped per started run, so a finished old run MUST NOT clear a newer run's token.
    run_id: u64,
}

/// The footer glyph per status class.
pub fn status_glyph(class: StatusClass) -> Status {
    match class {
        StatusClass::Off => Status::Off,
        StatusClass::Ok => Status::Ok,
        StatusClass::Busy => Status::Busy,
        StatusClass::Error => Status::Error,
    }
}

impl SyncIndicator {
    pub fn new(ui: Ui, cx: &mut Context<Self>) -> Self {
        let settings = ui.services.settings.clone();
        crate::run_bg(
            cx,
            move || settings.load(),
            |this: &mut Self, s, cx| {
                this.vm.track_settings(&s);
                if s.sync_enabled {
                    this.start(cx);
                }
            },
        );
        Self {
            ui,
            vm: SyncVm::new(false),
            cancel: None,
            run_id: 0,
        }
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
        crate::run_bg(
            cx,
            move || sync.run(&events, &token),
            move |this: &mut Self, (), _cx| {
                // Loop returned (cancelled or failed): forget its token unless a newer run replaced it.
                if this.run_id == run_id {
                    this.cancel = None;
                }
            },
        );
        cx.notify();
    }

    fn stop(&mut self, cx: &mut Context<Self>) {
        self.vm.set_enabled(false);
        if let Some(token) = self.cancel.take() {
            token.cancel();
        }
        cx.notify();
    }

    /// Cancel the running loop and start a new one that re-reads the settings.
    fn restart(&mut self, cx: &mut Context<Self>) {
        if let Some(token) = self.cancel.take() {
            token.cancel();
        }
        self.vm.begin_restart();
        self.start(cx);
        self.ui.events.activity(
            ActivityKind::SettingsSaved,
            "Sync restarted: folder or core-sort settings changed",
        );
    }

    /// Toggle click: start/stop, then persist `sync_enabled` and broadcast `SettingsSaved`.
    pub fn set_enabled(&mut self, enabled: bool, cx: &mut Context<Self>) {
        if enabled {
            self.start(cx);
        } else {
            self.stop(cx);
        }
        self.ui
            .events
            .activity(ActivityKind::SettingsSaved, sync_toggle_line(enabled));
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
                Err(e) => this
                    .ui
                    .events
                    .activity(ActivityKind::Error, format!("Could not save sync setting: {e}")),
            },
        );
    }

    pub fn on_event(&mut self, event: &AppEvent, cx: &mut Context<Self>) {
        match event {
            AppEvent::Sync(ev) => {
                self.vm.apply(ev);
                cx.notify();
            }
            AppEvent::SettingsSaved(s) => match self.vm.on_settings_saved(s) {
                SettingsAction::Start => self.start(cx),
                SettingsAction::Stop => self.stop(cx),
                SettingsAction::Restart => self.restart(cx),
                SettingsAction::Nothing => {}
            },
            AppEvent::SyncToggleRequested(on) => self.set_enabled(*on, cx),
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
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let enabled = self.vm.enabled();
        let compact = layout::footer_compact(f32::from(window.viewport_size().width));
        Button::new("sync-toggle", self.vm.button_label(compact))
            .status(status_glyph(self.vm.class()))
            .tooltip(self.vm.button_tooltip())
            .on_click(cx.listener(move |this, _, _, cx| this.set_enabled(!enabled, cx)))
    }
}
