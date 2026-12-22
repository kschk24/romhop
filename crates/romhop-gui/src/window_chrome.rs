//! In-app window chrome (spec §5.3, TASK-073): decorations, window controls on the stripe ends,
//! drag area, resize edges, corners. The shell and `lib.rs` already call these four.
use gpui::{App, IntoElement, Window, WindowOptions, div};

/// The window's options with what client-side decorations need (request, transparency).
pub fn window_options(options: WindowOptions) -> WindowOptions {
    options
}

/// Corner radius of the window background; 0 while maximized, tiled or with server decorations.
pub fn corner_radius(_window: &Window, _cx: &App) -> f32 {
    0.
}

/// Drag area of the header bar (move, double-click maximize, right-click window menu). Painted
/// above the bars and below the banner, so banner buttons stay clickable.
pub fn drag_area(_window: &mut Window, _cx: &mut App) -> impl IntoElement + use<> {
    div()
}

/// Window controls and resize edges, in window coordinates. Painted last, above dialog and stripes,
/// so they work while a dialog is open. Its own tab group comes last in the Tab order. Close goes
/// through the same path as the OS close button (`window.remove_window()`).
pub fn controls(_window: &mut Window, _cx: &mut App) -> impl IntoElement + use<> {
    div()
}
