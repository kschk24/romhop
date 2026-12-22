//! Hover tooltip, and truncated text that shows its full value in one (spec §4.6).
use gpui::{
    AnyView, App, AppContext as _, Context, Div, ElementId, IntoElement, Render, SharedString, Stateful, Window, div,
    prelude::*, px,
};

use crate::theme::{text_root, theme};

struct Tip(SharedString);

impl Render for Tip {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = theme(cx);
        // A tooltip is its own view tree, so it sets the text style itself.
        text_root(div(), cx)
            .max_w(px(480.))
            .px_2()
            .py_1()
            .text_size(px(t.font_size_sm))
            .bg(t.raised)
            .border_1()
            .border_color(t.border_strong)
            .rounded(px(t.radius_sm))
            .child(self.0.clone())
    }
}

/// For `.tooltip(..)` on any element with an id.
pub fn tooltip(text: impl Into<SharedString>) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
    let text = text.into();
    move |_, cx| cx.new(|_| Tip(text.clone())).into()
}

/// One line, cut with an ellipsis; hovering shows all of it.
pub fn truncated(id: impl Into<ElementId>, text: impl Into<SharedString>) -> Stateful<Div> {
    let text = text.into();
    div()
        .id(id.into())
        .min_w_0()
        .truncate()
        .tooltip(tooltip(text.clone()))
        .child(text)
}
