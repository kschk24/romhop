//! The frame of a dialog (spec §5.6): title, scrolling body, footer buttons. The shell's dialog host
//! draws the backdrop, keeps the focus inside and handles Escape.
use gpui::{
    AnyElement, App, FontWeight, IntoElement, KeyDownEvent, ModifiersChangedEvent, RenderOnce, ScrollHandle,
    SharedString, Window, div, prelude::*, px,
};

use super::Scrollbar;
use crate::theme::theme;

type ModifiersHandler = Box<dyn Fn(&ModifiersChangedEvent, &mut Window, &mut App) + 'static>;
type KeyHandler = Box<dyn Fn(&KeyDownEvent, &mut Window, &mut App) + 'static>;

/// `Dialog::new(title, width).body(..).footer(..)`. Controls inside sit on `theme.raised`. The main
/// button goes last in the footer.
#[derive(IntoElement)]
pub struct Dialog {
    title: SharedString,
    aside: Option<SharedString>,
    width: f32,
    height: Option<f32>,
    body: Option<AnyElement>,
    footer: Vec<AnyElement>,
    on_modifiers: Option<ModifiersHandler>,
    on_key: Option<KeyHandler>,
    scroll: Option<ScrollHandle>,
}

impl Dialog {
    pub fn new(title: impl Into<SharedString>, width: f32) -> Self {
        Self {
            title: title.into(),
            aside: None,
            width,
            height: None,
            body: None,
            footer: Vec::new(),
            on_modifiers: None,
            on_key: None,
            scroll: None,
        }
    }

    /// Fixed height (still capped by the window); the footer then stays at the bottom.
    pub fn height(mut self, height: f32) -> Self {
        self.height = Some(height);
        self
    }

    /// Small dim text at the right end of the title row ("Step 1 of 3").
    pub fn aside(mut self, text: impl Into<SharedString>) -> Self {
        self.aside = Some(text.into());
        self
    }

    pub fn body(mut self, body: impl IntoElement) -> Self {
        self.body = Some(body.into_any_element());
        self
    }

    /// Keys pressed while a control of the dialog has the focus.
    pub fn on_key_down(mut self, f: impl Fn(&KeyDownEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_key = Some(Box::new(f));
        self
    }

    /// The body's scroll position, for a dialog that scrolls it itself.
    pub fn scroll_handle(mut self, handle: ScrollHandle) -> Self {
        self.scroll = Some(handle);
        self
    }

    pub fn footer(mut self, footer: Vec<AnyElement>) -> Self {
        self.footer = footer;
        self
    }

    pub fn on_modifiers_changed(mut self, f: impl Fn(&ModifiersChangedEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_modifiers = Some(Box::new(f));
        self
    }
}

impl RenderOnce for Dialog {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = theme(cx);
        let scroll = self.scroll.unwrap_or_else(|| {
            window
                .use_keyed_state("dialog-scroll", cx, |_, _| ScrollHandle::new())
                .read(cx)
                .clone()
        });
        let frame = div()
            .id("dialog")
            .w(px(self.width))
            // The host leaves 80 px at the sides and 60 px above and below.
            .max_w_full()
            .max_h_full()
            .when_some(self.height, |d, h| d.h(px(h)))
            .flex()
            .flex_col()
            .gap_3()
            .p_5()
            .bg(t.raised)
            .text_color(t.text)
            .border_1()
            .border_color(t.border_strong)
            .rounded(px(t.radius))
            .child(
                div()
                    .flex_none()
                    .flex()
                    .justify_between()
                    .items_center()
                    .gap_3()
                    .child(
                        div()
                            .text_size(px(t.font_size_title))
                            .font_weight(FontWeight::BOLD)
                            .child(self.title),
                    )
                    .children(self.aside.map(|a| {
                        div()
                            .flex_none()
                            .text_size(px(t.font_size_sm))
                            .text_color(t.text_dim)
                            .child(a)
                    })),
            )
            .child(
                div()
                    .relative()
                    .min_h_0()
                    .when(self.height.is_some(), |d| d.flex_1())
                    .flex()
                    .flex_col()
                    // The scroll area clips, so it keeps 4 px around its content for the focus ring.
                    .mx(px(-4.))
                    .child(
                        div()
                            .id("dialog-body")
                            .min_h_0()
                            .p_1()
                            .overflow_y_scroll()
                            .track_scroll(&scroll)
                            .children(self.body),
                    )
                    .child(Scrollbar::new("dialog-scrollbar", &scroll)),
            )
            .child(div().flex_none().flex().justify_end().gap_3().children(self.footer));
        let frame = match self.on_modifiers {
            Some(f) => frame.on_modifiers_changed(f),
            None => frame,
        };
        match self.on_key {
            Some(f) => frame.on_key_down(f),
            None => frame,
        }
    }
}
