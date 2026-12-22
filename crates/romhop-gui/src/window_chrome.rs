//! In-app window chrome (spec §5.3, TASK-073): decorations, window controls on the stripe ends,
//! drag area, resize edges, corners.
//!
//! Linux draws all of it and asks the compositor to move and resize. Windows moves and resizes the
//! frame itself: the drag area and the controls only tell its hit test where they are.
use gpui::{
    App, ClickEvent, CursorStyle, Decorations, IntoElement, MouseButton, PathBuilder, Pixels, Point, ResizeEdge, Role,
    TitlebarOptions, Window, WindowBackgroundAppearance, WindowControlArea, WindowDecorations, WindowOptions, canvas,
    div, point, prelude::*, px,
};

use crate::theme::theme;
use crate::widgets::tooltip::tooltip;

const WINDOWS: bool = cfg!(windows);
/// Width of the resize strips, and the side of the corner squares.
const EDGE: f32 = 8.;
const CORNER: f32 = 16.;
const HIT: f32 = 24.;
const DISC: f32 = 20.;

/// The window's options with what client-side decorations need (request, transparency).
pub fn window_options(options: WindowOptions) -> WindowOptions {
    WindowOptions {
        window_decorations: Some(WindowDecorations::Client),
        window_background: WindowBackgroundAppearance::Transparent,
        // Windows: no native title bar.
        titlebar: Some(TitlebarOptions {
            appears_transparent: true,
            ..TitlebarOptions::default()
        }),
        ..options
    }
}

/// What of the chrome applies to the window right now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Chrome {
    /// The app draws the decorations.
    ours: bool,
    /// Maximized, fullscreen or tiled: square corners, no resizing.
    fixed: bool,
}

impl Chrome {
    fn new(decorations: Decorations, maximized: bool, fullscreen: bool, windows: bool) -> Self {
        // Windows has no decoration setting; `appears_transparent` already removed its title bar.
        let (ours, tiled) = match decorations {
            Decorations::Client { tiling } => (true, tiling.is_tiled()),
            Decorations::Server => (windows, false),
        };
        Self {
            ours,
            fixed: maximized || fullscreen || tiled,
        }
    }

    fn of(window: &Window) -> Self {
        Self::new(
            window.window_decorations(),
            window.is_maximized(),
            window.is_fullscreen(),
            WINDOWS,
        )
    }
}

/// Corner radius of the window background; 0 while maximized, tiled or with server decorations.
pub fn corner_radius(window: &Window, cx: &App) -> f32 {
    let chrome = Chrome::of(window);
    // Windows rounds the corners itself.
    if chrome.ours && !chrome.fixed && !WINDOWS {
        theme(cx).radius
    } else {
        0.
    }
}

/// Drag area of the header bar (move, double-click maximize, right-click window menu). Painted
/// above the bars and below the banner, so banner buttons stay clickable.
pub fn drag_area(window: &mut Window, cx: &mut App) -> impl IntoElement + use<> {
    if !Chrome::of(window).ours {
        return div().into_any_element();
    }
    let area = div()
        .id("window-drag")
        .absolute()
        .left(px(56.))
        .right(px(22.67))
        .top(px(12.))
        .h(px(40.));
    if WINDOWS {
        return area.window_control_area(WindowControlArea::Drag).into_any_element();
    }
    // The move starts with the first motion, not the press, so a double click still arrives.
    let pressed = window.use_keyed_state("window-drag-pressed", cx, |_, _| false);
    let (down, up, out) = (pressed.clone(), pressed.clone(), pressed.clone());
    area.on_mouse_down(MouseButton::Left, move |_, _, cx| down.update(cx, |p, _| *p = true))
        .on_mouse_up(MouseButton::Left, move |_, _, cx| up.update(cx, |p, _| *p = false))
        .on_mouse_up_out(MouseButton::Left, move |_, _, cx| out.update(cx, |p, _| *p = false))
        .on_mouse_move(move |_, window, cx| {
            if pressed.update(cx, |p, _| std::mem::take(p)) {
                window.start_window_move();
            }
        })
        .on_mouse_down(MouseButton::Right, |e, window, _| window.show_window_menu(e.position))
        .on_click(|e, window, _| {
            if e.click_count() == 2 {
                window.zoom_window();
            }
        })
        .into_any_element()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Control {
    Close,
    Maximize,
    Minimize,
}

impl Control {
    /// Center of the control on its stripe end: distance from the right and the top edge.
    fn center(self) -> (f32, f32) {
        match self {
            Self::Close => (22.67, 24.),
            Self::Maximize => (36., 48.),
            Self::Minimize => (49.33, 72.),
        }
    }

    /// The glyph as lines around its center; a line ending where it starts is a closed outline.
    fn glyph(self, maximized: bool) -> &'static [&'static [(f32, f32)]] {
        match self {
            Self::Close => &[&[(-3., -3.), (3., 3.)], &[(3., -3.), (-3., 3.)]],
            // Restore: the maximize and minimize chevrons joined into a diamond.
            Self::Maximize if maximized => &[&[(-3.125, 0.), (0., -3.125), (3.125, 0.), (0., 3.125), (-3.125, 0.)]],
            Self::Maximize => &[&[(-3.125, 1.56), (0., -1.56), (3.125, 1.56)]],
            Self::Minimize => &[&[(-3.125, -1.56), (0., 1.56), (3.125, -1.56)]],
        }
    }

    fn run(self, window: &mut Window) {
        match self {
            // The same path as the OS close button: hide to the tray, or quit without one.
            Self::Close => window.remove_window(),
            Self::Maximize => window.zoom_window(),
            Self::Minimize => window.minimize_window(),
        }
    }
}

/// One glyph on its stripe end. Hover and keyboard focus put a disc behind it.
fn control(control: Control, window: &mut Window, cx: &mut App) -> impl IntoElement + use<> {
    let t = theme(cx);
    let (id, label, stripe_text, area) = match control {
        Control::Close => ("window-close", "Close", t.on_olive, WindowControlArea::Close),
        Control::Maximize if window.is_maximized() => ("window-maximize", "Restore", t.ink, WindowControlArea::Max),
        Control::Maximize => ("window-maximize", "Maximize", t.ink, WindowControlArea::Max),
        Control::Minimize => ("window-minimize", "Minimize", t.ink, WindowControlArea::Min),
    };
    let focus = window
        .use_keyed_state(id, cx, |_, cx| cx.focus_handle())
        .read(cx)
        .clone()
        .tab_stop(true);
    let hovered = window.use_keyed_state((id, 1_usize), cx, |_, _| false);
    let focused = focus.is_focused(window) && window.last_input_was_keyboard();
    let active = focused || *hovered.read(cx);
    let color = if active { t.text } else { stripe_text };
    let lines = control.glyph(window.is_maximized());
    let glyph = canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let at = |(x, y): (f32, f32)| -> Point<Pixels> { bounds.center() + point(px(x), px(y)) };
            for line in lines {
                let mut path = PathBuilder::stroke(px(1.75));
                path.move_to(at(line[0]));
                let closed = line.first() == line.last();
                for p in &line[1..line.len() - usize::from(closed)] {
                    path.line_to(at(*p));
                }
                if closed {
                    // A real close joins the corner; two overlapping ends would leave a notch.
                    path.close();
                }
                if let Ok(path) = path.build() {
                    window.paint_path(path, color);
                }
            }
        },
    )
    .absolute()
    .size_full();
    let (right, top) = control.center();
    div()
        .id(id)
        .absolute()
        .right(px(right - HIT / 2.))
        .top(px(top - HIT / 2.))
        .size(px(HIT))
        .flex()
        .items_center()
        .justify_center()
        .occlude()
        .window_control_area(area)
        .track_focus(&focus)
        .role(Role::Button)
        .aria_label(label)
        .tooltip(tooltip(label))
        .on_hover(move |on, _, cx| {
            hovered.update(cx, |h, cx| {
                *h = *on;
                cx.notify();
            })
        })
        .on_click(move |e, window, _| {
            // Windows acts on a mouse click by itself; only Enter and Space are left to us.
            if !(WINDOWS && matches!(e, ClickEvent::Mouse(_))) {
                control.run(window);
            }
        })
        .children(active.then(|| {
            div()
                .size(px(DISC))
                .rounded_full()
                .bg(t.control_hover)
                .when(focused, |d| d.border_2().border_color(t.focus))
        }))
        .child(glyph)
}

/// An invisible strip or corner that resizes the window.
fn resize_handle(edge: ResizeEdge) -> impl IntoElement {
    let d = div().absolute().occlude();
    let (d, cursor) = match edge {
        ResizeEdge::Top => (
            d.top_0().left(px(CORNER)).right(px(CORNER)).h(px(EDGE)),
            CursorStyle::ResizeUpDown,
        ),
        ResizeEdge::Bottom => (
            d.bottom_0().left(px(CORNER)).right(px(CORNER)).h(px(EDGE)),
            CursorStyle::ResizeUpDown,
        ),
        ResizeEdge::Left => (
            d.left_0().top(px(CORNER)).bottom(px(CORNER)).w(px(EDGE)),
            CursorStyle::ResizeLeftRight,
        ),
        ResizeEdge::Right => (
            d.right_0().top(px(CORNER)).bottom(px(CORNER)).w(px(EDGE)),
            CursorStyle::ResizeLeftRight,
        ),
        ResizeEdge::TopLeft => (d.top_0().left_0().size(px(CORNER)), CursorStyle::ResizeUpLeftDownRight),
        ResizeEdge::BottomRight => (
            d.bottom_0().right_0().size(px(CORNER)),
            CursorStyle::ResizeUpLeftDownRight,
        ),
        ResizeEdge::TopRight => (d.top_0().right_0().size(px(CORNER)), CursorStyle::ResizeUpRightDownLeft),
        ResizeEdge::BottomLeft => (
            d.bottom_0().left_0().size(px(CORNER)),
            CursorStyle::ResizeUpRightDownLeft,
        ),
    };
    d.cursor(cursor)
        .on_mouse_down(MouseButton::Left, move |_, window, _| window.start_window_resize(edge))
}

/// Window controls and resize edges, in window coordinates. Painted last, above dialog and stripes,
/// so they work while a dialog is open. Its own tab group comes last in the Tab order.
pub fn controls(window: &mut Window, cx: &mut App) -> impl IntoElement + use<> {
    let chrome = Chrome::of(window);
    let root = div().absolute().inset_0().tab_group().tab_index(10);
    if !chrome.ours {
        return root;
    }
    let supported = window.window_controls();
    let shown = [
        (Control::Close, true),
        (Control::Maximize, supported.maximize),
        (Control::Minimize, supported.minimize),
    ];
    let edges = [
        ResizeEdge::Top,
        ResizeEdge::Bottom,
        ResizeEdge::Left,
        ResizeEdge::Right,
        ResizeEdge::TopLeft,
        ResizeEdge::TopRight,
        ResizeEdge::BottomLeft,
        ResizeEdge::BottomRight,
    ];
    // Windows resizes its own frame. Controls come after the edges, so they win where both are.
    root.children(
        edges
            .into_iter()
            .filter(|_| !chrome.fixed && !WINDOWS)
            .map(resize_handle),
    )
    .children(
        shown
            .into_iter()
            .filter(|(_, on)| *on)
            .map(|(c, _)| control(c, window, cx))
            .collect::<Vec<_>>(),
    )
}

#[cfg(test)]
mod tests {
    use gpui::Tiling;

    use super::*;

    #[test]
    fn a_maximized_window_shows_the_closed_diamond() {
        let normal = Control::Maximize.glyph(false);
        let restore = Control::Maximize.glyph(true);
        assert_ne!(normal, restore);
        assert_eq!(restore[0].first(), restore[0].last(), "closed outline");
        assert_eq!(Control::Close.glyph(true), Control::Close.glyph(false));
    }

    #[test]
    fn server_decorations_leave_only_the_stripes_except_on_windows() {
        assert!(!Chrome::new(Decorations::Server, false, false, false).ours);
        assert!(Chrome::new(Decorations::Server, false, false, true).ours);
    }

    #[test]
    fn maximized_fullscreen_and_tiled_windows_keep_their_shape() {
        let client = |tiling| Decorations::Client { tiling };
        let free = client(Tiling::default());
        assert!(!Chrome::new(free, false, false, false).fixed);
        assert!(Chrome::new(free, true, false, false).fixed);
        assert!(Chrome::new(free, false, true, false).fixed);
        let left = Tiling {
            left: true,
            ..Tiling::default()
        };
        assert!(Chrome::new(client(left), false, false, false).fixed);
    }
}
