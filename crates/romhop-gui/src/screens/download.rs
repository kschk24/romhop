//! Screen `download`. Shape and rules: see `crate` docs. View-model: `romhop_ui_model::vm::download`.
use gpui::{Context, IntoElement, Render, Window, div, prelude::*, px, relative};
use romhop_ui_model::vm::download::{DownloadVm, PROGRESS_SCALE};
use romhop_ui_model::{AppEvent, CancelToken, DownloadEvent, Rom};

use crate::theme::theme;
use crate::widgets::{button, button_disabled};
use crate::{Ui, run_bg};

/// Bottom bar: Download (N) button, progress bar, status, Cancel. Handles `SelectionChanged`, `DownloadRequested`, `Download(..)`. Runs `services.downloads.download` via `run_bg` with its own `CancelToken`.
pub struct DownloadBar {
    pub ui: Ui,
    vm: DownloadVm,
    selected: Vec<Rom>,
    /// Token of the running batch; `None` when idle.
    cancel: Option<CancelToken>,
}

impl DownloadBar {
    pub fn new(ui: Ui, cx: &mut Context<Self>) -> Self {
        let _ = cx;
        Self {
            ui,
            vm: DownloadVm::new(),
            selected: Vec::new(),
            cancel: None,
        }
    }

    pub fn vm(&self) -> &DownloadVm {
        &self.vm
    }

    pub fn on_event(&mut self, event: &AppEvent, cx: &mut Context<Self>) {
        match event {
            AppEvent::SelectionChanged(roms) => {
                self.selected = roms.clone();
                self.vm.set_selection(roms.len());
            }
            AppEvent::DownloadRequested(roms) => self.start(roms.clone(), cx),
            AppEvent::Download(ev) => {
                self.vm.apply(ev);
                if matches!(ev, DownloadEvent::BatchFinished { .. }) {
                    self.cancel = None;
                }
            }
            _ => return,
        }
        cx.notify();
    }

    /// Start one batch. Ignored while a batch runs or when `roms` is empty.
    fn start(&mut self, roms: Vec<Rom>, cx: &mut Context<Self>) {
        if roms.is_empty() || self.vm.is_running() || self.cancel.is_some() {
            return;
        }
        // Flip to running now so a double click cannot start a second batch.
        self.vm
            .apply(&DownloadEvent::BatchStarted { total: roms.len() });
        let token = CancelToken::new();
        self.cancel = Some(token.clone());
        let svc = self.ui.services.downloads.clone();
        let events = self.ui.events.clone();
        run_bg(
            cx,
            move || svc.download(roms, &events, &token),
            |this, summary, _cx| {
                // The service's own BatchFinished may still sit in the channel; settle now anyway.
                this.cancel = None;
                if this.vm.is_running() {
                    this.vm.apply(&DownloadEvent::BatchFinished {
                        completed: summary.completed,
                        skipped: summary.skipped,
                        failed: summary.failed,
                        cancelled: summary.cancelled,
                    });
                }
            },
        );
        cx.notify();
    }

    fn cancel_batch(&mut self, cx: &mut Context<Self>) {
        if self.vm.request_cancel() {
            if let Some(token) = &self.cancel {
                token.cancel();
            }
            cx.notify();
        }
    }
}

impl Render for DownloadBar {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = theme(cx);
        let download = if self.vm.can_start() {
            button("download-start", self.vm.button_label(), true, cx).on_click(cx.listener(
                |this, _, _, cx| {
                    let roms = this.selected.clone();
                    this.start(roms, cx);
                },
            ))
        } else {
            button_disabled("download-start", self.vm.button_label(), cx)
        };

        let mut bar = div()
            .flex()
            .flex_row()
            .items_center()
            .gap(px(8.))
            .px(px(8.))
            .py(px(4.))
            .text_color(t.text)
            .child(download);

        if self.vm.is_running() {
            let frac = self.vm.progress_permille() as f32 / PROGRESS_SCALE as f32;
            bar = bar.child(
                div()
                    .w(px(180.))
                    .h(px(8.))
                    .flex_none()
                    .bg(t.border)
                    .rounded(px(t.radius))
                    .child(
                        div()
                            .h_full()
                            .w(relative(frac))
                            .bg(t.accent)
                            .rounded(px(t.radius)),
                    ),
            );
        }

        let status = self.vm.status_label();
        if !status.is_empty() {
            let color = if status.starts_with("Failed:") {
                t.error
            } else {
                t.text_dim
            };
            bar = bar.child(div().flex_1().min_w(px(0.)).text_color(color).child(status));
        }

        if self.vm.cancel_visible() {
            let cancel = if self.vm.can_cancel() {
                button("download-cancel", self.vm.cancel_label(), false, cx)
                    .on_click(cx.listener(|this, _, _, cx| this.cancel_batch(cx)))
            } else {
                button_disabled("download-cancel", self.vm.cancel_label(), cx)
            };
            bar = bar.child(cancel);
        }
        bar
    }
}
