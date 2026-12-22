//! Shared widgets. Hand-built (spec §7); `text_input` is its own unit.
pub mod busy;
mod button;
mod checkbox;
pub mod dropdown;
pub mod focus;
pub mod glyph;
mod scrollbar;
mod segmented;
pub mod text_input;
pub mod tooltip;

pub use button::{Button, ButtonKind};
pub use checkbox::Checkbox;
pub use dropdown::{DropItem, Dropdown, Picked};
pub use scrollbar::{Scrollable, Scrollbar};
pub use segmented::Segmented;

use gpui::{AnyElement, App, Div, SharedString, div, prelude::*, px};

use crate::theme::theme;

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
