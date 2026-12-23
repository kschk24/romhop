//! "What's new" dialog: the whole changelog, scrollable by wheel and keys. Content:
//! `romhop_ui_model::vm::whats_new`.
use gpui::{
    AnyElement, ClickEvent, Context, FocusHandle, FontStyle, FontWeight, HighlightStyle, IntoElement, KeyDownEvent,
    Render, ScrollHandle, StyledText, UnderlineStyle, Window, div, point, prelude::*, px,
};
use romhop_ui_model::AppEvent;
use romhop_ui_model::vm::whats_new::{self as vm, Block, Kind, Style};

use super::upload::dialog_button;
use crate::Ui;
use crate::theme::{Theme, prose, theme};
use crate::widgets::Dialog;

const WIDTH: f32 = 640.;
/// Capped by the window.
const HEIGHT: f32 = 560.;
/// One press of an arrow key.
const LINE: f32 = 40.;
const INDENT: f32 = 16.;

pub struct WhatsNewDialog {
    pub ui: Ui,
    blocks: Vec<Block>,
    scroll: ScrollHandle,
    close_focus: FocusHandle,
    focus_start: bool,
}

impl WhatsNewDialog {
    pub fn new(ui: Ui, cx: &mut Context<Self>) -> Self {
        let svc = ui.services.settings.clone();
        cx.background_spawn(async move { svc.mark_whats_new_seen() }).detach();
        Self {
            ui,
            blocks: vm::blocks(vm::CHANGELOG),
            scroll: ScrollHandle::new(),
            close_focus: cx.focus_handle(),
            focus_start: true,
        }
    }

    pub fn cancel(&mut self, _cx: &mut Context<Self>) {
        self.ui.events.emit(AppEvent::CloseDialog);
    }

    /// How far the text is scrolled down (tests).
    pub fn scrolled(&self) -> f32 {
        -f32::from(self.scroll.offset().y)
    }

    fn key(&mut self, ev: &KeyDownEvent, cx: &mut Context<Self>) {
        let page = f32::from(self.scroll.bounds().size.height) - LINE;
        let max = f32::from(self.scroll.max_offset().y);
        let to = match ev.keystroke.key.as_str() {
            "up" => self.scrolled() - LINE,
            "down" => self.scrolled() + LINE,
            "pageup" => self.scrolled() - page,
            "pagedown" => self.scrolled() + page,
            "home" => 0.,
            "end" => max,
            _ => return,
        };
        self.scroll
            .set_offset(point(self.scroll.offset().x, px(-to.clamp(0., max.max(0.)))));
        cx.stop_propagation();
        cx.notify();
    }
}

fn highlight(style: Style, t: &Theme) -> HighlightStyle {
    match style {
        Style::Bold => HighlightStyle {
            font_weight: Some(FontWeight::BOLD),
            ..Default::default()
        },
        Style::Italic => HighlightStyle {
            font_style: Some(FontStyle::Italic),
            ..Default::default()
        },
        // The whole UI is monospace, so code needs a fill to stand out.
        Style::Code => HighlightStyle {
            background_color: Some(t.control.into()),
            ..Default::default()
        },
        Style::Link => HighlightStyle {
            color: Some(t.accent.into()),
            underline: Some(UnderlineStyle {
                thickness: px(1.),
                ..Default::default()
            }),
            ..Default::default()
        },
    }
}

/// The spans as ranges that do not overlap, which `StyledText` needs; nested styles are merged.
fn highlights(block: &Block, t: &Theme) -> Vec<(std::ops::Range<usize>, HighlightStyle)> {
    let mut edges: Vec<usize> = block.spans.iter().flat_map(|(r, _)| [r.start, r.end]).collect();
    edges.sort_unstable();
    edges.dedup();
    edges
        .windows(2)
        .filter_map(|w| {
            let mut covering = block
                .spans
                .iter()
                .filter(|(r, _)| r.start <= w[0] && w[1] <= r.end)
                .map(|(_, s)| highlight(*s, t))
                .peekable();
            covering.peek()?;
            Some((
                w[0]..w[1],
                covering.fold(HighlightStyle::default(), |a, b| a.highlight(b)),
            ))
        })
        .collect()
}

fn block_view(ix: usize, block: &Block, t: &Theme) -> AnyElement {
    let text = StyledText::new(block.text.clone()).with_highlights(highlights(block, t));
    match block.kind {
        Kind::Heading(level) => div()
            .when(ix > 0, |d| d.pt_3())
            .font_weight(FontWeight::BOLD)
            .when(level <= 2, |d| d.text_size(px(t.font_size_title)).text_color(t.accent))
            .child(text)
            .into_any_element(),
        Kind::Bullet(depth) => div()
            .flex()
            .items_start()
            .gap_2()
            .pl(px(INDENT * f32::from(depth)))
            .child(div().flex_none().text_color(t.text_dim).child("•"))
            .child(div().flex_1().min_w_0().child(text))
            .into_any_element(),
        Kind::Paragraph(depth) => div().pl(px(INDENT * f32::from(depth))).child(text).into_any_element(),
    }
}

impl Render for WhatsNewDialog {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = theme(cx);
        if std::mem::take(&mut self.focus_start) {
            window.focus(&self.close_focus, cx);
        }
        let close = dialog_button("dialog-close", "Close", &t)
            .focus_handle(&self.close_focus)
            .on_click(cx.listener(|this: &mut Self, _: &ClickEvent, _, cx| this.cancel(cx)))
            .into_any_element();
        let body = prose(div(), cx)
            .flex()
            .flex_col()
            .gap_2()
            .pr_3()
            .children(self.blocks.iter().enumerate().map(|(ix, b)| block_view(ix, b, &t)));
        // Keys reach the handler from the focused Close button.
        Dialog::new(vm::TITLE, WIDTH)
            .height(HEIGHT)
            .scroll_handle(self.scroll.clone())
            .on_key_down(cx.listener(|this, ev, _, cx| this.key(ev, cx)))
            .body(body)
            .footer(vec![close])
    }
}
