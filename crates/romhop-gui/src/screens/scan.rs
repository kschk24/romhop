//! Screen `scan`. Shape and rules: see `crate` docs. View-model: `romhop_ui_model::vm::scan`.
use gpui::{ClickEvent, Context, IntoElement, ModifiersChangedEvent, Render, Window, div, prelude::*, px};
use romhop_ui_model::vm::scan::ScanVm;
use romhop_ui_model::{ActivityKind, AppEvent, CancelToken, UploadEvent};

use crate::Ui;
use crate::run_bg;
use crate::theme::theme;
use crate::widgets::{Button, ButtonKind, Checkbox, Dialog};

/// Scan summary, collisions, unmatched picker (checkboxes, select all) and Upload selected with
/// progress and log. The core upload path creates missing platforms itself, so the platform prompt
/// is shown as a notice. Close = `CloseDialog`.
pub struct ScanDialog {
    pub ui: Ui,
    vm: ScanVm,
    cancel: Option<CancelToken>,
    shift_down: bool,
}

impl ScanDialog {
    pub fn new(ui: Ui, summary: romhop_ui_model::ScanSummary, cx: &mut Context<Self>) -> Self {
        let _ = cx;
        Self {
            ui,
            vm: ScanVm::new(summary),
            cancel: None,
            shift_down: false,
        }
    }

    pub fn on_event(&mut self, event: &AppEvent, cx: &mut Context<Self>) {
        if let AppEvent::Upload(e) = event {
            if matches!(e, UploadEvent::BatchFinished { .. }) {
                self.cancel = None;
            }
            if self.vm.on_upload_event(e) {
                cx.notify();
            }
        }
    }

    fn on_modifiers(&mut self, ev: &ModifiersChangedEvent) {
        let shift = ev.modifiers.shift;
        if self.shift_down && !shift {
            self.vm.shift_released();
        }
        self.shift_down = shift;
    }

    /// A batch is running: the shell keeps the dialog alive after `CloseDialog` (spec §12.1).
    pub fn is_running(&self) -> bool {
        self.cancel.is_some()
    }

    pub fn cancel(&mut self, _cx: &mut Context<Self>) {
        self.ui.events.emit(AppEvent::CloseDialog);
    }

    fn start(&mut self, cx: &mut Context<Self>) {
        let games = self.vm.selected_candidates();
        if games.is_empty() || self.cancel.is_some() {
            return;
        }
        let cancel = CancelToken::new();
        self.cancel = Some(cancel.clone());
        let services = self.ui.services.clone();
        let events = self.ui.events.clone();
        run_bg(
            cx,
            move || services.upload.upload(games, &events, &cancel),
            |this: &mut Self, result, cx| {
                if let Err(e) = result {
                    this.ui.events.activity(ActivityKind::Error, e.to_string());
                }
                this.cancel = None;
                cx.notify();
            },
        );
        cx.notify();
    }
}

impl Render for ScanDialog {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = theme(cx);
        let unmatched = self.vm.unmatched();
        let uploading = self.cancel.is_some();
        let any_selected = (0..unmatched.len()).any(|i| self.vm.is_selected(i));

        let mut body = div().flex().flex_col().gap_2().child(self.vm.headline());
        if let Some(text) = self.vm.collisions_text() {
            body = body.child(div().text_color(t.warn).child(text));
        }

        if !unmatched.is_empty() {
            body = body.child(
                div()
                    .flex()
                    .gap_1()
                    .child(
                        Button::new("scan-all", "Select all")
                            .on_surface(t.raised)
                            .on_click(cx.listener(|this: &mut Self, _: &ClickEvent, _window, cx| {
                                this.vm.select_all();
                                cx.notify();
                            })),
                    ),
            );
            let mut list = div()
                .id("scan-list")
                .flex()
                .flex_col()
                .gap_1()
                .max_h(px(320.))
                .overflow_y_scroll();
            for (i, game) in unmatched.iter().enumerate() {
                let boxed = Checkbox::new(format!("scan-check-{i}"), self.vm.is_selected(i))
                    .on_surface(t.raised)
                    .label(game.game_name.clone())
                    .on_click(cx.listener(move |this: &mut Self, ev: &ClickEvent, _window, cx| {
                        this.vm.click(i, ev.modifiers().shift);
                        cx.notify();
                    }));
                list = list.child(
                    div()
                        .id(format!("scan-row-{i}"))
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(boxed)
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .child(div().text_xs().text_color(t.text_dim).child(self.vm.unmatched_line(i))),
                        ),
                );
            }
            body = body.child(list);
        }

        if let Some(p) = self.vm.progress_text() {
            body = body.child(div().text_color(t.text_dim).child(p));
        }
        if !self.vm.log().is_empty() {
            let mut log = div()
                .id("scan-log")
                .flex()
                .flex_col()
                .max_h(px(120.))
                .overflow_y_scroll()
                .text_xs()
                .text_color(t.text_dim);
            for line in self.vm.log() {
                log = log.child(line.clone());
            }
            body = body.child(log);
        }

        let mut footer = Vec::new();
        if let Some(cancel) = self.cancel.clone() {
            footer.push(
                Button::new("scan-stop", "Stop")
                    .on_surface(t.raised)
                    .on_click(cx.listener(move |_this: &mut Self, _: &ClickEvent, _window, _cx| cancel.cancel()))
                    .into_any_element(),
            );
        }
        footer.push(if any_selected && !uploading {
            Button::new("scan-upload", "Upload selected")
                .on_surface(t.raised)
                .primary()
                .on_click(cx.listener(|this: &mut Self, _: &ClickEvent, _window, cx| this.start(cx)))
                .into_any_element()
        } else {
            Button::new("scan-upload", "Upload selected")
                .on_surface(t.raised)
                .disabled(true)
                .into_any_element()
        });
        footer.push(
            Button::new("scan-ok", "OK")
                .on_surface(t.raised)
                .kind(if !any_selected {
                    ButtonKind::Primary
                } else {
                    ButtonKind::Secondary
                })
                .on_click(cx.listener(|this: &mut Self, _: &ClickEvent, _window, cx| this.cancel(cx)))
                .into_any_element(),
        );

        Dialog::new("Scan results", 640.)
            .body(body)
            .footer(footer)
            .on_modifiers_changed(
                cx.listener(|this: &mut Self, ev: &ModifiersChangedEvent, _, _| this.on_modifiers(ev)),
            )
    }
}
