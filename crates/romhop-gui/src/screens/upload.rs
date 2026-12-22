//! Screen `upload`. Shape and rules: see `crate` docs. View-model: `romhop_ui_model::vm::upload`.
use gpui::{
    ClickEvent, Context, IntoElement, ModifiersChangedEvent, ParentElement, Render, Styled, Window, div, prelude::*, px,
};
use romhop_ui_model::vm::upload::UploadVm;
use romhop_ui_model::{ActivityKind, AppEvent, CancelToken};

use crate::Ui;
use crate::run_bg;
use crate::theme::theme;
use crate::widgets::{Button, ButtonKind, Checkbox, Dialog};

/// Platform filter, checkbox list, select all, Upload/Cancel, progress from `Upload(..)`, crash-safe notice from `interrupted_session`. Close = `CloseDialog`.
pub struct UploadDialog {
    pub ui: Ui,
    vm: UploadVm,
    loaded: bool,
    load_error: Option<String>,
    notice: Option<String>,
    cancel: Option<CancelToken>,
    shift_down: bool,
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
            shift_down: false,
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

        let mut body = div().flex().flex_col().gap_2();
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
            Button::new("upl-plat-all", "All")
                .on_surface(t.raised)
                .kind(if self.vm.platform().is_none() {
                    ButtonKind::Primary
                } else {
                    ButtonKind::Secondary
                })
                .on_click(cx.listener(|this: &mut Self, _: &ClickEvent, _window, cx| {
                    this.vm.set_platform(None);
                    cx.notify();
                })),
        );
        for (i, (slug, name)) in self.vm.platforms().into_iter().enumerate() {
            let active = self.vm.platform() == Some(slug.as_str());
            filter = filter.child(
                Button::new(format!("upl-plat-{i}"), name)
                    .on_surface(t.raised)
                    .kind(if active {
                        ButtonKind::Primary
                    } else {
                        ButtonKind::Secondary
                    })
                    .on_click(cx.listener(move |this: &mut Self, _: &ClickEvent, _window, cx| {
                        this.vm.set_platform(Some(slug.clone()));
                        cx.notify();
                    })),
            );
        }
        body = body.child(filter);

        // Select all / none act on visible rows only.
        let actions = div()
            .flex()
            .gap_1()
            .child(
                Button::new("upl-all", "Select all")
                    .on_surface(t.raised)
                    .on_click(cx.listener(|this: &mut Self, _: &ClickEvent, _window, cx| {
                        this.vm.set_all_visible(true);
                        cx.notify();
                    })),
            )
            .child(
                Button::new("upl-none", "Select none")
                    .on_surface(t.raised)
                    .on_click(cx.listener(|this: &mut Self, _: &ClickEvent, _window, cx| {
                        this.vm.set_all_visible(false);
                        cx.notify();
                    })),
            );
        body = body.child(actions);

        // Checkbox list of visible rows. Already-uploaded rows are shown dimmed and cannot be checked.
        let mut list = div()
            .id("upl-list")
            .flex()
            .flex_col()
            .gap_1()
            .max_h(px(360.))
            .overflow_y_scroll();
        for i in self.vm.visible() {
            let c = self.vm.candidate(i);
            let suffix = if c.already_uploaded { "  (already in RomM)" } else { "" };
            let label = format!("{}  ({}){suffix}", c.game_name, c.platform_name);
            let boxed = Checkbox::new(format!("upl-check-{i}"), self.vm.is_checked(i))
                .on_surface(t.raised)
                .label(label)
                .disabled(c.already_uploaded)
                .on_click(cx.listener(move |this: &mut Self, ev: &ClickEvent, _window, cx| {
                    this.vm.click(i, ev.modifiers().shift);
                    cx.notify();
                }));
            list = list.child(
                div()
                    .id(format!("upl-row-{i}"))
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(boxed),
            );
        }
        body = body.child(list);

        body = body.child(div().text_color(t.text_dim).child(self.vm.status_label()));

        let mut footer = Vec::new();
        if self.cancel.is_some() {
            footer.push(
                Button::new("upl-stop", "Stop")
                    .on_surface(t.raised)
                    .on_click(cx.listener(|this: &mut Self, _: &ClickEvent, _window, _cx| {
                        if let Some(c) = &this.cancel {
                            c.cancel();
                        }
                    }))
                    .into_any_element(),
            );
        }
        let go = if self.vm.can_start() {
            Button::new("upl-go", "Upload")
                .on_surface(t.raised)
                .primary()
                .on_click(cx.listener(|this: &mut Self, _: &ClickEvent, _window, cx| {
                    this.start(cx);
                }))
                .into_any_element()
        } else {
            Button::new("upl-go", "Upload")
                .on_surface(t.raised)
                .disabled(true)
                .into_any_element()
        };
        footer.push(go);
        footer.push(
            Button::new("upl-close", "Close")
                .on_surface(t.raised)
                .on_click(cx.listener(|this: &mut Self, _: &ClickEvent, _window, cx| this.cancel(cx)))
                .into_any_element(),
        );

        Dialog::new("Upload local games to RomM", 640.)
            .body(body)
            .footer(footer)
            .on_modifiers_changed(
                cx.listener(|this: &mut Self, ev: &ModifiersChangedEvent, _, _| this.on_modifiers(ev)),
            )
    }
}
