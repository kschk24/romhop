//! Checkbox with its label as part of the click target (spec §4.3).
use gpui::{
    App, ClickEvent, ElementId, IntoElement, RenderOnce, Rgba, Role, SharedString, Toggled, Window, div, prelude::*, px,
};

use super::button::ClickHandler;
use super::focus::ring;
use super::glyph::{Icon, icon_stroked};
use crate::theme::theme;

/// `Checkbox::new(id, checked).label("..").on_click(cx.listener(..))`; use `ClickEvent::modifiers()`
/// for shift-ranges.
#[derive(IntoElement)]
pub struct Checkbox {
    id: ElementId,
    checked: bool,
    label: Option<SharedString>,
    aria: Option<SharedString>,
    disabled: bool,
    tab_stop: bool,
    surface: Option<Rgba>,
    on_click: Option<ClickHandler>,
}

impl Checkbox {
    pub fn new(id: impl Into<ElementId>, checked: bool) -> Self {
        Self {
            id: id.into(),
            checked,
            label: None,
            aria: None,
            disabled: false,
            tab_stop: true,
            surface: None,
            on_click: None,
        }
    }

    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Accessible name of a box without a visible label.
    pub fn aria_label(mut self, label: impl Into<SharedString>) -> Self {
        self.aria = Some(label.into());
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// `false` inside a list or grid that is one tab stop.
    pub fn tab_stop(mut self, tab_stop: bool) -> Self {
        self.tab_stop = tab_stop;
        self
    }

    /// The color behind the checkbox when it is not `panel`.
    pub fn on_surface(mut self, surface: Rgba) -> Self {
        self.surface = Some(surface);
        self
    }

    pub fn on_click(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Box::new(f));
        self
    }
}

impl RenderOnce for Checkbox {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = theme(cx);
        let surface = self.surface.unwrap_or(t.panel);
        let tab_stop = self.tab_stop && !self.disabled;
        // Own focus handle: the ring goes around the box, not around the whole row.
        let focus = window
            .use_keyed_state(self.id.clone(), cx, |_, cx| cx.focus_handle())
            .read(cx)
            .clone()
            .tab_stop(tab_stop);
        let ringed = focus.is_focused(window) && window.last_input_was_keyboard();
        let (fill, edge) = match (self.checked, self.disabled) {
            (true, false) => (t.accent, t.accent),
            (true, true) => (t.control, t.control),
            (false, false) => (t.bg, t.border_strong),
            (false, true) => (t.bg, t.border),
        };
        let mark = if self.disabled { t.text_dim } else { t.on_accent };
        let square = div()
            .flex_none()
            .w(px(16.))
            .h(px(16.))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(t.radius_sm))
            .border(px(1.5))
            .border_color(edge)
            .bg(fill)
            .when(ringed, |s| s.shadow(ring(&t, surface)))
            .when(self.checked, |s| s.child(icon_stroked(Icon::Check, mark, 2.)));
        let name = self.aria.or_else(|| self.label.clone()).unwrap_or_default();
        div()
            .id(self.id)
            .flex()
            .items_center()
            .gap_2()
            .min_h(px(24.))
            // The hover fill reaches 4 px past the box and the label without moving them.
            .px_1()
            .mx(px(-4.))
            .rounded(px(t.radius_sm))
            .when(self.disabled, |s| s.text_color(t.text_dim))
            .role(Role::CheckBox)
            .aria_label(name)
            .aria_toggled(if self.checked { Toggled::True } else { Toggled::False })
            .child(square)
            .children(self.label)
            .when(!self.disabled, |s| {
                s.track_focus(&focus)
                    .cursor_pointer()
                    .hover(move |s| s.bg(t.control))
                    .when_some(self.on_click, |s, f| s.on_click(f))
            })
    }
}
