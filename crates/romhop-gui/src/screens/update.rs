//! Screen `update`. Shape and rules: see `crate` docs. View-model: `romhop_ui_model::vm::update`.
use gpui::{Context, IntoElement, Render, Window, div, prelude::*, px};
use romhop_ui_model::events::UpdateEvent;
use romhop_ui_model::services::UpdateInfo;
use romhop_ui_model::vm::layout;
use romhop_ui_model::vm::update::{BannerButton, BannerState, Retry, UpdateAction, UpdateVm, should_check_on_start};
use romhop_ui_model::{ActivityKind, AppEvent};

use crate::theme::theme;
use crate::widgets::Button;
use crate::widgets::glyph::{Icon, icon_stroked};
use crate::widgets::progress::progress_bar;
use crate::widgets::tooltip::tooltip;
use crate::{Ui, run_bg};

/// Below this slot width the hint is a tooltip (spec §5.4).
const HINT_MIN_SLOT: f32 = 600.;

/// Header banner: Update available / downloading / Restart now / Later. Checks on construction when `should_check_on_start(settings.auto_update_check)`. Handles `Update(..)`, `UpdateCheckRequested`, `Downloads`, `UpdateReached`.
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
        this.vm.apply_downloads(&this.ui.services.downloads.state());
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
                if self.vm.take_restart() {
                    self.on_restart_clicked(cx);
                }
                self.release_queue();
            }
            AppEvent::UpdateCheckRequested => {
                self.vm.begin_manual_check();
                self.check(cx);
            }
            AppEvent::Downloads(state) => self.vm.apply_downloads(state),
            AppEvent::UpdateReached => {
                if let Some(info) = self.vm.update_reached() {
                    self.install(info, cx);
                } else if self.vm.take_recheck() {
                    // The row survived a restart, so the update to install was forgotten: look it up again.
                    self.check(cx);
                } else if self.vm.take_restart() {
                    self.on_restart_clicked(cx);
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
                Err(e) => UpdateEvent::CheckFailed(e.0),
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

    /// "Queue update": the update row goes behind the running downloads.
    fn on_queue_clicked(&mut self) {
        if let Some(version) = self.vm.request_queue() {
            let downloads = &self.ui.services.downloads;
            downloads.add_update(Some(version));
            self.vm.apply_downloads(&downloads.state());
        }
    }

    /// The queue's update will not happen: the games below its row go on.
    fn release_queue(&mut self) {
        if self.vm.take_continue() {
            self.ui.services.downloads.continue_after_update();
        }
    }

    fn install(&mut self, info: UpdateInfo, cx: &mut Context<Self>) {
        self.vm.begin_install(&info);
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
        if !self.vm.begin_restart() {
            return;
        }
        let svc = self.ui.services.update.clone();
        run_bg(
            cx,
            move || svc.restart(),
            |this, res, cx| {
                match res {
                    Ok(()) => this.ui.events.emit(AppEvent::Quit),
                    Err(e) => this.ui.events.emit(AppEvent::Update(UpdateEvent::Failed(e.0))),
                }
                cx.notify();
            },
        );
    }

    fn on_click(&mut self, button: BannerButton, cx: &mut Context<Self>) {
        match button {
            BannerButton::Update => self.on_update_clicked(cx),
            BannerButton::QueueUpdate => self.on_queue_clicked(),
            BannerButton::RestartNow => self.on_restart_clicked(cx),
            BannerButton::TryAgain => match self.vm.retry() {
                Some(Retry::Install(info)) => self.install(info, cx),
                Some(Retry::Check) => self.check(cx),
                None => {}
            },
            BannerButton::Later => {
                self.vm.dismiss();
                self.release_queue();
            }
        }
        cx.notify();
    }
}

impl Render for UpdateBanner {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let state = self.vm.state().clone();
        if state == BannerState::Hidden {
            return div();
        }
        let t = theme(cx);
        let slot = f32::from(window.viewport_size().width) - layout::BANNER_X - layout::SIDE;
        let (mark, mark_color, text_color) = match state {
            BannerState::Failed(_) => (Icon::Alert, t.error, t.error),
            _ => (Icon::Update, t.accent, t.text),
        };
        let message = self.vm.message();
        let hint = self.vm.hint();
        // Too narrow for the hint: it becomes the message's tooltip.
        let inline_hint = slot >= HINT_MIN_SLOT;
        let tip = match (&state, inline_hint) {
            (BannerState::Failed(_), _) => Some(message.clone()),
            (_, false) if !hint.is_empty() => Some(hint.to_string()),
            _ => None,
        };
        let mut bar = div()
            .flex()
            .items_center()
            .justify_end()
            .gap_3()
            .min_w_0()
            // Sits in the header: a press here MUST NOT move the window.
            .occlude()
            // Room for the focus ring of the last button.
            .pr_1()
            .text_color(t.text)
            .child(div().flex_none().child(icon_stroked(mark, mark_color, 2.)))
            .child(
                div()
                    .id("update-message")
                    .min_w_0()
                    .truncate()
                    .text_color(text_color)
                    .when_some(tip, |d, text| d.tooltip(tooltip(text)))
                    .child(message.clone()),
            );
        if inline_hint && !hint.is_empty() {
            bar = bar.child(div().flex_none().text_color(t.text_dim).child(hint));
        }
        if let BannerState::Downloading { percent } = state {
            let fraction = Some(f32::from(percent) / 100.);
            bar = bar.child(div().flex_none().w(px(120.)).child(progress_bar(
                "update-progress",
                message,
                fraction,
                4.,
                cx,
            )));
        }
        bar.children(self.vm.buttons().into_iter().map(|b| {
            let button =
                Button::new(b.label(), b.label()).on_click(cx.listener(move |this, _, _, cx| this.on_click(b, cx)));
            if b == BannerButton::Later {
                button.ghost()
            } else {
                button
            }
        }))
    }
}
