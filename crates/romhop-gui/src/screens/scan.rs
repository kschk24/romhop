//! Scan result dialog (spec §12.3). View-model: `romhop_ui_model::vm::scan`; list and batch parts
//! come from [`super::upload`].
use gpui::{
    AnyElement, ClickEvent, Context, IntoElement, KeyDownEvent, ModifiersChangedEvent, Render, Window, div, prelude::*,
    px,
};
use romhop_ui_model::vm::scan::{self as vm, ScanVm};
use romhop_ui_model::vm::upload::{DIALOG_W, list_height};
use romhop_ui_model::{AppEvent, CancelToken};

use super::upload::{
    ListHandles, ListKey, batch_status, close_button, dialog_button, list_box, list_key, list_row, note,
    running_footer, selected_count, shift_released, spawn_batch, upload_button,
};
use crate::Ui;
use crate::run_bg;
use crate::theme::theme;
use crate::widgets::glyph::Icon;
use crate::widgets::tooltip::truncated;
use crate::widgets::{Checkbox, Dialog};

const TITLE: &str = "Scan finished";

/// The unmatched games with checkboxes and their upload. Close and Escape emit `CloseDialog`; the
/// shell keeps a running dialog and shows it again.
pub struct ScanDialog {
    pub ui: Ui,
    vm: ScanVm,
    cancel: CancelToken,
    list: ListHandles,
    shift_down: bool,
}

impl ScanDialog {
    pub fn new(ui: Ui, summary: romhop_ui_model::ScanSummary, cx: &mut Context<Self>) -> Self {
        let scan = ScanVm::new(summary);
        if !scan.unmatched().is_empty() {
            let services = ui.services.clone();
            let slugs: Vec<String> = scan.unmatched().iter().map(|g| g.platform_slug.clone()).collect();
            run_bg(
                cx,
                move || {
                    let names: Vec<String> = slugs.iter().map(|s| services.library.platform_name(s)).collect();
                    (names, services.upload.candidates().unwrap_or_default())
                },
                |this: &mut Self, (names, candidates), _| {
                    for (i, name) in names.into_iter().enumerate() {
                        this.vm.set_platform_name(i, name);
                    }
                    this.vm.resolve(&candidates);
                },
            );
        }
        Self {
            ui,
            vm: scan,
            cancel: CancelToken::new(),
            list: ListHandles::new(cx),
            shift_down: false,
        }
    }

    pub fn on_event(&mut self, event: &AppEvent, cx: &mut Context<Self>) {
        if let AppEvent::Upload(e) = event {
            self.vm.apply(e);
            cx.notify();
        }
    }

    /// A batch is running: the shell keeps the dialog alive after `CloseDialog` (spec §12.1).
    pub fn is_running(&self) -> bool {
        self.vm.batch().is_running()
    }

    pub fn cancel(&mut self, _cx: &mut Context<Self>) {
        self.ui.events.emit(AppEvent::CloseDialog);
    }

    fn start(&mut self, cx: &mut Context<Self>) {
        if let Some(games) = self.vm.start() {
            self.cancel = CancelToken::new();
            spawn_batch(&self.ui, games, self.cancel.clone(), cx);
            cx.notify();
        }
    }

    fn stop(&mut self, cx: &mut Context<Self>) {
        self.cancel.cancel();
        self.vm.stop();
        cx.notify();
    }

    fn list(&self, height: f32, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let t = theme(cx);
        let ringed = self.list.focus.is_focused(window) && window.last_input_was_keyboard();
        let rows = self.vm.unmatched().iter().enumerate().map(|(i, game)| {
            let disabled = self.vm.row_disabled(i);
            list_row(
                ("scan-row", i),
                vm::ROW_H,
                disabled,
                ringed && i == self.vm.cursor(),
                &t,
            )
            .child(
                Checkbox::new(("scan-check", i), self.vm.is_selected(i))
                    .aria_label(game.game_name.clone())
                    .on_surface(t.bg)
                    .disabled(disabled)
                    .tab_stop(false),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(truncated(("scan-name", i), game.game_name.clone()))
                    .child(
                        div()
                            .text_size(px(t.font_size_sm))
                            .text_color(t.text_dim)
                            .child(self.vm.unmatched_line(i).to_owned()),
                    ),
            )
            .on_click(cx.listener(move |this: &mut Self, ev: &ClickEvent, window, cx| {
                if !matches!(ev, ClickEvent::Keyboard(_)) {
                    window.focus(&this.list.focus, cx);
                    this.vm.click(i, ev.modifiers().shift);
                    cx.notify();
                }
            }))
            .into_any_element()
        });
        let rows: Vec<_> = rows.collect();
        list_box("scan-list", "Games not found in RomM", &self.list, height, rows, cx)
            .on_key_down(cx.listener(|this: &mut Self, ev: &KeyDownEvent, _, cx| {
                match list_key(ev) {
                    Some(ListKey::Move(dir)) => {
                        this.vm.move_cursor(dir);
                        this.list.scroll.scroll_to_item(this.vm.cursor());
                    }
                    Some(ListKey::Toggle { shift }) => this.vm.toggle_cursor(shift),
                    None => return,
                }
                cx.stop_propagation();
                cx.notify();
            }))
            .into_any_element()
    }
}

impl Render for ScanDialog {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = theme(cx);
        let collisions = self.vm.collisions_text();
        let mut body = div().flex().flex_col().gap_3();

        if let Some((text, found)) = self.vm.everything_found() {
            body = body.child(if found {
                note(Icon::Check, t.ok, "").child(div().flex_1().text_color(t.text).child(text))
            } else {
                div().child(text)
            });
            body = body.children(collisions.map(|c| note(Icon::Alert, t.warn, c)));
            let close = dialog_button("dialog-close", "Close", &t)
                .primary()
                .on_click(cx.listener(|this: &mut Self, _: &ClickEvent, _, cx| this.cancel(cx)))
                .into_any_element();
            return Dialog::new(TITLE, DIALOG_W).body(body).footer(vec![close]);
        }

        // Headline, hint and toolbar, then what only some states show.
        let mut other = 128.;
        body = body.child(self.vm.headline());
        if let Some(c) = collisions {
            body = body.child(note(Icon::Alert, t.warn, c));
            other += 52.;
        }
        body = body.child(
            div()
                .text_size(px(t.font_size_sm))
                .text_color(t.text_dim)
                .child(self.vm.hint()),
        );
        body = body.child(
            div()
                .flex()
                .items_center()
                .gap_3()
                .child(
                    dialog_button("scan-all", "Select all", &t)
                        .ghost()
                        .disabled(!self.vm.can_select_all())
                        .on_click(cx.listener(|this: &mut Self, _: &ClickEvent, _, cx| {
                            this.vm.select_all();
                            cx.notify();
                        })),
                )
                .child(selected_count(self.vm.selected_count(), &t)),
        );

        let batch = self.vm.batch();
        let log: Vec<String> = if batch.is_running() {
            batch.log_tail().to_vec()
        } else {
            Vec::new()
        };
        if batch.progress().is_some() {
            other += 42. + if log.is_empty() { 0. } else { 44. };
        } else if let Some(o) = batch.outcome() {
            other += if o.reason.is_some() { 52. } else { 32. };
        }
        let height = list_height(vm::DIALOG_H, f32::from(window.viewport_size().height), other);
        body = body.child(self.list(height, window, cx));

        let batch = self.vm.batch();
        body = body.children(batch_status(batch, cx));
        if !log.is_empty() {
            body = body.child(
                div()
                    .flex()
                    .flex_col()
                    .text_size(px(t.font_size_sm))
                    .text_color(t.text_dim)
                    .children(
                        log.into_iter()
                            .enumerate()
                            .map(|(i, line)| truncated(("scan-log", i), line)),
                    ),
            );
        }

        let footer = if batch.is_running() {
            running_footer(batch.phase(), Self::cancel, Self::stop, cx)
        } else {
            vec![
                close_button(cx, Self::cancel),
                upload_button("scan-upload", self.vm.selected_count(), Self::start, &t, cx),
            ]
        };

        Dialog::new(TITLE, DIALOG_W)
            .height(vm::DIALOG_H)
            .body(body)
            .footer(footer)
            .on_modifiers_changed(cx.listener(|this: &mut Self, ev: &ModifiersChangedEvent, _, _| {
                if shift_released(&mut this.shift_down, ev) {
                    this.vm.shift_released();
                }
            }))
    }
}
