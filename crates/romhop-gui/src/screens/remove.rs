//! Remove-from-local-library dialog (TASK-074). Logic: `romhop_ui_model::vm::remove`.
use gpui::{ClickEvent, Context, IntoElement, Render, Window, div, prelude::*, px};
use romhop_ui_model::vm::remove::{ConfirmTier, RemoveVm};
use romhop_ui_model::{ActivityKind, AppEvent, Rom};

use crate::theme::theme;
use crate::widgets::{Button, Checkbox, dialog_frame};
use crate::{Ui, run_bg};

/// Title, local-only games in red, "Also delete save files and savestates" checkbox (default off), the
/// "I understand this cannot be undone" checkbox for the Strong tier, Cancel / Remove. Remove runs
/// `LibraryService::remove_local` on the background executor, then emits `LocalRemoved(ids)`, an
/// activity line (`vm.result_line`) and `CloseDialog`; errors are shown in the dialog, no crash.
pub struct RemoveDialog {
    pub ui: Ui,
    vm: RemoveVm,
    busy: bool,
    error: Option<String>,
}

impl RemoveDialog {
    pub fn new(ui: Ui, roms: Vec<Rom>, _cx: &mut Context<Self>) -> Self {
        Self {
            ui,
            vm: RemoveVm::new(roms),
            busy: false,
            error: None,
        }
    }

    pub fn on_event(&mut self, _event: &AppEvent, _cx: &mut Context<Self>) {}

    fn confirm(&mut self, cx: &mut Context<Self>) {
        if self.busy || !self.vm.can_confirm() {
            return;
        }
        self.busy = true;
        self.error = None;
        let roms = self.vm.roms().to_vec();
        let delete_saves = self.vm.delete_saves();
        let services = self.ui.services.clone();
        run_bg(
            cx,
            move || services.library.remove_local(&roms, delete_saves),
            |this: &mut Self, result, _cx| {
                this.busy = false;
                match result {
                    Ok(summary) => {
                        let line = this.vm.result_line(&summary);
                        let kind = if summary.errors.is_empty() {
                            ActivityKind::DownloadDone
                        } else {
                            ActivityKind::Error
                        };
                        this.ui.events.activity(kind, line);
                        if !summary.removed_ids.is_empty() {
                            this.ui.events.emit(AppEvent::LocalRemoved(summary.removed_ids));
                        }
                        this.ui.events.emit(AppEvent::CloseDialog);
                    }
                    Err(e) => this.error = Some(e.to_string()),
                }
            },
        );
        cx.notify();
    }
}

impl Render for RemoveDialog {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = theme(cx);
        let mut body = div().flex().flex_col().gap_2().min_w(px(420.)).child(self.vm.title());

        let local_only = self.vm.local_only();
        if !local_only.is_empty() {
            let mut list = div().flex().flex_col().text_color(t.error);
            for rom in local_only {
                list = list.child(rom.name.clone());
            }
            body = body
                .child(
                    div()
                        .text_color(t.error)
                        .child("Not on the server, these cannot be downloaded again:"),
                )
                .child(list);
        }

        body = body.child(
            Checkbox::new("remove-saves", self.vm.delete_saves())
                .label("Also delete save files and savestates")
                .on_click(cx.listener(|this: &mut Self, _: &ClickEvent, _window, cx| {
                    let on = !this.vm.delete_saves();
                    this.vm.set_delete_saves(on);
                    cx.notify();
                })),
        );

        if self.vm.tier() == ConfirmTier::Strong {
            body = body.child(
                Checkbox::new("remove-understood", self.vm.understood())
                    .label("I understand this cannot be undone")
                    .on_click(cx.listener(|this: &mut Self, _: &ClickEvent, _window, cx| {
                        let on = !this.vm.understood();
                        this.vm.set_understood(on);
                        cx.notify();
                    })),
            );
        }

        if let Some(err) = &self.error {
            body = body.child(div().text_color(t.error).child(err.clone()));
        }

        let footer = vec![
            Button::new("remove-cancel", "Cancel")
                .on_click(cx.listener(|this: &mut Self, _: &ClickEvent, _window, _cx| {
                    if !this.busy {
                        this.ui.events.emit(AppEvent::CloseDialog);
                    }
                }))
                .into_any_element(),
            if self.vm.can_confirm() && !self.busy {
                Button::new("remove-confirm", "Remove")
                    .primary()
                    .on_click(cx.listener(|this: &mut Self, _: &ClickEvent, _window, cx| this.confirm(cx)))
                    .into_any_element()
            } else {
                Button::new("remove-confirm", if self.busy { "Removing…" } else { "Remove" })
                    .disabled(true)
                    .into_any_element()
            },
        ];

        dialog_frame("Remove from local library", body.into_any_element(), footer, cx)
    }
}
