//! Screen `conflict`. Shape and rules: see `crate` docs. View-model: `romhop_ui_model::vm::conflict`.
use std::sync::mpsc;

use gpui::{Context, IntoElement, ParentElement, Render, Styled, Window, div};
use romhop_ui_model::AppEvent;
use romhop_ui_model::events::{ActivityKind, EventSink};
use romhop_ui_model::vm::conflict::{
    ConflictChoice, ConflictRequest, ConflictVm, PullConflict, ask_blocking, summary_line,
};

use crate::Ui;
use crate::theme::theme;
use crate::widgets::{Button, Dialog};

/// Shows both times, Keep local / Use remote; sends the choice on `request.reply` then emits `CloseDialog`.
pub struct ConflictDialog {
    pub ui: Ui,
    vm: ConflictVm,
    /// Taken on the first answer. Dropping the dialog without one drops the sender: the pull keeps local.
    reply: Option<mpsc::Sender<ConflictChoice>>,
}

impl ConflictDialog {
    pub fn new(ui: Ui, request: ConflictRequest, cx: &mut Context<Self>) -> Self {
        let _ = cx;
        Self {
            ui,
            vm: ConflictVm::new(request.conflict),
            reply: Some(request.reply),
        }
    }

    pub fn on_event(&mut self, event: &AppEvent, cx: &mut Context<Self>) {
        let _ = (event, cx);
    }

    /// Escape keeps the local save.
    pub fn cancel(&mut self, cx: &mut Context<Self>) {
        self.choose(ConflictChoice::KeepLocal, cx);
    }

    fn choose(&mut self, choice: ConflictChoice, cx: &mut Context<Self>) {
        if let Some(reply) = self.reply.take() {
            let _ = reply.send(choice);
        }
        self.ui.events.emit(AppEvent::CloseDialog);
        cx.notify();
    }
}

impl Render for ConflictDialog {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = theme(cx);
        let body = div()
            .flex()
            .flex_col()
            .gap_2()
            .child(format!("{} differs from the RomM copy.", self.vm.file_name()))
            .child(format!("Local: {}", self.vm.local_label()))
            .child(format!("Remote: {}", self.vm.remote_label()))
            .child("Which version do you want to keep?")
            .into_any_element();
        let keep = Button::new("conflict-keep-local", "Keep local")
            .on_surface(t.raised)
            .on_click(cx.listener(|this, _, _, cx| this.choose(ConflictChoice::KeepLocal, cx)))
            .into_any_element();
        let take = Button::new("conflict-take-remote", "Take remote")
            .on_surface(t.raised)
            .primary()
            .on_click(cx.listener(|this, _, _, cx| this.choose(ConflictChoice::UseRemote, cx)))
            .into_any_element();
        Dialog::new("Save conflict", 520.).body(body).footer(vec![keep, take])
    }
}

/// Run a pull in the background for `rom_ids`; conflicts are asked through
/// `vm::conflict::ask_blocking` (dialog via `OpenDialog(Conflict)`), summary as an activity line.
/// Called by the shell on `AppEvent::PullRequested`. Runs on GPUI's background executor.
pub fn start_pull(ui: &Ui, rom_ids: Vec<i64>, cx: &gpui::App) {
    let pull = ui.services.pull.clone();
    let events: EventSink = ui.events.clone();
    cx.background_executor()
        .spawn(async move {
            let resolve = |conflict: &PullConflict| ask_blocking(&events, conflict);
            match pull.pull(&rom_ids, &resolve, &events) {
                Ok(summary) => events.activity(ActivityKind::Pull, summary_line(&summary)),
                Err(e) => events.activity(ActivityKind::Error, format!("Pull failed: {e}")),
            }
        })
        .detach();
}
