//! Shared widgets. Hand-built (spec §7); `text_input` is its own unit.
pub mod busy;
pub mod text_input;

use gpui::{AnyElement, App, Div, ElementId, SharedString, Stateful, div, prelude::*, px};

use crate::theme::theme;

/// Themed push button. Attach `.on_click(cx.listener(..))`. `primary` = accent fill.
pub fn button(id: impl Into<ElementId>, label: impl Into<SharedString>, primary: bool, cx: &App) -> Stateful<Div> {
    let t = theme(cx);
    let (bg, fg) = if primary {
        (t.accent, gpui::rgb(0xffffff))
    } else {
        (t.panel, t.text)
    };
    div()
        .id(id.into())
        .px_3()
        .py_1()
        .rounded(px(t.radius))
        .border_1()
        .border_color(t.border)
        .bg(bg)
        .text_color(fg)
        .cursor_pointer()
        .hover(move |s| s.border_color(t.accent))
        .child(label.into())
}

/// Themed 16px checkbox. Attach `.on_click(cx.listener(..))` (use `ClickEvent::modifiers()` for shift-range).
pub fn checkbox(id: impl Into<ElementId>, checked: bool, cx: &App) -> Stateful<Div> {
    let t = theme(cx);
    div()
        .id(id.into())
        .flex_none()
        .w(px(16.))
        .h(px(16.))
        .rounded(px(3.))
        .border_1()
        .border_color(if checked { t.accent } else { t.border })
        .bg(if checked { t.accent } else { t.bg })
        .text_xs()
        .text_color(t.bg)
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .child(if checked { "\u{2713}" } else { "" })
}

/// Disabled look, no click handling.
pub fn button_disabled(id: impl Into<ElementId>, label: impl Into<SharedString>, cx: &App) -> Stateful<Div> {
    let t = theme(cx);
    div()
        .id(id.into())
        .px_3()
        .py_1()
        .rounded(px(t.radius))
        .border_1()
        .border_color(t.border)
        .bg(t.panel)
        .text_color(t.text_dim)
        .opacity(0.6)
        .child(label.into())
}

/// Modal frame: title bar + body + footer row (buttons). The shell draws the dimmed backdrop.
pub fn dialog_frame(title: impl Into<SharedString>, body: AnyElement, footer: Vec<AnyElement>, cx: &App) -> Div {
    let t = theme(cx);
    div()
        .flex()
        .flex_col()
        .min_w(px(420.))
        .max_w(px(720.))
        .bg(t.panel)
        .text_color(t.text)
        .border_1()
        .border_color(t.border)
        .rounded(px(t.radius))
        .child(
            div()
                .px_4()
                .py_2()
                .border_b_1()
                .border_color(t.border)
                .font_weight(gpui::FontWeight::BOLD)
                .child(title.into()),
        )
        .child(div().p_4().child(body))
        .child(div().flex().justify_end().gap_2().px_4().py_2().children(footer))
}
