//! The color theme as preview cards (spec §9.3): a radio group like `Segmented`, one tab stop,
//! Left and Right move. Each preview uses that family's own colors in the active light or dark mode.
use gpui::{
    App, ElementId, FontWeight, IntoElement, KeyDownEvent, RenderOnce, Role, SharedString, Toggled, Window,
    WindowAppearance, div, prelude::*, px,
};
use romhop_ui_model::vm::menu::{Move, step};

use super::focus::ring;
use super::glyph::{Icon, icon_stroked};
use crate::theme::{Theme, theme};

type ChangeHandler = std::rc::Rc<dyn Fn(usize, &mut Window, &mut App) + 'static>;

/// `ThemeCards::new(id, [("moss", "Moss"), ..], selected).on_change(..)`.
#[derive(IntoElement)]
pub struct ThemeCards {
    id: ElementId,
    /// `(family, shown name)`.
    options: Vec<(&'static str, SharedString)>,
    selected: usize,
    on_change: Option<ChangeHandler>,
}

impl ThemeCards {
    pub fn new<S: Into<SharedString>>(
        id: impl Into<ElementId>,
        options: impl IntoIterator<Item = (&'static str, S)>,
        selected: usize,
    ) -> Self {
        Self {
            id: id.into(),
            options: options.into_iter().map(|(f, n)| (f, n.into())).collect(),
            selected,
            on_change: None,
        }
    }

    pub fn on_change(mut self, f: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(std::rc::Rc::new(f));
        self
    }
}

/// A miniature window: the three stripes and a panel with two lines of text.
fn preview(t: Theme) -> impl IntoElement {
    let line = |w: f32, color| div().w(px(w)).h(px(3.)).rounded(px(1.5)).bg(color);
    div()
        .h(px(42.))
        .flex()
        .p(px(5.))
        .rounded(px(t.radius_sm))
        .bg(t.bg)
        .children([t.olive, t.yellow, t.orange].map(|c| div().w(px(5.)).h_full().bg(c)))
        .child(
            div()
                .flex_1()
                .ml(px(4.))
                .flex()
                .flex_col()
                .justify_center()
                .gap(px(5.))
                .px(px(6.))
                .rounded(px(t.radius_sm))
                .bg(t.panel)
                .child(line(34., t.text))
                .child(line(22., t.text_dim)),
        )
}

impl RenderOnce for ThemeCards {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = theme(cx);
        let mode = if t.dark { "dark" } else { "light" };
        let focus = window
            .use_keyed_state(self.id.clone(), cx, |_, cx| cx.focus_handle())
            .read(cx)
            .clone()
            .tab_stop(true);
        let ringed = focus.is_focused(window) && window.last_input_was_keyboard();
        let selected = self.selected;
        let selectable = vec![true; self.options.len()];
        let on_change = self.on_change;
        let cards = self.options.into_iter().enumerate().map(|(i, (family, name))| {
            let on = i == selected;
            let on_click = on_change.clone();
            div()
                .id(("theme-card", i))
                .debug_selector(|| format!("theme-card-{family}"))
                .flex_none()
                .w(px(120.))
                .h(px(80.))
                // 6 px of padding, two of them the border.
                .p(px(4.))
                .flex()
                .flex_col()
                .justify_between()
                .rounded(px(t.radius))
                .bg(t.raised)
                .border_2()
                .border_color(if on { t.accent } else { t.raised })
                .cursor_pointer()
                .when(on && ringed, |s| s.shadow(ring(&t, t.panel)))
                .role(Role::RadioButton)
                .aria_label(name.clone())
                .aria_toggled(if on { Toggled::True } else { Toggled::False })
                .when_some(on_click, |s, f| s.on_click(move |_, window, cx| f(i, window, cx)))
                // The mode is fixed above, so the appearance argument is not looked at.
                .child(preview(Theme::resolve(family, mode, WindowAppearance::Dark)))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_1()
                        .px_1()
                        .when(on, |s| {
                            s.font_weight(FontWeight::BOLD)
                                .child(icon_stroked(Icon::Check, t.text, 2.))
                        })
                        .child(name),
                )
        });
        let cards: Vec<_> = cards.collect();
        div()
            .id(self.id)
            // Cards go to a second line in a narrow settings column.
            .flex_1()
            .min_w_0()
            .flex()
            .flex_wrap()
            .gap_3()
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
            .children(cards)
    }
}
