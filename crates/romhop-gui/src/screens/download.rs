//! Screen `download`. Shape and rules: see `crate` docs. View-model: `romhop_ui_model::vm::download`.
use std::time::Duration;

use gpui::{Context, ElementId, IntoElement, Render, SharedString, Window, div, prelude::*, px};
use romhop_ui_model::vm::download::{DownloadVm, Footer, FooterAction, FooterButton, Progress, Status};
use romhop_ui_model::vm::layout;
use romhop_ui_model::{ActivityKind, AppEvent, DialogRequest, Rom};

use crate::Ui;
use crate::theme::theme;
use crate::widgets::Button;
use crate::widgets::glyph::{Icon, icon_stroked};
use crate::widgets::progress::progress_bar;
use crate::widgets::tooltip::truncated;

/// How often the queue is asked for while its speed still changes: a stalled or stopped one sends no event.
const POLL_EVERY: Duration = Duration::from_secs(1);

/// Footer of the download queue. Handles `SelectionChanged`, `DownloadRequested`, `Downloads`, `GameLocal`
/// and `DownloadsRestored`; every click is one command of `services.downloads`.
pub struct DownloadBar {
    pub ui: Ui,
    vm: DownloadVm,
    selected: Vec<Rom>,
    /// The poll loop runs.
    polling: bool,
}

impl DownloadBar {
    pub fn new(ui: Ui, cx: &mut Context<Self>) -> Self {
        let mut bar = Self {
            ui,
            vm: DownloadVm::new(),
            selected: Vec::new(),
            polling: false,
        };
        // A restored queue shows from the first frame.
        bar.refresh(cx);
        bar
    }

    pub fn vm(&self) -> &DownloadVm {
        &self.vm
    }

    /// The Downloads screen was opened or closed: the button's label follows.
    pub fn set_open(&mut self, open: bool, cx: &mut Context<Self>) {
        self.vm.set_open(open);
        self.poll(cx);
        cx.notify();
    }

    /// Take the queue as it is now, without waiting for its event: a second click must see the first.
    fn refresh(&mut self, cx: &mut Context<Self>) {
        self.vm.apply(self.ui.services.downloads.state());
        self.poll(cx);
        cx.notify();
    }

    fn shown(vm: &DownloadVm) -> (Footer, String) {
        (vm.footer(), vm.numbers(usize::MAX))
    }

    /// Asks for the queue once a second while [`DownloadVm::needs_poll`]. The one timer of the footer and,
    /// through the event it sends, of the Downloads screen.
    fn poll(&mut self, cx: &mut Context<Self>) {
        if self.polling || !self.vm.needs_poll() {
            return;
        }
        self.polling = true;
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(POLL_EVERY).await;
                let more = this.update(cx, |bar, cx| {
                    let before = Self::shown(&bar.vm);
                    let state = bar.ui.services.downloads.state();
                    // The screen shows more than the footer: time left and amounts.
                    if bar.vm.is_open() {
                        bar.ui.events.emit(AppEvent::Downloads(state.clone()));
                    }
                    bar.vm.apply(state);
                    bar.polling = bar.vm.needs_poll();
                    if Self::shown(&bar.vm) != before {
                        cx.notify();
                    }
                    bar.polling
                });
                if !more.unwrap_or(false) {
                    break;
                }
            }
        })
        .detach();
    }

    pub fn on_event(&mut self, event: &AppEvent, cx: &mut Context<Self>) {
        match event {
            AppEvent::SelectionChanged(roms) => {
                self.selected = roms.clone();
                self.vm.set_selected_ids(roms.iter().map(|r| r.id).collect());
            }
            AppEvent::LibraryLoaded { downloaded, .. } => self.vm.set_downloaded(downloaded.iter().copied()),
            AppEvent::GameLocal { rom_id } => self.vm.mark_downloaded(*rom_id),
            AppEvent::LocalRemoved(ids) => self.vm.mark_removed(ids),
            AppEvent::DownloadsRestored { count } => {
                if let Some(line) = self.vm.restored_message(*count) {
                    self.ui.events.activity(ActivityKind::DownloadDone, line);
                }
            }
            AppEvent::Downloads(state) => {
                let before = Self::shown(&self.vm);
                self.vm.apply(state.clone());
                self.poll(cx);
                if Self::shown(&self.vm) == before {
                    return;
                }
            }
            AppEvent::DownloadRequested(roms) => return self.add(roms.clone(), cx),
            _ => return,
        }
        cx.notify();
    }

    fn add(&mut self, roms: Vec<Rom>, cx: &mut Context<Self>) {
        if roms.is_empty() {
            return;
        }
        self.ui.services.downloads.add(roms);
        self.refresh(cx);
    }

    fn cancel(&mut self, rom_id: i64, cx: &mut Context<Self>) {
        self.ui.services.downloads.cancel_current(rom_id);
        self.refresh(cx);
    }

    /// One click on a footer button (public for tests).
    pub fn act(&mut self, action: FooterAction, cx: &mut Context<Self>) {
        let downloads = self.ui.services.downloads.clone();
        let picked =
            |ids: Vec<i64>| -> Vec<Rom> { self.selected.iter().filter(|r| ids.contains(&r.id)).cloned().collect() };
        match action {
            FooterAction::Download => return self.add(picked(self.vm.download_ids()), cx),
            FooterAction::Remove => {
                let roms = picked(self.vm.removable_ids());
                self.ui.events.emit(AppEvent::OpenDialog(DialogRequest::Remove(roms)));
            }
            FooterAction::Cancel => {
                if let Some(id) = self.vm.card_game() {
                    return self.cancel(id, cx);
                }
            }
            FooterAction::Resume => downloads.resume(),
            FooterAction::TryAgain => downloads.retry_problem(),
            FooterAction::Downloads => return self.ui.events.emit(AppEvent::ToggleDownloads),
        }
        self.refresh(cx);
    }

    fn button(&self, button: FooterButton, cx: &mut Context<Self>) -> Button {
        let FooterButton { action, label, enabled } = button;
        // "Cancel" is for the game it was shown for: its own element, and its own id on the click.
        let shown = self.vm.card_game().filter(|_| action == FooterAction::Cancel);
        let id = match action {
            FooterAction::Download => "download-start",
            FooterAction::Remove => "download-remove",
            FooterAction::Cancel => "download-cancel",
            FooterAction::Resume => "download-resume",
            FooterAction::TryAgain => "download-try-again",
            FooterAction::Downloads => "download-screen",
        };
        let id = match shown {
            Some(game) => ElementId::from(SharedString::from(format!("{id}-{game}"))),
            None => id.into(),
        };
        let view = Button::new(id, label)
            .disabled(!enabled)
            .on_click(cx.listener(move |this, _, _, cx| match shown {
                Some(game) => this.cancel(game, cx),
                None => this.act(action, cx),
            }));
        match action {
            FooterAction::Download => view.primary(),
            _ => view,
        }
    }

    /// "Show downloads" / "Hide downloads", or the list icon where the label has no room.
    fn downloads_button(&self, width: f32, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let icon = self.vm.downloads_icon(
            layout::footer_right(width) - layout::SIDE,
            layout::footer_compact(width),
        );
        let button = FooterButton {
            action: FooterAction::Downloads,
            label: self.vm.downloads_label().into(),
            enabled: true,
        };
        let button = self.button(button, cx);
        div()
            .flex_none()
            .occlude()
            .debug_selector(move || if icon { "downloads-icon" } else { "downloads-label" }.into())
            .child(if icon { button.icon_only(Icon::List) } else { button })
    }

    /// Label and numbers over the bar.
    fn progress(&self, progress: Progress, width: f32, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let t = theme(cx);
        let chars = self.vm.row_chars(
            layout::footer_right(width) - layout::SIDE,
            layout::footer_compact(width),
        );
        div()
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
                    .child(truncated("download-label", progress.label.clone()))
                    .child(div().flex_none().text_color(t.text_dim).child(self.vm.numbers(chars))),
            )
            .child(progress_bar("download-bar", progress.label, progress.fraction, 4., cx))
    }
}

impl Render for DownloadBar {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = theme(cx);
        let width = f32::from(window.viewport_size().width);
        let Footer {
            before,
            progress,
            status,
            after,
        } = self.vm.footer();
        // Behind everything else of the download part: a click there opens or closes the Downloads screen.
        // Keys use the button, so this is no tab stop.
        let open = div()
            .id("download-open")
            .debug_selector(|| "download-open".into())
            .absolute()
            .top_0()
            .bottom_0()
            .left(px(-4.))
            .right_0()
            .rounded(px(t.radius_sm))
            .cursor_pointer()
            .hover(move |s| s.bg(t.raised))
            .on_click(cx.listener(|this, _, _, cx| this.act(FooterAction::Downloads, cx)));
        // A button over it keeps the pointer to itself.
        let own = || div().flex_none().occlude();
        // Padding keeps the focus ring of the outer buttons inside the clipped footer.
        let mut row = div()
            .relative()
            .flex()
            .items_center()
            .gap_2()
            .py_1()
            .pl(px(4.))
            .ml(px(-4.))
            .text_color(t.text)
            .child(open);
        for button in before {
            row = row.child(own().child(self.button(button, cx)));
        }
        let has_progress = progress.is_some();
        if let Some(progress) = progress {
            row = row.child(self.progress(progress, width, cx));
        }
        if let Some(Status { text, error }) = status {
            if error {
                row = row.child(div().flex_none().ml_1().child(icon_stroked(Icon::Alert, t.error, 1.5)));
            }
            row = row.child(
                truncated("download-status", text)
                    .text_size(px(t.font_size_sm))
                    .text_color(if error { t.error } else { t.text_dim }),
            );
        }
        // Without the progress, what follows stands at the right end.
        if !has_progress {
            row = row.child(div().flex_1());
        }
        for button in after {
            let cancel = button.action == FooterAction::Cancel;
            let button = self.button(button, cx);
            let button = own().child(button);
            row = row.child(if cancel {
                button.debug_selector(|| "footer-cancel".into())
            } else {
                button
            });
        }
        row.child(self.downloads_button(width, cx))
    }
}
