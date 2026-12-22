//! Icons and status glyphs drawn as paths, so no symbol depends on the installed fonts.
//! Coordinates are relative to the centre of the box, as in docs/design/screens/kit.py.
use gpui::{App, Bounds, IntoElement, PathBuilder, Pixels, Rgba, Styled as _, Window, canvas, point, px};

use crate::theme::Theme;

/// Line icons in a 16 px box.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    Down,
    Close,
    Check,
    Search,
    Info,
    Alert,
    Update,
    /// Six dots: the row can be dragged.
    Grip,
    ToTop,
    /// A triangle: start this one now.
    Play,
    List,
}

/// Status of something that can be off, working, fine or broken. Four shapes: color only backs it up.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Off,
    Busy,
    Ok,
    Error,
}

/// One drawing step, relative to the centre.
enum Op {
    Move(f32, f32),
    Line(f32, f32),
    /// Clockwise (screen coordinates) arc with radius `r` to `(x, y)`.
    Arc(f32, f32, f32),
    Close,
}

fn circle(r: f32) -> Vec<Op> {
    vec![Op::Move(r, 0.), Op::Arc(r, -r, 0.), Op::Arc(r, r, 0.), Op::Close]
}

fn ops(icon: Icon) -> Vec<Op> {
    use Op::{Close, Line, Move};
    match icon {
        Icon::Down => vec![Move(-4., -2.), Line(0., 2.), Line(4., -2.)],
        Icon::Close => vec![Move(-4., -4.), Line(4., 4.), Move(4., -4.), Line(-4., 4.)],
        Icon::Check => vec![Move(-4.5, 0.), Line(-1.5, 3.5), Line(4.5, -3.5)],
        Icon::Search => {
            let mut o = vec![Move(1.5, 1.5), Line(5.5, 5.5)];
            // Lens of radius 4.5 centred at (-1.5, -1.5).
            o.extend([Move(3., -1.5), Op::Arc(4.5, -6., -1.5), Op::Arc(4.5, 3., -1.5), Close]);
            o
        }
        Icon::Info => {
            let mut o = circle(6.5);
            o.extend([Move(0., 0.), Line(0., 3.), Move(0., -3.), Line(0., -2.8)]);
            o
        }
        Icon::Alert => vec![
            Move(0., -6.),
            Line(6.5, 5.5),
            Line(-6.5, 5.5),
            Close,
            Move(0., -1.5),
            Line(0., 1.5),
            Move(0., 3.4),
            Line(0., 3.6),
        ],
        Icon::Update => vec![
            Move(0., -6.),
            Line(0., 2.),
            Move(-3.5, -1.5),
            Line(0., 2.),
            Line(3.5, -1.5),
            Move(-5.5, 5.5),
            Line(5.5, 5.5),
        ],
        // Dots are short strokes: square at the stroke width they are drawn with.
        Icon::Grip => [-2.5, 2.5]
            .into_iter()
            .flat_map(|x| [-5., 0., 5.].map(|y| [Move(x - 1.3, y), Line(x + 1.3, y)]))
            .flatten()
            .collect(),
        Icon::ToTop => vec![
            Move(-5., -5.5),
            Line(5., -5.5),
            Move(0., 6.),
            Line(0., -2.),
            Move(-3.5, 1.5),
            Line(0., -2.),
            Line(3.5, 1.5),
        ],
        Icon::Play => vec![Move(-3.5, -5.5), Line(5.5, 0.), Line(-3.5, 5.5), Close],
        Icon::List => [-4., 0., 4.]
            .into_iter()
            .flat_map(|y| [Move(-6.75, y), Line(-5.25, y), Move(-2., y), Line(6., y)])
            .collect(),
    }
}

fn paint(window: &mut Window, bounds: Bounds<Pixels>, ops: &[Op], mut path: PathBuilder, color: Rgba) {
    let c = bounds.center();
    let at = |x: f32, y: f32| point(c.x + px(x), c.y + px(y));
    for op in ops {
        match *op {
            Op::Move(x, y) => path.move_to(at(x, y)),
            Op::Line(x, y) => path.line_to(at(x, y)),
            Op::Arc(r, x, y) => path.arc_to(point(px(r), px(r)), px(0.), false, true, at(x, y)),
            Op::Close => path.close(),
        }
    }
    if let Ok(path) = path.build() {
        window.paint_path(path, color);
    }
}

fn sized(size: f32, draw: impl FnOnce(Bounds<Pixels>, &mut Window) + 'static) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, (), window, _: &mut App| draw(bounds, window),
    )
    .flex_none()
    .w(px(size))
    .h(px(size))
}

/// A 16 px icon, stroked 1.5 px.
pub fn icon(icon: Icon, color: Rgba) -> impl IntoElement {
    icon_stroked(icon, color, 1.5)
}

pub fn icon_stroked(icon: Icon, color: Rgba, width: f32) -> impl IntoElement {
    sized(16., move |bounds, window| {
        paint(window, bounds, &ops(icon), PathBuilder::stroke(px(width)), color);
    })
}

/// The 12 px status glyph: ring (off), half-filled circle (busy), disc (ok), triangle (error).
pub fn status(status: Status, t: &Theme) -> impl IntoElement {
    let t = *t;
    sized(12., move |bounds, window| {
        let stroke = || PathBuilder::stroke(px(1.5));
        match status {
            Status::Off => paint(window, bounds, &circle(4.5), stroke(), t.text_dim),
            Status::Busy => {
                paint(window, bounds, &circle(4.5), stroke(), t.warn);
                let half = [Op::Move(0., -4.5), Op::Arc(4.5, 0., 4.5), Op::Close];
                paint(window, bounds, &half, PathBuilder::fill(), t.warn);
            }
            Status::Ok => {
                paint(window, bounds, &circle(4.5), PathBuilder::fill(), t.ok);
                paint(window, bounds, &circle(4.5), stroke(), t.ok);
            }
            Status::Error => {
                let tri = [Op::Move(0., -5.5), Op::Line(5.5, 4.5), Op::Line(-5.5, 4.5), Op::Close];
                paint(window, bounds, &tri, stroke(), t.error);
                let mark = [
                    Op::Move(0., -1.5),
                    Op::Line(0., 1.),
                    Op::Move(0., 2.6),
                    Op::Line(0., 2.8),
                ];
                paint(window, bounds, &mark, stroke(), t.error);
            }
        }
    })
}
