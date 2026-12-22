//! One choice of a few (spec §4.6): a radio group that is one tab stop, Left and Right move.
use gpui::{
    App, ElementId, FontWeight, IntoElement, KeyDownEvent, RenderOnce, Role, SharedString, Toggled, Window, div,
    prelude::*, px,
};
use romhop_ui_model::vm::menu::{Move, step};

use super::focus::ring;
use super::glyph::{Icon, icon_stroked};
use crate::theme::theme;

type ChangeHandler = std::rc::Rc<dyn Fn(usize, &mut Window, &mut App) + 'static>;

/// `Segmented::new(id, ["System", "Light", "Dark"], selected).on_change(..)`.
#[derive(IntoElement)]
pub struct Segmented {
    id: ElementId,
    options: Vec<SharedString>,
    selected: usize,
    on_change: Option<ChangeHandler>,
}

impl Segmented {
    pub fn new<S: Into<SharedString>>(
        id: impl Into<ElementId>,
        options: impl IntoIterator<Item = S>,
        selected: usize,
    ) -> Self {
        Self {
            id: id.into(),
            options: options.into_iter().map(Into::into).collect(),
            selected,
            on_change: None,
        }
    }

    pub fn on_change(mut self, f: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(std::rc::Rc::new(f));
        self
    }
}

impl RenderOnce for Segmented {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = theme(cx);
        let focus = window
            .use_keyed_state(self.id.clone(), cx, |_, cx| cx.focus_handle())
            .read(cx)
            .clone()
            .tab_stop(true);
        let ringed = focus.is_focused(window) && window.last_input_was_keyboard();
        let selected = self.selected;
        let selectable = vec![true; self.options.len()];
        let on_change = self.on_change;
        let segments = self.options.into_iter().enumerate().map(|(i, label)| {
            let on = i == selected;
            let on_click = on_change.clone();
            div()
                .id(("segment", i))
                .h(px(28.))
                .px_3()
                .flex()
                .items_center()
                .gap_1()
                .rounded(px(t.radius_sm))
                .cursor_pointer()
                .bg(if on { t.olive } else { t.control })
                .text_color(if on { t.on_olive } else { t.text })
                .when(on, |s| s.font_weight(FontWeight::BOLD))
                .when(!on, |s| s.hover(move |s| s.bg(t.control_hover)))
                .when(on && ringed, |s| s.shadow(ring(&t, t.panel)))
                .role(Role::RadioButton)
                .aria_label(label.clone())
                .aria_toggled(if on { Toggled::True } else { Toggled::False })
                .when_some(on_click, |s, f| s.on_click(move |_, window, cx| f(i, window, cx)))
                .children(on.then(|| icon_stroked(Icon::Check, t.on_olive, 2.)))
                .child(label)
        });
        let segments: Vec<_> = segments.collect();
        div()
            .id(self.id)
            .flex()
            .gap_2()
            .track_focus(&focus)
            .role(Role::RadioGroup)
            .on_key_down(move |ev: &KeyDownEvent, window, cx| {
                let dir = match ev.keystroke.key.as_str() {
                    "left" => Move::Up,
                    "right" => Move::Down,
                    _ => return,
                };
                cx.stop_propagation();
                let next = step(selected, &selectable, dir);
                if next != selected
                    && let Some(f) = &on_change
                {
                    f(next, window, cx);
                }
            })
            .children(segments)
    }
}
