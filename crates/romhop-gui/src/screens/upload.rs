//! Screen `upload`. Shape and rules: see `crate` docs. View-model: `romhop_ui_model::vm::upload`.
use gpui::{ClickEvent, Context, IntoElement, ParentElement, Render, Styled, Window, div, prelude::*, px};
use romhop_ui_model::vm::upload::UploadVm;
use romhop_ui_model::{ActivityKind, AppEvent, CancelToken};

use crate::Ui;
use crate::run_bg;
use crate::theme::theme;
use crate::widgets::{button, button_disabled, dialog_frame};

/// Platform filter, checkbox list, select all, Upload/Cancel, progress from `Upload(..)`, crash-safe notice from `interrupted_session`. Close = `CloseDialog`.
pub struct UploadDialog {
    pub ui: Ui,
    vm: UploadVm,
    loaded: bool,
    load_error: Option<String>,
    notice: Option<String>,
    cancel: Option<CancelToken>,
}

impl UploadDialog {
    pub fn new(ui: Ui, cx: &mut Context<Self>) -> Self {
        let services = ui.services.clone();
        run_bg(
            cx,
            move || (services.upload.candidates(), services.upload.interrupted_session()),
            |this: &mut Self, (result, notice), cx| {
                this.notice = notice;
                match result {
                    Ok(candidates) => this.vm = UploadVm::new(candidates),
                    Err(e) => this.load_error = Some(e.to_string()),
                }
                this.loaded = true;
                cx.notify();
            },
        );
        Self {
            ui,
            vm: UploadVm::default(),
            loaded: false,
            load_error: None,
            notice: None,
            cancel: None,
        }
    }

    pub fn on_event(&mut self, event: &AppEvent, cx: &mut Context<Self>) {
        if let AppEvent::Upload(e) = event {
            self.vm.apply(e);
            if matches!(e, romhop_ui_model::UploadEvent::BatchFinished { .. }) {
                self.cancel = None;
            }
            cx.notify();
        }
    }

    fn start(&mut self, cx: &mut Context<Self>) {
        if !self.vm.can_start() {
            return;
        }
        let games = self.vm.checked();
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

impl Render for UploadDialog {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = theme(cx);

        let mut body = div().flex().flex_col().gap_2().min_w(px(520.));
        if let Some(n) = &self.notice {
            body = body.child(div().text_color(t.warn).child(n.clone()));
        }
        if let Some(e) = &self.load_error {
            body = body.child(div().text_color(t.error).child(e.clone()));
        }
        if !self.loaded {
            body = body.child(div().text_color(t.text_dim).child("Loading local games..."));
        }

        // Platform filter: "All" plus one button per platform (TASK-063: filters the whole list).
        let mut filter = div().flex().flex_wrap().gap_1().child(
            button("upl-plat-all", "All", self.vm.platform().is_none(), cx).on_click(cx.listener(
                |this: &mut Self, _: &ClickEvent, _window, cx| {
                    this.vm.set_platform(None);
                    cx.notify();
                },
            )),
        );
        for (i, (slug, name)) in self.vm.platforms().into_iter().enumerate() {
            let active = self.vm.platform() == Some(slug.as_str());
            filter = filter.child(
                button(format!("upl-plat-{i}"), name, active, cx).on_click(cx.listener(
                    move |this: &mut Self, _: &ClickEvent, _window, cx| {
                        this.vm.set_platform(Some(slug.clone()));
                        cx.notify();
                    },
                )),
            );
        }
        body = body.child(filter);

        // Select all / none act on visible rows only.
        let actions = div()
            .flex()
            .gap_1()
            .child(button("upl-all", "Select all", false, cx).on_click(cx.listener(
                |this: &mut Self, _: &ClickEvent, _window, cx| {
                    this.vm.set_all_visible(true);
                    cx.notify();
                },
            )))
            .child(button("upl-none", "Select none", false, cx).on_click(cx.listener(
                |this: &mut Self, _: &ClickEvent, _window, cx| {
                    this.vm.set_all_visible(false);
                    cx.notify();
                },
            )));
        body = body.child(actions);

        // Checkbox list of visible rows. Already-uploaded rows are shown dimmed and cannot be checked.
        let mut list = div().id("upl-list").flex().flex_col().gap_1().max_h(px(360.)).overflow_y_scroll();
        for i in self.vm.visible() {
            let c = self.vm.candidate(i);
            let mark = if self.vm.is_checked(i) { "[x]" } else { "[ ]" };
            let suffix = if c.already_uploaded { "  (already in RomM)" } else { "" };
            let label = format!("{mark} {}  ({}){suffix}", c.game_name, c.platform_name);
            let row = div()
                .id(format!("upl-row-{i}"))
                .text_color(if c.already_uploaded { t.text_dim } else { t.text })
                .child(label);
            let row = if c.already_uploaded {
                row
            } else {
                row.on_click(cx.listener(move |this: &mut Self, _: &ClickEvent, _window, cx| {
                    this.vm.toggle(i);
                    cx.notify();
                }))
            };
            list = list.child(row);
        }
        body = body.child(list);

        body = body.child(div().text_color(t.text_dim).child(self.vm.status_label()));

        let mut footer = Vec::new();
        if self.cancel.is_some() {
            footer.push(
                button("upl-stop", "Stop", false, cx)
                    .on_click(cx.listener(|this: &mut Self, _: &ClickEvent, _window, _cx| {
                        if let Some(c) = &this.cancel {
                            c.cancel();
                        }
                    }))
                    .into_any_element(),
            );
        }
        let go = if self.vm.can_start() {
            button("upl-go", "Upload", true, cx)
                .on_click(cx.listener(|this: &mut Self, _: &ClickEvent, _window, cx| {
                    this.start(cx);
                }))
                .into_any_element()
        } else {
            button_disabled("upl-go", "Upload", cx).into_any_element()
        };
        footer.push(go);
        footer.push(
            button("upl-close", "Close", false, cx)
                .on_click(cx.listener(|this: &mut Self, _: &ClickEvent, _window, _cx| {
                    this.ui.events.emit(AppEvent::CloseDialog);
                }))
                .into_any_element(),
        );

        dialog_frame("Upload local games to RomM", body.into_any_element(), footer, cx)
    }
}
