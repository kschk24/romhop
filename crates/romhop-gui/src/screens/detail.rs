//! Screen `detail`. Shape and rules: see `crate` docs. View-model: `romhop_ui_model::vm::detail`.
//! Checklist: Python tests/test_gui_detail_panel.py. The cover header of the Python panel is not
//! ported here (the covers unit owns image loading).
use std::collections::BTreeSet;
use std::path::PathBuf;

use gpui::{ClickEvent, Context, IntoElement, Render, Window, div, prelude::*, px};
use romhop_ui_model::vm::detail::{DetailAction, DetailVm, PANEL_W};
use romhop_ui_model::{ActivityKind, AppEvent, DownloadEvent, Rom};

use crate::Ui;
use crate::platform::{Platform, PlatformError, PlatformResult};
use crate::run_bg;
use crate::theme::theme;
use crate::widgets::button;

/// Fixed-width side panel. Handles `RomFocused` (fetches `rom_detail` via `run_bg`), `LibraryLoaded`, `Download(ItemFinished)`. Actions: Download -> `DownloadRequested`, Pull -> `PullRequested`, Open in RomM / Open folder -> `ui.platform`.
pub struct DetailPanel {
    pub ui: Ui,
    vm: DetailVm,
    /// Ids of every downloaded rom (library load + finished items).
    downloaded: BTreeSet<i64>,
}

impl DetailPanel {
    pub fn new(ui: Ui, cx: &mut Context<Self>) -> Self {
        let _ = cx;
        Self {
            ui,
            vm: DetailVm::new(),
            downloaded: BTreeSet::new(),
        }
    }

    /// A game is focused: the panel takes `PANEL_W` and draws. Otherwise it takes no space.
    pub fn is_open(&self) -> bool {
        self.vm.rom().is_some()
    }

    pub fn on_event(&mut self, event: &AppEvent, cx: &mut Context<Self>) {
        match event {
            AppEvent::RomFocused(rom) => self.focus(rom.clone(), cx),
            AppEvent::LibraryLoaded { downloaded, .. } => {
                self.downloaded = downloaded.iter().copied().collect();
                if let Some(id) = self.vm.rom().map(|r| r.id) {
                    self.vm.set_downloaded(id, self.downloaded.contains(&id));
                    cx.notify();
                }
            }
            AppEvent::Download(DownloadEvent::ItemFinished { rom_id, .. }) => {
                self.downloaded.insert(*rom_id);
                self.vm.set_downloaded(*rom_id, true);
                cx.notify();
            }
            _ => {}
        }
    }

    /// Show `rom` and fetch its detail in the background; a late answer for another game is dropped
    /// by the view-model.
    fn focus(&mut self, rom: Rom, cx: &mut Context<Self>) {
        let downloaded = self.downloaded.contains(&rom.id);
        let rom_id = rom.id;
        self.vm.show(rom.clone(), downloaded);
        cx.notify();
        let library = self.ui.services.library.clone();
        run_bg(
            cx,
            move || library.rom_detail(&rom),
            move |this: &mut Self, result, cx| {
                match result {
                    Ok(detail) => this.vm.set_detail(rom_id, detail),
                    Err(_) => this.vm.set_failed(rom_id),
                }
                cx.notify();
            },
        );
    }

    fn act(&mut self, action: DetailAction, cx: &mut Context<Self>) {
        let Some(rom) = self.vm.rom().cloned() else {
            return;
        };
        match action {
            DetailAction::Download => self.ui.events.emit(AppEvent::DownloadRequested(vec![rom])),
            DetailAction::Pull => self.ui.events.emit(AppEvent::PullRequested(vec![rom.id])),
            DetailAction::OpenInRomm => {
                if let Some(detail) = self.vm.detail() {
                    let url = detail.romm_url.clone();
                    self.platform_call(cx, move |p| p.open_url(&url));
                }
            }
            DetailAction::OpenFolder => {
                let dir: Option<PathBuf> = self.vm.detail().and_then(|d| d.local_dir.clone());
                match dir {
                    None => self
                        .ui
                        .events
                        .activity(ActivityKind::Error, "No local folder known for this game"),
                    // `is_dir` stats the disk: do it off the UI thread with the open call.
                    Some(dir) => self.platform_call(cx, move |p| {
                        if !dir.is_dir() {
                            return Err(PlatformError::Other(format!(
                                "Folder does not exist: {}",
                                dir.display()
                            )));
                        }
                        p.open_folder(&dir)
                    }),
                }
            }
        }
    }

    /// Platform call on the background executor; a failure goes to the activity log.
    fn platform_call(
        &self,
        cx: &mut Context<Self>,
        call: impl FnOnce(&dyn Platform) -> PlatformResult<()> + Send + 'static,
    ) {
        let platform = self.ui.platform.clone();
        let events = self.ui.events.clone();
        run_bg(
            cx,
            move || call(platform.as_ref()),
            move |_: &mut Self, result, _| {
                if let Err(e) = result {
                    events.activity(ActivityKind::Error, e.to_string());
                }
            },
        );
    }

    fn action_button(&self, action: DetailAction, cx: &mut Context<Self>) -> impl IntoElement {
        let (id, label, primary) = match action {
            DetailAction::Download => ("detail-download", "Download", true),
            DetailAction::Pull => ("detail-pull", "Pull savegames", false),
            DetailAction::OpenInRomm => ("detail-romm", "Open in RomM", false),
            DetailAction::OpenFolder => ("detail-folder", "Open containing folder", false),
        };
        button(id, label, primary, cx).on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
            this.act(action, cx);
        }))
    }
}

impl Render for DetailPanel {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = theme(cx);
        if self.vm.rom().is_none() {
            // No game focused: no width, no background.
            return div();
        }
        let mut panel = div()
            .flex()
            .flex_col()
            .flex_none()
            .gap_2()
            .w(px(PANEL_W))
            .h_full()
            .p_3()
            .bg(t.panel)
            .text_color(t.text);

        let close = button("detail-close", "Close", false, cx).on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
            this.vm.clear();
            cx.notify();
        }));
        panel = panel.child(div().flex().justify_end().child(close));
        panel = panel.child(div().text_lg().child(self.vm.title()));

        for (label, value) in self.vm.fields() {
            panel = panel.child(
                div()
                    .flex()
                    .gap_2()
                    .child(div().text_color(t.text_dim).child(label))
                    .child(div().child(value)),
            );
        }
        if let Some(summary) = self.vm.summary() {
            panel = panel.child(div().text_color(t.text_dim).child(summary));
        }

        let actions = self.vm.actions();
        for action in actions {
            panel = panel.child(self.action_button(action, cx));
        }
        panel
    }
}
