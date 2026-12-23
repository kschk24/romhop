//! Screen `conflict`. Shape and rules: see `crate` docs. View-model: `romhop_ui_model::vm::conflict`.
use std::sync::mpsc;

use gpui::{Context, Div, FontWeight, IntoElement, ParentElement, Render, SharedString, Styled, Window, div, px};
use romhop_ui_model::AppEvent;
use romhop_ui_model::events::{ActivityKind, EventSink};
use romhop_ui_model::vm::conflict::{
    ConflictChoice, ConflictRequest, ConflictVm, PullConflict, Side, ask_blocking, summary_line,
};

use crate::Ui;
use crate::theme::{Theme, theme};
use crate::widgets::{Button, Dialog};

/// Shows both times, keep this device's save / use the RomM save; sends the choice on `request.reply` then emits `CloseDialog`.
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

impl ConflictDialog {
    /// One of the two cards: where the save is, when it changed, and whether it is the later one.
    fn card(&self, t: &Theme, side: Side) -> Div {
        let (name, time) = match side {
            Side::Device => ("This device", self.vm.local_label()),
            Side::Romm => ("RomM", self.vm.remote_label()),
        };
        div()
            .flex_1()
            .flex()
            .flex_col()
            .gap_2()
            .p_3()
            .bg(t.bg)
            .border_1()
            .border_color(t.border_strong)
            .rounded(px(t.radius_sm))
            .child(
                div()
                    .flex()
                    .justify_between()
                    .text_size(px(t.font_size_sm))
                    .child(div().text_color(t.text_dim).child(name))
                    .children(
                        (self.vm.newer() == Some(side))
                            .then(|| div().font_weight(FontWeight::BOLD).text_color(t.accent).child("Newer")),
                    ),
            )
            .child(time)
    }
}

impl Render for ConflictDialog {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = theme(cx);
        let body = div()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .font_weight(FontWeight::BOLD)
                            .child(SharedString::from(self.vm.file_name().to_string())),
                    )
                    .child(
                        div()
                            .text_color(t.text_dim)
                            .child("is different on this device and in RomM."),
                    ),
            )
            .child(
                div()
                    .flex()
                    .gap_3()
                    .child(self.card(&t, Side::Device))
                    .child(self.card(&t, Side::Romm)),
            )
            .child(
                div()
                    .text_size(px(t.font_size_sm))
                    .text_color(t.text_dim)
                    .child("The RomM savegame would replace the file on this device. This cannot be undone."),
            );
        // Both secondary: neither answer is always right. Keep comes first, so it gets the focus.
        let keep = Button::new("conflict-keep-local", "Keep this device's savegame")
            .on_surface(t.raised)
            .on_click(cx.listener(|this, _, _, cx| this.choose(ConflictChoice::KeepLocal, cx)))
            .into_any_element();
        let take = Button::new("conflict-take-remote", "Use RomM savegame")
            .on_surface(t.raised)
            .on_click(cx.listener(|this, _, _, cx| this.choose(ConflictChoice::UseRemote, cx)))
            .into_any_element();
        Dialog::new("Which savegame do you want to keep?", 520.)
            .body(body)
            .footer(vec![keep, take])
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
