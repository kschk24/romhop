//! The stripe frame (spec §5.1): bars, stripes, frog and wordmark. Geometry comes from
//! docs/design/ui-template-v2.svg, as in docs/design/screens/kit.py; the left side stretches with
//! the window height, the top right follows the width, corners and caps keep their size.
use gpui::{
    App, FillOptions, FillRule, IntoElement, LineCap, LineJoin, PathBuilder, PathStyle, Pixels, Point, Rgba,
    StrokeOptions, Styled as _, Window, canvas, point, px,
};
use romhop_ui_model::vm::layout::arm_scale;
use romhop_ui_model::vm::svg_path::{P, Seg, parse};

use crate::theme::Theme;

const FROG: &str = include_str!("../assets/frame/frog.path");
const WORDMARK: &str = include_str!("../assets/frame/wordmark.path");
/// Height the template is drawn at; points below `STRETCHED` are bar ends that follow the window.
const TEMPLATE_H: f32 = 800.;
const STRETCHED: f32 = 700.;
/// Stripe width: a third of the header height.
const BAND: f32 = 40. / 3.;

/// How a shape is put on screen.
enum Paint {
    Fill,
    /// A band of [`BAND`] width with round caps.
    Band,
    /// 1 px line under a band edge; hides anti-aliasing hairlines.
    Seam,
}

struct Shape {
    segs: Vec<Seg>,
    paint: Paint,
    color: Rgba,
}

/// Everything painted above the rest of the window, for a `w` x `h` window.
fn shapes(t: &Theme, w: f32, h: f32) -> Vec<Shape> {
    let shape = |d: &str, paint, color| Shape {
        segs: parse(d),
        paint,
        color,
    };
    let (o_y, y_y, r_y) = (h - 18.6667, h - 42.6667, h - 66.6667);
    let k = arm_scale(w);
    let (olive_arm, yellow_arm, orange_arm) = (239. * k, 172.83 * k, 106.67 * k);
    let mut out = vec![
        // Behind the frog's head.
        shape(
            "M167.34 24.74a20.29 20.29 0 1 1 -40.58 0a20.29 20.29 0 1 1 40.58 0z",
            Paint::Fill,
            t.yellow,
        ),
        // Left side and top left.
        shape(
            &format!("M49.3333 {r_y}V52c0 -3.6819 2.9848 -6.6667 6.6667 -6.6667h262.6455"),
            Paint::Band,
            t.orange,
        ),
        shape(
            &format!("M42.6667 {r_y}V52C42.6667 44.6362 48.6362 38.6667 56 38.6667H214"),
            Paint::Seam,
            t.orange,
        ),
        shape(
            &format!(
                "M215.35 25.3333H56C41.2724 25.3333 29.3333 37.2724 29.3333 52V{y_y}a6.6667 6.6667 0 0 0 13.3333 0\
                 V52C42.6667 44.6362 48.6362 38.6667 56 38.6667H213.24Z"
            ),
            Paint::Fill,
            t.yellow,
        ),
        shape(WORDMARK, Paint::Fill, t.accent),
        shape(
            &format!("M29.3333 {y_y}V52C29.3333 37.2724 41.2724 25.3333 56 25.3333H130"),
            Paint::Seam,
            t.yellow,
        ),
    ];
    // The frog is one path with the olive band; only that band's lower end moves with the height.
    let mut frog = shape(FROG, Paint::Fill, t.olive);
    frog.segs = frog
        .segs
        .into_iter()
        .map(|s| s.map(|(x, y)| if y > STRETCHED { (x, y + h - TEMPLATE_H) } else { (x, y) }))
        .collect();
    out.push(frog);
    // Right side and bottom: the left arms turned by 180 degrees.
    let turned = |d: String, paint, color| {
        let mut s = shape(&d, paint, color);
        s.segs = s.segs.into_iter().map(|s| s.map(|(x, y)| (w - x, h - y))).collect();
        s
    };
    out.extend([
        turned(
            format!("M22.6667 {o_y}V52C22.6667 33.5905 37.5905 18.6667 56 18.6667h{olive_arm}"),
            Paint::Band,
            t.olive,
        ),
        turned(
            format!("M29.3333 {y_y}V52C29.3333 37.2724 41.2724 25.3333 56 25.3333h{yellow_arm}"),
            Paint::Seam,
            t.olive,
        ),
        turned(
            format!("M36 {y_y}V52C36 40.9543 44.9543 32 56 32h{yellow_arm}"),
            Paint::Band,
            t.yellow,
        ),
        turned(
            format!("M42.6667 {r_y}V52C42.6667 44.6362 48.6362 38.6667 56 38.6667h{orange_arm}"),
            Paint::Seam,
            t.yellow,
        ),
        turned(
            format!("M49.3333 {r_y}V52c0 -3.6819 2.9848 -6.6667 6.6667 -6.6667h{orange_arm}"),
            Paint::Band,
            t.orange,
        ),
    ]);
    out
}

fn paint(shape: &Shape, origin: Point<Pixels>, window: &mut Window) {
    let stroke = |width, cap| {
        PathBuilder::default().with_style(PathStyle::Stroke(StrokeOptions {
            line_width: width,
            line_cap: cap,
            line_join: LineJoin::Round,
            ..StrokeOptions::default()
        }))
    };
    let mut path = match shape.paint {
        Paint::Fill => PathBuilder::default().with_style(PathStyle::Fill(FillOptions {
            fill_rule: FillRule::NonZero,
        })),
        Paint::Band => stroke(BAND, LineCap::Round),
        Paint::Seam => stroke(1., LineCap::Butt),
    };
    let at = |p: P| point(origin.x + px(p.0), origin.y + px(p.1));
    for seg in &shape.segs {
        match *seg {
            Seg::Move(p) => path.move_to(at(p)),
            Seg::Line(p) => path.line_to(at(p)),
            Seg::Quad { ctrl, to } => path.curve_to(at(to), at(ctrl)),
            Seg::Cubic { c1, c2, to } => path.cubic_bezier_to(at(to), at(c1), at(c2)),
            Seg::Arc {
                radii,
                rotation,
                large,
                sweep,
                to,
            } => path.arc_to(point(px(radii.0), px(radii.1)), px(rotation), large, sweep, at(to)),
            Seg::Close => path.close(),
        }
    }
    if let Ok(path) = path.build() {
        window.paint_path(path, shape.color);
    }
}

/// The stripes, frog and wordmark. Paint it last, above the dialog backdrop: it has no hitbox, so
/// everything below stays usable.
pub fn stripes(t: &Theme) -> impl IntoElement {
    let t = *t;
    canvas(
        |_, _, _| (),
        move |bounds, (), window: &mut Window, _: &mut App| {
            let (w, h) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
            for shape in shapes(&t, w, h) {
                paint(&shape, bounds.origin, window);
            }
        },
    )
    .absolute()
    .inset_0()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Parsing the whole frog and wordmark: nothing may be cut off by an unsupported command.
    #[test]
    fn template_paths_parse_completely_and_stretch_with_the_window() {
        let t = Theme::moss_dark();
        let lowest = |h: f32| {
            let mut all = shapes(&t, 1280., h);
            let frog = all.remove(6);
            assert!(frog.segs.len() > 500, "frog: {}", frog.segs.len());
            assert_eq!(frog.segs.last(), Some(&Seg::Close));
            frog.segs
                .iter()
                .filter_map(|s| match s {
                    Seg::Line((_, y)) | Seg::Move((_, y)) => Some(*y),
                    Seg::Arc { to, .. } | Seg::Cubic { to, .. } => Some(to.1),
                    _ => None,
                })
                .fold(0., f32::max)
        };
        assert_eq!(lowest(800.), 788.);
        assert_eq!(lowest(600.), 588.);
        assert!(shapes(&t, 1280., 800.)[4].segs.len() > 50, "wordmark");
        assert_eq!(shapes(&t, 1280., 800.)[4].segs.last(), Some(&Seg::Close));
    }
}
