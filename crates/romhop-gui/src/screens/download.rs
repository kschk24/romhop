//! Screen `download`. Shape and rules: see `crate` docs. View-model: `romhop_ui_model::vm::download`.
use gpui::{Context, Div, IntoElement, Render, Window, div, prelude::*, px};
use romhop_ui_model::vm::download::{DownloadVm, row_chars};
use romhop_ui_model::vm::layout;
use romhop_ui_model::{ActivityKind, AppEvent, CancelToken, DialogRequest, DownloadEvent, QueueEvent, Rom, Route};

use crate::theme::theme;
use crate::widgets::Button;
use crate::widgets::glyph::{Icon, icon_stroked};
use crate::widgets::progress::progress_bar;
use crate::widgets::tooltip::truncated;
use crate::{Ui, run_bg};

/// Footer: Download (N) and Remove, progress with Cancel, the result of the last batch. Handles `SelectionChanged`, `DownloadRequested`, `Download(..)`. Enqueues and runs `services.downloads.run_queue` via `run_bg` with its own `CancelToken`.
pub struct DownloadBar {
    pub ui: Ui,
    vm: DownloadVm,
    selected: Vec<Rom>,
    /// Token of the running batch; `None` when idle.
    cancel: Option<CancelToken>,
}

impl DownloadBar {
    pub fn new(ui: Ui, cx: &mut Context<Self>) -> Self {
        let mut bar = Self {
            ui,
            vm: DownloadVm::new(),
            selected: Vec::new(),
            cancel: None,
        };
        bar.resume_queue(cx);
        bar
    }

    /// Startup: a queue persisted by an earlier run auto-resumes (the service emits `Restored`).
    fn resume_queue(&mut self, cx: &mut Context<Self>) {
        let svc = self.ui.services.downloads.clone();
        let events = self.ui.events.clone();
        let token = CancelToken::new();
        self.cancel = Some(token.clone());
        run_bg(
            cx,
            move || {
                if svc.queue_snapshot().pending == 0 {
                    return false;
                }
                svc.run_queue(&events, &token);
                true
            },
            |this, _ran, _cx| {
                if !this.vm.is_running() {
                    this.cancel = None;
                }
            },
        );
    }

    pub fn vm(&self) -> &DownloadVm {
        &self.vm
    }

    pub fn on_event(&mut self, event: &AppEvent, cx: &mut Context<Self>) {
        match event {
            AppEvent::SelectionChanged(roms) => {
                self.selected = roms.clone();
                self.vm.set_selected_ids(roms.iter().map(|r| r.id).collect());
            }
            AppEvent::LibraryLoaded { downloaded, .. } => self.vm.set_downloaded(downloaded.iter().copied()),
            AppEvent::LocalRemoved(ids) => self.vm.mark_removed(ids),
            AppEvent::Queue(QueueEvent::Restored { count }) => {
                self.ui
                    .events
                    .activity(ActivityKind::DownloadDone, DownloadVm::resumed_message(*count));
            }
            AppEvent::Queue(ev) => self.vm.apply_queue(ev),
            AppEvent::DownloadRequested(roms) => self.start(roms.clone(), cx),
            AppEvent::Download(ev) => {
                if let Some(line) = self.vm.apply(ev) {
                    self.ui.events.activity(ActivityKind::Error, line);
                }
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
        self.vm.apply(&DownloadEvent::BatchStarted { total: roms.len() });
        let token = CancelToken::new();
        self.cancel = Some(token.clone());
        let svc = self.ui.services.downloads.clone();
        let events = self.ui.events.clone();
        // Persisted before anything runs: quitting from here on resumes at the next start.
        svc.enqueue(roms, &events);
        run_bg(
            cx,
            move || svc.run_queue(&events, &token),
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
            // Cancelled games must not come back at the next start.
            self.ui.services.downloads.drop_batch(&self.ui.events);
            cx.notify();
        }
    }

    /// Stop the running batch and drop everything queued.
    fn cancel_all(&mut self, cx: &mut Context<Self>) {
        if self.vm.request_cancel_all()
            && let Some(token) = &self.cancel
        {
            token.cancel();
        }
        let svc = self.ui.services.downloads.clone();
        let events = self.ui.events.clone();
        run_bg(cx, move || svc.clear_queue(&events), |_, _, _| {});
        cx.notify();
    }
}

impl DownloadBar {
    fn cancel_all_button(&self, cx: &mut Context<Self>) -> Button {
        Button::new("download-cancel-all", "Cancel all").on_click(cx.listener(|this, _, _, cx| this.cancel_all(cx)))
    }

    /// Label and numbers over the bar, then the cancel buttons.
    fn running_row(&self, width: f32, cx: &mut Context<Self>) -> Div {
        let t = theme(cx);
        let vm = &self.vm;
        let chars = row_chars(
            layout::footer_right(width) - layout::SIDE,
            layout::footer_compact(width),
            vm.is_cancelling(),
            vm.cancel_all_visible(),
        );
        let label = vm.running_label();
        let bar = div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap_1()
            .mr_2()
            .text_size(px(t.font_size_sm))
            .child(
                div()
                    .flex()
                    .justify_between()
                    .gap_2()
                    .child(truncated("download-label", label.clone()))
                    .child(div().flex_none().text_color(t.text_dim).child(vm.numbers(chars))),
            )
            .child(progress_bar("download-bar", label, vm.fraction(), cx));
        let cancel = Button::new("download-cancel", vm.cancel_label())
            .disabled(!vm.can_cancel())
            .on_click(cx.listener(|this, _, _, cx| this.cancel_batch(cx)));
        div()
            .child(bar)
            .child(cancel)
            .children(vm.cancel_all_visible().then(|| self.cancel_all_button(cx)))
    }

    /// Download and Remove, then what the last batch or the queue left.
    fn idle_row(&self, cx: &mut Context<Self>) -> Div {
        let t = theme(cx);
        let vm = &self.vm;
        let mut row = div();
        if vm.can_start() {
            row = row.child(
                Button::new("download-start", vm.button_label())
                    .primary()
                    .on_click(cx.listener(|this, _, _, cx| {
                        let roms = this.selected.clone();
                        this.start(roms, cx);
                    })),
            );
        }
        if vm.remove_visible() {
            row = row.child(Button::new("download-remove", vm.remove_label()).on_click(cx.listener(
                |this, _, _, _cx| {
                    let ids = this.vm.removable_ids();
                    let roms: Vec<Rom> = this.selected.iter().filter(|r| ids.contains(&r.id)).cloned().collect();
                    this.ui.events.emit(AppEvent::OpenDialog(DialogRequest::Remove(roms)));
                },
            )));
        }
        let text = |s: String, color| {
            truncated("download-status", s)
                .text_size(px(t.font_size_sm))
                .text_color(color)
        };
        // A failure says more than "N queued": it is why they are still queued.
        let failed = vm.result().is_some_and(|o| o.failed);
        if let Some(line) = vm.queued_left().filter(|_| !failed) {
            row = row.child(text(line, t.text_dim)).child(self.cancel_all_button(cx));
        } else if let Some(o) = vm.result() {
            if o.failed {
                row = row
                    .child(div().flex_none().ml_1().child(icon_stroked(Icon::Alert, t.error, 1.5)))
                    .child(text(o.text, t.error))
                    .child(Button::new("download-details", "Details").ghost().on_click(cx.listener(
                        |this, _, _, _cx| {
                            this.ui.events.emit(AppEvent::Navigate(Route::ActivityLog));
                        },
                    )))
                    .children(vm.queued_left().map(|_| self.cancel_all_button(cx)));
            } else {
                row = row.child(text(o.text, t.text_dim).ml_1());
            }
        } else if let Some(hint) = vm.idle_hint() {
            row = row.child(text(hint.into(), t.text_dim));
        }
        row
    }
}

impl Render for DownloadBar {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = theme(cx);
        let width = f32::from(window.viewport_size().width);
        let row = if self.vm.is_running() {
            self.running_row(width, cx)
        } else {
            self.idle_row(cx)
        };
        // Padding keeps the focus ring of the outer buttons inside the clipped footer.
        row.flex()
            .items_center()
            .gap_2()
            .py_1()
            .pl(px(4.))
            .ml(px(-4.))
            .text_color(t.text)
    }
}
