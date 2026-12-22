//! Progress bar (spec §4.6): 4 px, unknown size is a segment that moves. With reduced motion GPUI
//! renders the animation's first frame, so the segment stands still.
use std::time::Duration;

use gpui::{Animation, AnimationExt, App, ElementId, IntoElement, Role, SharedString, div, prelude::*, px, relative};

use crate::theme::theme;

const HEIGHT: f32 = 4.;
/// Width of the moving segment, as a part of the track.
const SEGMENT: f32 = 0.3;
const LOOP: Duration = Duration::from_millis(1400);

/// `fraction` is 0..=1, `None` when the size is unknown.
pub fn progress_bar(
    id: &'static str,
    label: impl Into<SharedString>,
    fraction: Option<f32>,
    cx: &App,
) -> impl IntoElement {
    let t = theme(cx);
    let fill = div().h_full().rounded_full().bg(t.accent);
    div()
        .id(id)
        .w_full()
        .h(px(HEIGHT))
        .rounded_full()
        .overflow_hidden()
        .bg(t.control)
        .role(Role::ProgressIndicator)
        .aria_label(label.into())
        .when_some(fraction, |d, f| d.aria_numeric_value(f64::from(f * 100.).round()))
        .child(match fraction {
            Some(f) => fill.w(relative(f)).into_any_element(),
            None => fill
                .relative()
                .w(relative(SEGMENT))
                .with_animation(
                    ElementId::from(id),
                    Animation::new(LOOP).repeat().with_max_fps(30.),
                    |d, delta| d.left(relative(delta * (1. - SEGMENT))),
                )
                .into_any_element(),
        })
}
