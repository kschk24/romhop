//! Speed history as a line over a fill (spec §4.1). It is not animated: it changes when the samples do
//! (spec §4.5). The points come from `vm::downloads::graph_points`.
use std::sync::Arc;

use gpui::{
    App, IntoElement, LineCap, LineJoin, PathBuilder, PathStyle, Rgba, Role, SharedString, StrokeOptions, Window,
    canvas, div, point, prelude::*, px,
};
use romhop_ui_model::vm::downloads::graph_points;

use crate::theme::theme;

const LINE: f32 = 1.5;
const FILL_ALPHA: f32 = 0.15;

/// Fills its parent's width. Zero is at the bottom; `peak` leaves room for half the line below the top.
pub fn speed_graph(samples: Arc<[u64]>, peak: u64, label: impl Into<SharedString>, cx: &App) -> impl IntoElement {
    let accent = theme(cx).accent;
    let curve = canvas(
        |_, _, _| (),
        move |bounds, (), window: &mut Window, _: &mut App| {
            let (w, h) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
            let at = |x: f32, y: f32| point(bounds.origin.x + px(x), bounds.origin.y + px(y));
            let points: Vec<_> = graph_points(&samples, peak, w, h - LINE / 2.)
                .into_iter()
                .map(|(x, y)| at(x, y + LINE / 2.))
                .collect();
            let (Some(first), Some(last)) = (points.first(), points.last()) else {
                return;
            };
            let mut fill = PathBuilder::fill();
            fill.move_to(point(first.x, at(0., h).y));
            let mut line = PathBuilder::default().with_style(PathStyle::Stroke(StrokeOptions {
                line_width: LINE,
                line_cap: LineCap::Round,
                // Miters would reach above the peak at a spike.
                line_join: LineJoin::Round,
                ..StrokeOptions::default()
            }));
            line.move_to(*first);
            for p in &points {
                fill.line_to(*p);
                line.line_to(*p);
            }
            fill.line_to(point(last.x, at(0., h).y));
            fill.close();
            if let Ok(path) = fill.build() {
                window.paint_path(
                    path,
                    Rgba {
                        a: FILL_ALPHA,
                        ..accent
                    },
                );
            }
            if let Ok(path) = line.build() {
                window.paint_path(path, accent);
            }
        },
    )
    .size_full();
    div()
        .id("speed-graph")
        .size_full()
        .role(Role::Image)
        .aria_label(label.into())
        .child(curve)
}
