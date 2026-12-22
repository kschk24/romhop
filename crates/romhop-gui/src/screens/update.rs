//! Screen `update`. Shape and rules: see `crate` docs. View-model: `romhop_ui_model::vm::update`.
use gpui::{Context, IntoElement, ParentElement as _, Render, Styled as _, Window, div};
use romhop_ui_model::events::UpdateEvent;
use romhop_ui_model::services::UpdateInfo;
use romhop_ui_model::vm::update::{BannerState, UpdateAction, UpdateVm, should_check_on_start};
use romhop_ui_model::{ActivityKind, AppEvent};

use crate::theme::theme;
use crate::widgets::Button;
use crate::{Ui, run_bg};

/// Top banner: Update available / downloading / Restart now / Later. Checks on construction when `should_check_on_start(settings.auto_update_check)`. Handles `Update(..)`, `SettingsSaved`.
pub struct UpdateBanner {
    pub ui: Ui,
    vm: UpdateVm,
}

impl UpdateBanner {
    pub fn new(ui: Ui, cx: &mut Context<Self>) -> Self {
        let settings = ui.services.settings.load();
        let mut this = Self {
            ui,
            vm: UpdateVm::new(),
        };
        if should_check_on_start(settings.auto_update_check) {
            this.check(cx);
        }
        this
    }

    pub fn on_event(&mut self, event: &AppEvent, cx: &mut Context<Self>) {
        match event {
            AppEvent::Update(ev) => {
                self.vm.apply(ev);
                if let Some(out) = self.vm.take_manual_outcome() {
                    let kind = if out.is_error {
                        ActivityKind::Error
                    } else {
                        ActivityKind::SettingsSaved
                    };
                    self.ui.events.activity(kind, out.message);
                }
                if let Some(info) = self.vm.take_install_ready() {
                    self.install(info, cx);
                }
            }
            AppEvent::UpdateCheckRequested => {
                self.vm.begin_manual_check();
                self.check(cx);
            }
            AppEvent::Download(ev) => self.vm.apply_download(ev),
            AppEvent::Queue(ev) => {
                if let Some(info) = self.vm.apply_queue(ev) {
                    self.install(info, cx);
                } else if self.vm.take_recheck() {
                    // Barrier survived a restart, so the update to install was forgotten: look it up again.
                    self.check(cx);
                }
            }
            _ => return,
        }
        cx.notify();
    }

    /// Startup/manual check on the background executor; the result goes out as `AppEvent::Update`.
    fn check(&mut self, cx: &mut Context<Self>) {
        let svc = self.ui.services.update.clone();
        let include = self.ui.services.settings.load().update_include_prereleases;
        run_bg(
            cx,
            move || match svc.check(include) {
                Ok(Some(info)) => UpdateEvent::Available(info),
                Ok(None) => UpdateEvent::UpToDate,
                Err(e) => UpdateEvent::Failed(e.0),
            },
            |this, ev, cx| {
                this.ui.events.emit(AppEvent::Update(ev));
                cx.notify();
            },
        );
    }

    fn on_update_clicked(&mut self, cx: &mut Context<Self>) {
        // Blocked/Queued states have no Update button; guard anyway.
        if self.vm.action() != Some(UpdateAction::InstallNow) {
            return;
        }
        let BannerState::Available(info) = self.vm.state().clone() else {
            return;
        };
        self.install(info, cx);
    }

    /// "Queue update": persist a barrier behind the running downloads.
    fn on_queue_clicked(&mut self, cx: &mut Context<Self>) {
        if !self.vm.request_queue() {
            return;
        }
        let svc = self.ui.services.downloads.clone();
        let events = self.ui.events.clone();
        run_bg(cx, move || svc.enqueue_update(&events), |_this, (), cx| cx.notify());
        cx.notify();
    }

    fn install(&mut self, info: UpdateInfo, cx: &mut Context<Self>) {
        let svc = self.ui.services.update.clone();
        let events = self.ui.events.clone();
        run_bg(
            cx,
            move || svc.install(&info, &events),
            |this, res, cx| {
                if let Err(e) = res {
                    this.ui.events.emit(AppEvent::Update(UpdateEvent::Failed(e.0)));
                }
                cx.notify();
            },
        );
    }

    fn on_restart_clicked(&mut self, cx: &mut Context<Self>) {
        let svc = self.ui.services.update.clone();
        run_bg(
            cx,
            move || svc.restart(),
            |this, res, cx| {
                if let Err(e) = res {
                    this.ui.events.emit(AppEvent::Update(UpdateEvent::Failed(e.0)));
                }
                cx.notify();
            },
        );
    }

    fn on_later_clicked(&mut self, cx: &mut Context<Self>) {
        self.vm.dismiss();
        cx.notify();
    }
}

impl Render for UpdateBanner {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let state = self.vm.state().clone();
        if state == BannerState::Hidden {
            return div();
        }
        let t = theme(cx);
        let mut bar = div()
            .flex()
            .items_center()
            .gap_2()
            .p_2()
            .bg(t.panel)
            .border_b_1()
            .border_color(t.border)
            .text_color(t.text)
            .child(self.vm.message());
        match state {
            BannerState::Available(_) => {
                let hint = self.vm.hint();
                if !hint.is_empty() {
                    bar = bar.child(div().text_color(t.text_dim).child(hint));
                }
                match self.vm.action() {
                    Some(UpdateAction::Blocked) => {
                        bar = bar.child(Button::new("update-now", "Update").disabled(true)).child(
                            Button::new("update-queue", "Queue update")
                                .primary()
                                .on_click(cx.listener(|this, _event, _window, cx| this.on_queue_clicked(cx))),
                        );
                    }
                    Some(UpdateAction::Queued) => {}
                    _ => {
                        bar = bar.child(
                            Button::new("update-now", "Update")
                                .primary()
                                .on_click(cx.listener(|this, _event, _window, cx| this.on_update_clicked(cx))),
                        );
                    }
                }
                bar = bar.child(
                    Button::new("update-later", "Later")
                        .on_click(cx.listener(|this, _event, _window, cx| this.on_later_clicked(cx))),
                );
            }
            BannerState::ReadyToRestart => {
                bar = bar
                    .child(
                        Button::new("update-restart", "Restart now")
                            .primary()
                            .on_click(cx.listener(|this, _event, _window, cx| this.on_restart_clicked(cx))),
                    )
                    .child(
                        Button::new("update-later", "Later")
                            .on_click(cx.listener(|this, _event, _window, cx| this.on_later_clicked(cx))),
                    );
            }
            BannerState::Failed(_) => {
                bar = bar.child(
                    Button::new("update-later", "Later")
                        .on_click(cx.listener(|this, _event, _window, cx| this.on_later_clicked(cx))),
                );
            }
            BannerState::Downloading { .. } | BannerState::Hidden => {}
        }
        bar
    }
}
