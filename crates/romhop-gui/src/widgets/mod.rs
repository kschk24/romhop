//! Shared widgets. Hand-built (spec §7); `text_input` is its own unit.
pub mod text_input;

use gpui::{AnyElement, App, Div, ElementId, SharedString, Stateful};

/// Themed push button. Attach `.on_click(cx.listener(..))`. `primary` = accent fill.
pub fn button(id: impl Into<ElementId>, label: impl Into<SharedString>, primary: bool, cx: &App) -> Stateful<Div> {
    let _ = (id.into(), label.into(), primary, cx);
    todo!("seam: button")
}

/// Disabled look, no click handling.
pub fn button_disabled(id: impl Into<ElementId>, label: impl Into<SharedString>, cx: &App) -> Stateful<Div> {
    let _ = (id.into(), label.into(), cx);
    todo!("seam: button_disabled")
}

/// Modal frame: title bar + body + footer row (buttons). The shell draws the dimmed backdrop.
pub fn dialog_frame(title: impl Into<SharedString>, body: AnyElement, footer: Vec<AnyElement>, cx: &App) -> Div {
    let _ = (title.into(), body, footer, cx);
    todo!("seam: dialog_frame")
}
