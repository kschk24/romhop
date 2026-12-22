//! A game's cover, or the placeholder while there is none.
use gpui::{Div, ObjectFit, Pixels, Rgba, div, img, prelude::*, px};
use romhop_ui_model::vm::gallery::{COVER_LOADING, NO_COVER};

use crate::covers::CoverState;
use crate::theme::Theme;

/// Below this width the placeholder has no room for words.
const WORDS_FROM: f32 = 60.;

/// `w` x `h` px. Only the top corners are round when something is `joined` below.
pub fn cover_box(state: CoverState, w: f32, h: f32, joined: bool, t: &Theme) -> Div {
    let radius: Pixels = px(t.radius);
    let fill: Rgba = t.bg;
    let dim = t.text_dim;
    let frame = div().flex_none().w(px(w)).h(px(h));
    match state {
        CoverState::Ready(image) => {
            let image = img(image).w(px(w)).h(px(h)).object_fit(ObjectFit::Cover);
            frame.child(if joined {
                image.rounded_t(radius)
            } else {
                image.rounded(radius)
            })
        }
        other => {
            let frame = if joined {
                frame.rounded_t(radius)
            } else {
                frame.rounded(radius)
            };
            frame
                .bg(fill)
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(t.font_size_sm))
                .text_color(dim)
                .when(w > WORDS_FROM, |s| {
                    s.child(if matches!(other, CoverState::Loading) {
                        COVER_LOADING
                    } else {
                        NO_COVER
                    })
                })
        }
    }
}
