//! Screen `activity`. Shape and rules: see `crate` docs. View-model: `romhop_ui_model::vm::activity`.
//! Look: redesign spec §10. A GPUI `list`, because rows differ in height.
use gpui::{
    AnyElement, Context, FocusHandle, FontWeight, IntoElement, KeyDownEvent, ListAlignment, ListOffset, ListState,
    Render, Role, Window, div, list, prelude::*, px,
};
use romhop_ui_model::vm::activity::{ActivityVm, EMPTY_TEXT, EMPTY_TITLE, SUBTITLE, TITLE, time_text};
use romhop_ui_model::{ActivityKind, AppEvent};

use crate::Ui;
use crate::theme::theme;
use crate::widgets::Scrollbar;
use crate::widgets::focus::ring;
use crate::widgets::glyph::{Icon, icon};

const TIME_W: f32 = 84.;
const GLYPH_W: f32 = 24.;
const MESSAGE_W: f32 = 640.;
/// Distance of one Up or Down press.
const LINE: f32 = 28.;

/// Session activity log page (Route::ActivityLog), newest first.
pub struct ActivityLogView {
    pub ui: Ui,
    pub vm: ActivityVm,
    list: ListState,
    focus: FocusHandle,
}

impl ActivityLogView {
    pub fn new(ui: Ui, cx: &mut Context<Self>) -> Self {
        Self {
            ui,
            vm: ActivityVm::new(),
            // All rows are measured, so the scrollbar has the right size.
            list: ListState::new(0, ListAlignment::Top, px(200.)).measure_all(),
            focus: cx.focus_handle(),
        }
    }

    pub fn on_event(&mut self, event: &AppEvent, cx: &mut Context<Self>) {
        if let AppEvent::Activity(ev) = event {
            self.vm.push(ev.clone());
            // The list keeps the row it shows in place. At the top that would hide the new one.
            let top = self.list.logical_scroll_top();
            let at_top = top.item_ix == 0 && top.offset_in_item == px(0.);
            self.list.splice(0..0, 1);
            if at_top {
                self.list.scroll_to(ListOffset::default());
            }
            cx.notify();
        }
    }

    /// Puts the keyboard on the log (tests).
    pub fn focus_list(&self, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus, cx);
    }

    /// Index of the topmost row in view and how far it is scrolled out (tests).
    pub fn scroll_top(&self) -> (usize, f32) {
        let top = self.list.logical_scroll_top();
        (top.item_ix, f32::from(top.offset_in_item))
    }

    fn key(&mut self, ev: &KeyDownEvent, cx: &mut Context<Self>) {
        let page = self.list.viewport_bounds().size.height - px(LINE);
        match ev.keystroke.key.as_str() {
            "up" => self.list.scroll_by(px(-LINE)),
            "down" => self.list.scroll_by(px(LINE)),
            "pageup" => self.list.scroll_by(-page),
            "pagedown" => self.list.scroll_by(page),
            "home" => self.list.scroll_to(ListOffset::default()),
            "end" => self.list.scroll_to_end(),
            _ => return,
        }
        cx.stop_propagation();
        cx.notify();
    }

    fn row(&mut self, ix: usize, _: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let t = theme(cx);
        let Some(ev) = self.vm.row(ix) else {
            return div().into_any_element();
        };
        let error = ev.kind == ActivityKind::Error;
        div()
            .flex()
            .items_start()
            .pb_2()
            .child(
                div()
                    .flex_none()
                    .w(px(TIME_W))
                    .text_size(px(t.font_size_sm))
                    .text_color(t.text_dim)
                    .child(time_text(ev)),
            )
            .child(
                div()
                    .flex_none()
                    .w(px(GLYPH_W))
                    .children(error.then(|| icon(Icon::Alert, t.error))),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .max_w(px(MESSAGE_W))
                    .when(error, |s| s.text_color(t.error))
                    .child(ev.message.clone()),
            )
            .into_any_element()
    }
}

impl Render for ActivityLogView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = theme(cx);
        let header = div()
            .flex_none()
            .flex()
            .items_baseline()
            .gap_4()
            .px_4()
            .pt_4()
            .pb_3()
            .child(
                div()
                    .text_size(px(t.font_size_title))
                    .font_weight(FontWeight::BOLD)
                    .child(TITLE),
            )
            .child(
                div()
                    .text_size(px(t.font_size_sm))
                    .text_color(t.text_dim)
                    .child(SUBTITLE),
            );
        let body = if self.vm.is_empty() {
            div()
                .flex()
                .flex_col()
                .gap_2()
                .px_4()
                .max_w(px(430.))
                .child(div().font_weight(FontWeight::BOLD).child(EMPTY_TITLE))
                .child(div().text_color(t.text_dim).child(EMPTY_TEXT))
                .into_any_element()
        } else {
            // Padding around the focused box leaves room for its ring.
            div()
                .flex_1()
                .min_h_0()
                .px(px(10.))
                .pb(px(10.))
                .child(
                    div()
                        .id("activity-log")
                        .relative()
                        .size_full()
                        .px(px(6.))
                        .rounded(px(t.radius_sm))
                        .bg(t.panel)
                        .tab_index(0)
                        .track_focus(&self.focus)
                        .focus_visible(move |s| s.shadow(ring(&t, t.panel)))
                        .role(Role::List)
                        .aria_label(TITLE)
                        .on_key_down(cx.listener(|this, ev: &KeyDownEvent, _, cx| this.key(ev, cx)))
                        .child(list(self.list.clone(), cx.processor(Self::row)).size_full())
                        .child(Scrollbar::new("activity-scrollbar", &self.list)),
                )
                .into_any_element()
        };
        div()
            .flex()
            .flex_col()
            .size_full()
            .text_size(px(t.font_size))
            .text_color(t.text)
            .child(header)
            .child(body)
    }
}
