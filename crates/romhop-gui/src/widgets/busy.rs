//! Animated busy indicator: three moving dots plus a label (TASK-072.20). Animation lives here only.
use std::time::Duration;

use gpui::{Animation, AnimationExt, AnyElement, App, ElementId, div, prelude::*, px};

use crate::theme::theme;

/// One full wave of the three dots.
const LOOP: Duration = Duration::from_millis(1000);
/// Phase shift between neighbouring dots, as a fraction of the loop.
const PHASE: f32 = 0.2;
const DOTS: usize = 3;

/// Opacity of a dot at loop position `t` (0..1) with phase shift `phase`: a triangle wave between 0.25 and 1.
fn dot_opacity(t: f32, phase: f32) -> f32 {
    let x = (t - phase).rem_euclid(1.0);
    let tri = if x < 0.5 { x * 2.0 } else { (1.0 - x) * 2.0 };
    0.25 + 0.75 * tri
}

/// `label` ("Scan running…") followed by three dots that animate (opacity wave, ~1 s loop). `id` keeps the
/// animation state; theme colors via `theme(cx)`. Used by the gallery for the Loading / Scanning states.
pub fn busy_indicator(id: impl Into<ElementId>, label: &str, cx: &App) -> AnyElement {
    let t = theme(cx);
    let id: ElementId = id.into();
    let dots = (0..DOTS).map(|i| {
        let phase = i as f32 * PHASE;
        div()
            .flex_none()
            .w(px(6.))
            .h(px(6.))
            .rounded_full()
            .bg(t.accent)
            .with_animation(
                (id.clone(), format!("dot{i}")),
                Animation::new(LOOP).repeat().with_max_fps(30.),
                move |dot, delta| dot.opacity(dot_opacity(delta, phase)),
            )
    });
    div()
        .flex()
        .items_center()
        .gap_2()
        .text_color(t.text_dim)
        .child(label.to_owned())
        .child(div().flex().items_center().gap_1().children(dots))
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::dot_opacity;

    #[test]
    fn opacity_wave_stays_in_range_and_dots_are_out_of_phase() {
        for i in 0..=100 {
            let t = i as f32 / 100.0;
            for phase in [0.0, 0.2, 0.4] {
                let o = dot_opacity(t, phase);
                assert!((0.25..=1.0).contains(&o), "t={t} phase={phase} o={o}");
            }
        }
        assert!((dot_opacity(0.0, 0.0) - 0.25).abs() < 1e-6);
        assert!((dot_opacity(0.5, 0.0) - 1.0).abs() < 1e-6);
        assert!((dot_opacity(0.3, 0.0) - dot_opacity(0.3, 0.2)).abs() > 1e-3);
    }
}
