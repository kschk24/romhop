//! Remove-from-local-library dialog. Logic: `romhop_ui_model::vm::remove`.
use gpui::{ClickEvent, Context, FocusHandle, IntoElement, Render, SharedString, Window, div, prelude::*, px};
use romhop_ui_model::vm::remove::{ConfirmTier, RemoveOutcome, RemoveVm, outcome};
use romhop_ui_model::{ActivityKind, AppEvent, Rom};

use super::upload::{close_button, dialog_button, note};
use crate::theme::{Theme, theme};
use crate::widgets::glyph::Icon;
use crate::widgets::{Checkbox, Dialog};
use crate::{Ui, run_bg};

const ROW_H: f32 = 24.;

/// Top to bottom: title; the plain explanation, or the alert with the local-only games and the
/// "I understand this cannot be undone" checkbox; the "Also delete save files and savestates"
/// checkbox (default off); Cancel (focused at start) and the red remove button.
///
/// Remove runs `LibraryService::remove_local` on the background executor, then emits
/// `LocalRemoved(ids)` and an activity line. The dialog closes when everything went and otherwise
/// stays open with the reason.
pub struct RemoveDialog {
    pub ui: Ui,
    vm: RemoveVm,
    busy: bool,
    /// `Nothing` or `Partial` after a run that failed.
    failed: Option<RemoveOutcome>,
    cancel_focus: FocusHandle,
    focus_start: bool,
}

impl RemoveDialog {
    pub fn new(ui: Ui, roms: Vec<Rom>, cx: &mut Context<Self>) -> Self {
        Self {
            ui,
            vm: RemoveVm::new(roms),
            busy: false,
            failed: None,
            cancel_focus: cx.focus_handle(),
            focus_start: true,
        }
    }

    pub fn on_event(&mut self, _event: &AppEvent, _cx: &mut Context<Self>) {}

    /// Close without removing; ignored while files are being deleted.
    pub fn cancel(&mut self, _cx: &mut Context<Self>) {
        if !self.busy {
            self.ui.events.emit(AppEvent::CloseDialog);
        }
    }

    fn confirm(&mut self, cx: &mut Context<Self>) {
        if self.busy || !self.vm.can_confirm() {
            return;
        }
        self.busy = true;
        self.failed = None;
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
                        let outcome = outcome(&summary);
                        if !summary.removed_ids.is_empty() {
                            this.ui.events.emit(AppEvent::LocalRemoved(summary.removed_ids));
                        }
                        match outcome {
                            RemoveOutcome::Done => this.ui.events.emit(AppEvent::CloseDialog),
                            failed => this.failed = Some(failed),
                        }
                    }
                    Err(e) => this.failed = Some(RemoveOutcome::Nothing(format!("Not removed: {e}"))),
                }
            },
        );
        cx.notify();
    }

    /// The local-only names in a box with an `error` edge; more than six rows scroll.
    fn name_box(&self, t: &Theme) -> Option<impl IntoElement + use<>> {
        let names: Vec<SharedString> = self.vm.listed().iter().map(|r| r.name.clone().into()).collect();
        (!names.is_empty()).then(|| {
            div()
                .id("remove-names")
                .max_h(px(6. * ROW_H + 10.))
                .overflow_y_scroll()
                .py_1()
                .px_3()
                .bg(t.bg)
                .border_1()
                .border_color(t.error)
                .rounded(px(t.radius_sm))
                .children(
                    names
                        .into_iter()
                        .map(|n| div().h(px(ROW_H)).flex_none().truncate().child(n)),
                )
        })
    }
}

impl Render for RemoveDialog {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = theme(cx);
        if std::mem::take(&mut self.focus_start) {
            window.focus(&self.cancel_focus, cx);
        }
        // After a partial removal there is nothing left to choose.
        let partial = matches!(self.failed, Some(RemoveOutcome::Partial(_)));
        let locked = self.busy || partial;

        let mut body = div()
            .flex()
            .flex_col()
            .gap_3()
            .children(self.vm.message())
            .children(self.vm.warning().map(|w| note(Icon::Alert, t.error, w)))
            .children(self.name_box(&t))
            .child(
                Checkbox::new("remove-saves", self.vm.delete_saves())
                    .on_surface(t.raised)
                    .disabled(locked)
                    .label("Also delete save files and savestates")
                    .on_click(cx.listener(|this: &mut Self, _: &ClickEvent, _, cx| {
                        let on = !this.vm.delete_saves();
                        this.vm.set_delete_saves(on);
                        cx.notify();
                    })),
            );
        if self.vm.tier() == ConfirmTier::Strong {
            body = body.child(
                Checkbox::new("remove-understood", self.vm.understood())
                    .on_surface(t.raised)
                    .disabled(locked)
                    .label("I understand this cannot be undone")
                    .on_click(cx.listener(|this: &mut Self, _: &ClickEvent, _, cx| {
                        let on = !this.vm.understood();
                        this.vm.set_understood(on);
                        cx.notify();
                    })),
            );
        }
        if let Some(RemoveOutcome::Nothing(reason) | RemoveOutcome::Partial(reason)) = &self.failed {
            body = body.child(note(Icon::Alert, t.error, reason.clone()));
        }

        let footer = if partial {
            vec![close_button(cx, Self::cancel)]
        } else {
            let remove = if self.busy {
                dialog_button("remove-confirm", "Removing\u{2026}", &t).disabled(true)
            } else {
                dialog_button("remove-confirm", self.vm.button_label(), &t)
                    .danger()
                    .disabled(!self.vm.can_confirm())
                    .on_click(cx.listener(|this: &mut Self, _: &ClickEvent, _, cx| this.confirm(cx)))
            };
            vec![
                dialog_button("remove-cancel", "Cancel", &t)
                    .focus_handle(&self.cancel_focus)
                    .disabled(self.busy)
                    .on_click(cx.listener(|this: &mut Self, _: &ClickEvent, _, cx| this.cancel(cx)))
                    .into_any_element(),
                remove.into_any_element(),
            ]
        };

        Dialog::new(self.vm.title(), 520.).body(body).footer(footer)
    }
}
