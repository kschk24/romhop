//! Upload dialog (spec §12.1, §12.2), and the list and batch parts the scan result shares with it.
//! View-model: `romhop_ui_model::vm::upload`.
use gpui::{
    AnyElement, App, ClickEvent, Context, Div, Entity, FocusHandle, Focusable as _, FontWeight, IntoElement,
    KeyDownEvent, ModifiersChangedEvent, ParentElement, Render, Role, ScrollHandle, SharedString, Stateful, Styled,
    Window, div, prelude::*, px, relative,
};
use romhop_ui_model::services::UploadCandidate;
use romhop_ui_model::vm::menu::Move;
use romhop_ui_model::vm::upload::{self as vm, Batch, Body, Phase, Tone, UploadVm};
use romhop_ui_model::{ActivityKind, AppEvent, CancelToken, Route, UploadEvent};

use crate::Ui;
use crate::run_bg;
use crate::theme::{Theme, theme};
use crate::widgets::busy::busy_indicator;
use crate::widgets::focus::ring;
use crate::widgets::glyph::{Icon, icon_stroked};
use crate::widgets::tooltip::truncated;
use crate::widgets::{Button, Checkbox, Dialog, DropItem, Dropdown, Picked, Scrollbar};

/// Platform dropdown, checkbox list, upload with progress and result. Close and Escape emit
/// `CloseDialog`; the shell keeps a running dialog and shows it again.
pub struct UploadDialog {
    pub ui: Ui,
    vm: UploadVm,
    cancel: CancelToken,
    filter: Entity<Dropdown>,
    list: ListHandles,
    shift_down: bool,
    /// Loading leaves the focus on "Close": the first list render moves it to the top.
    focus_start: bool,
}

impl UploadDialog {
    pub fn new(ui: Ui, cx: &mut Context<Self>) -> Self {
        let services = ui.services.clone();
        run_bg(
            cx,
            move || {
                let result = services.upload.candidates().map_err(|e| e.to_string());
                let interrupted = services.upload.interrupted_session().is_some();
                // With nothing to upload: is there any local game at all?
                let none = matches!(&result, Ok(c) if c.is_empty())
                    && services
                        .library
                        .list_roms()
                        .is_ok_and(|roms| services.library.downloaded_ids(&roms).is_empty());
                (result, interrupted, none)
            },
            |this: &mut Self, (result, interrupted, none), cx| {
                this.vm.load(result, interrupted, none);
                this.refresh_filter(cx);
            },
        );
        let filter = cx.new(|cx| Dropdown::new(cx, vm::FILTER_W));
        cx.subscribe(&filter, |this, _, picked: &Picked, cx| {
            // Row 0 is "All platforms".
            let slug = picked
                .0
                .checked_sub(1)
                .and_then(|i| this.vm.platforms().get(i).map(|p| p.0.clone()));
            this.vm.set_platform(slug);
            this.refresh_filter(cx);
            cx.notify();
        })
        .detach();
        let mut dialog = Self {
            ui,
            vm: UploadVm::default(),
            cancel: CancelToken::new(),
            filter,
            list: ListHandles::new(cx),
            shift_down: false,
            focus_start: true,
        };
        dialog.refresh_filter(cx);
        dialog
    }

    fn refresh_filter(&mut self, cx: &mut Context<Self>) {
        let set = self.vm.platform();
        let mut items = vec![DropItem::new("All platforms").checked(set.is_none())];
        let mut label = SharedString::from("All platforms");
        for (slug, name) in self.vm.platforms() {
            let on = set == Some(slug.as_str());
            if on {
                label = name.clone().into();
            }
            items.push(DropItem::new(name).checked(on));
        }
        let active = set.is_some();
        self.filter.update(cx, |d, cx| {
            d.set_items(items, cx);
            d.set_label(label, active, cx);
        });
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
        let rows = self.vm.visible().into_iter().enumerate().map(|(row, i)| {
            let c = self.vm.candidate(i);
            let disabled = self.vm.row_disabled(i);
            list_row(
                ("upl-row", i),
                vm::ROW_H,
                disabled,
                ringed && row == self.vm.cursor(),
                &t,
            )
            .child(
                Checkbox::new(("upl-check", i), self.vm.is_checked(i))
                    .aria_label(c.game_name.clone())
                    .on_surface(t.bg)
                    .disabled(disabled)
                    .tab_stop(false),
            )
            .child(truncated(("upl-name", i), c.game_name.clone()).flex_1())
            .child(
                div()
                    .flex_none()
                    .text_size(px(t.font_size_sm))
                    .text_color(t.text_dim)
                    .child(self.vm.row_note(i).to_owned()),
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
        list_box("upl-list", "Local games", &self.list, height, rows, cx)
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

impl Render for UploadDialog {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = theme(cx);
        let mut body = div().flex().flex_col().gap_3();
        let mut footer = Vec::new();
        match self.vm.body() {
            Body::Loading => {
                body = body.child(busy_indicator("upl-busy", "Looking for local games\u{2026}", cx));
                footer.push(close_button(cx, Self::cancel));
                footer.push(dialog_button("upl-go", "Upload", &t).disabled(true).into_any_element());
            }
            Body::NotLoaded(text) => {
                body = body.child(note(Icon::Alert, t.error, text));
                footer.push(close_button(cx, Self::cancel));
                footer.push(
                    dialog_button("upl-settings", "Open Settings", &t)
                        .primary()
                        .on_click(cx.listener(|this: &mut Self, _: &ClickEvent, _, _| {
                            this.ui.events.emit(AppEvent::CloseDialog);
                            this.ui.events.emit(AppEvent::Navigate(Route::Settings));
                        }))
                        .into_any_element(),
                );
            }
            Body::Nothing(line) => {
                body = body.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(div().font_weight(FontWeight::BOLD).child("Nothing to upload"))
                        .child(div().text_color(t.text_dim).child(line)),
                );
                footer.push(close_button(cx, Self::cancel));
            }
            Body::List => {
                if std::mem::take(&mut self.focus_start) {
                    window.focus(&self.filter.focus_handle(cx), cx);
                }
                // Toolbar, then whatever stands above and below the list.
                let mut other = vm::ROW_H + 12.;
                if let Some(notice) = self.vm.notice() {
                    body = body.child(note(Icon::Alert, t.warn, notice));
                    other += 52.;
                }
                let batch = self.vm.batch();
                if batch.progress().is_some() {
                    other += 42.;
                } else if let Some(o) = batch.outcome() {
                    other += if o.reason.is_some() { 52. } else { 32. };
                }
                body = body.child(
                    div()
                        .flex()
                        .items_center()
                        .gap_3()
                        .child(self.filter.clone())
                        .child(
                            dialog_button("upl-all", "Select all", &t)
                                .ghost()
                                .disabled(!self.vm.can_select_all())
                                .on_click(cx.listener(|this: &mut Self, _: &ClickEvent, _, cx| {
                                    this.vm.set_all_visible(true);
                                    cx.notify();
                                })),
                        )
                        .child(
                            dialog_button("upl-none", "Clear", &t)
                                .ghost()
                                .disabled(!self.vm.can_clear())
                                .on_click(cx.listener(|this: &mut Self, _: &ClickEvent, _, cx| {
                                    this.vm.set_all_visible(false);
                                    cx.notify();
                                })),
                        )
                        .child(selected_count(self.vm.checked().len(), &t)),
                );
                let height = vm::list_height(vm::DIALOG_H, f32::from(window.viewport_size().height), other);
                body = body.child(self.list(height, window, cx));
                let batch = self.vm.batch();
                body = body.children(batch_status(batch, &t));
                if batch.is_running() {
                    footer = running_footer(batch.phase(), Self::cancel, Self::stop, cx);
                } else {
                    footer.push(close_button(cx, Self::cancel));
                    footer.push(upload_button("upl-go", self.vm.checked().len(), Self::start, &t, cx));
                }
            }
        }
        Dialog::new("Upload local games to RomM", vm::DIALOG_W)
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

/// Uploads in the background. A failure arrives behind the service's own events, as a message and
/// a finish, so the dialog needs no second way to learn about the end.
pub(super) fn spawn_batch(ui: &Ui, games: Vec<UploadCandidate>, cancel: CancelToken, cx: &App) {
    let (services, events) = (ui.services.clone(), ui.events.clone());
    cx.background_spawn(async move {
        if let Err(e) = services.upload.upload(games, &events, &cancel) {
            let message = e.to_string();
            events.activity(ActivityKind::Error, message.clone());
            events.emit(AppEvent::Upload(UploadEvent::Message {
                is_error: true,
                message,
            }));
            events.emit(AppEvent::Upload(UploadEvent::BatchFinished { cancelled: false }));
        }
    })
    .detach();
}

/// True when this change let go of Shift.
pub(super) fn shift_released(down: &mut bool, ev: &ModifiersChangedEvent) -> bool {
    std::mem::replace(down, ev.modifiers.shift) && !ev.modifiers.shift
}

/// The list is one tab stop; this is its focus and scroll position.
pub(super) struct ListHandles {
    pub focus: FocusHandle,
    pub scroll: ScrollHandle,
}

impl ListHandles {
    pub fn new(cx: &mut App) -> Self {
        Self {
            focus: cx.focus_handle().tab_stop(true),
            scroll: ScrollHandle::new(),
        }
    }
}

pub(super) enum ListKey {
    Move(Move),
    Toggle { shift: bool },
}

pub(super) fn list_key(ev: &KeyDownEvent) -> Option<ListKey> {
    Some(match ev.keystroke.key.as_str() {
        "up" => ListKey::Move(Move::Up),
        "down" => ListKey::Move(Move::Down),
        "home" => ListKey::Move(Move::Home),
        "end" => ListKey::Move(Move::End),
        "space" => ListKey::Toggle {
            shift: ev.keystroke.modifiers.shift,
        },
        _ => return None,
    })
}

/// The bordered scroll area around the rows.
pub(super) fn list_box(
    id: &'static str,
    label: &'static str,
    handles: &ListHandles,
    height: f32,
    rows: Vec<AnyElement>,
    cx: &App,
) -> Div {
    let t = theme(cx);
    div()
        .flex_none()
        .relative()
        .h(px(height))
        .bg(t.bg)
        .border_1()
        .border_color(t.border_strong)
        .rounded(px(t.radius))
        .track_focus(&handles.focus)
        .child(
            div()
                .id(id)
                .size_full()
                // Room for the cursor ring.
                .p_1()
                .flex()
                .flex_col()
                .overflow_y_scroll()
                .track_scroll(&handles.scroll)
                .role(Role::ListBox)
                .aria_label(label)
                .children(rows),
        )
        .child(Scrollbar::new(SharedString::from(format!("{id}-bar")), &handles.scroll))
}

/// One row; the whole of it toggles the checkbox.
pub(super) fn list_row(
    id: (&'static str, usize),
    height: f32,
    disabled: bool,
    cursor: bool,
    t: &Theme,
) -> Stateful<Div> {
    let hover = t.control;
    div()
        .id(id)
        .flex_none()
        .h(px(height))
        .px_2()
        .flex()
        .items_center()
        .gap_2()
        .rounded(px(t.radius_sm))
        .bg(t.bg)
        .when(disabled, |s| s.text_color(t.text_dim))
        .when(!disabled, |s| s.cursor_pointer().hover(move |s| s.bg(hover)))
        .when(cursor, |s| s.shadow(ring(t, t.bg)))
}

/// An icon and a line that may wrap, both in `color`.
pub(super) fn note(icon: Icon, color: gpui::Rgba, text: impl Into<SharedString>) -> Div {
    div()
        .flex()
        .gap_2()
        .text_color(color)
        .child(div().flex_none().pt_1().child(icon_stroked(icon, color, 2.)))
        .child(div().flex_1().min_w_0().child(text.into()))
}

/// "2 selected", at the right end of the toolbar.
pub(super) fn selected_count(n: usize, t: &Theme) -> Div {
    div()
        .flex_1()
        .flex()
        .justify_end()
        .text_size(px(t.font_size_sm))
        .text_color(t.text_dim)
        .child(vm::selected_label(n))
}

/// Progress with its bar while the batch runs, the result line afterwards.
pub(super) fn batch_status(batch: &Batch, t: &Theme) -> Option<Div> {
    if let Some(p) = batch.progress() {
        return Some(
            div()
                .flex()
                .flex_col()
                .gap_2()
                .text_size(px(t.font_size_sm))
                .child(
                    div()
                        .flex()
                        .justify_between()
                        .gap_2()
                        .child(truncated("batch-label", p.label.clone()))
                        .child(div().flex_none().text_color(t.text_dim).child(p.amounts)),
                )
                .child(
                    div()
                        .id("batch-bar")
                        .h(px(vm::BAR_H))
                        .rounded_full()
                        .bg(t.control)
                        .role(Role::ProgressIndicator)
                        .aria_label(p.label)
                        .aria_numeric_value(f64::from(p.fraction * 100.).round())
                        .child(div().h_full().rounded_full().bg(t.accent).w(relative(p.fraction))),
                ),
        );
    }
    let o = batch.outcome()?;
    let line = match o.tone {
        Tone::Ok => note(Icon::Check, t.ok, o.text),
        Tone::Error => note(Icon::Alert, t.error, o.text),
        Tone::Dim => div().text_color(t.text_dim).child(o.text),
    };
    Some(
        div().flex().flex_col().child(line).children(
            o.reason
                .map(|r| div().text_color(t.error).child(truncated("batch-reason", r))),
        ),
    )
}

pub(super) fn dialog_button(id: &'static str, label: impl Into<SharedString>, t: &Theme) -> Button {
    Button::new(id, label).on_surface(t.raised)
}

pub(super) fn close_button<V: 'static>(cx: &mut Context<V>, close: fn(&mut V, &mut Context<V>)) -> AnyElement {
    let t = theme(cx);
    dialog_button("dialog-close", "Close", &t)
        .on_click(cx.listener(move |this: &mut V, _: &ClickEvent, _, cx| close(this, cx)))
        .into_any_element()
}

pub(super) fn upload_button<V: 'static>(
    id: &'static str,
    checked: usize,
    start: fn(&mut V, &mut Context<V>),
    t: &Theme,
    cx: &mut Context<V>,
) -> AnyElement {
    let button = dialog_button(id, vm::upload_label(checked), t);
    if checked == 0 {
        return button.disabled(true).into_any_element();
    }
    button
        .primary()
        .on_click(cx.listener(move |this: &mut V, _: &ClickEvent, _, cx| start(this, cx)))
        .into_any_element()
}

/// "Close, keep uploading" and "Stop upload" ("Stopping…" once pressed).
pub(super) fn running_footer<V: 'static>(
    phase: Phase,
    close: fn(&mut V, &mut Context<V>),
    stop: fn(&mut V, &mut Context<V>),
    cx: &mut Context<V>,
) -> Vec<AnyElement> {
    let t = theme(cx);
    let stopping = phase == Phase::Stopping;
    let label = if stopping { "Stopping\u{2026}" } else { "Stop upload" };
    vec![
        dialog_button("batch-hide", "Close, keep uploading", &t)
            .ghost()
            .on_click(cx.listener(move |this: &mut V, _: &ClickEvent, _, cx| close(this, cx)))
            .into_any_element(),
        dialog_button("batch-stop", label, &t)
            .disabled(stopping)
            .on_click(cx.listener(move |this: &mut V, _: &ClickEvent, _, cx| stop(this, cx)))
            .into_any_element(),
    ]
}
