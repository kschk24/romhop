//! Keyboard focus: the Tab / Shift+Tab actions and the focus ring every control shares (spec §4.1).
use gpui::{App, BoxShadow, Global, Hsla, KeyBinding, Rgba, Window, actions, point, px};

use crate::theme::Theme;

actions!(focus, [FocusNext, FocusPrev]);

/// Marker: bindings registered once per app.
struct KeysBound;
impl Global for KeysBound {}

/// Bind Tab / Shift+Tab everywhere and move focus along the tab stops. A view that traps focus (the
/// dialog host) handles the actions itself; this is the fallback for everything else. Idempotent.
pub fn bind_keys(cx: &mut App) {
    if cx.has_global::<KeysBound>() {
        return;
    }
    cx.set_global(KeysBound);
    cx.bind_keys([
        KeyBinding::new("tab", FocusNext, None),
        KeyBinding::new("shift-tab", FocusPrev, None),
    ]);
    cx.on_action(|_: &FocusNext, cx| move_focus(cx, |w, cx| w.focus_next(cx)));
    cx.on_action(|_: &FocusPrev, cx| move_focus(cx, |w, cx| w.focus_prev(cx)));
}

/// Deferred: an app-level action handler runs while its window is already borrowed.
fn move_focus(cx: &mut App, step: fn(&mut Window, &mut App)) {
    cx.defer(move |cx| {
        if let Some(window) = cx.active_window() {
            window.update(cx, |_, window, cx| step(window, cx)).ok();
        }
    });
}

/// Ring around a focused control: 2 px in the color behind it, then 2 px in `focus`. Painted beneath
/// the control, so the control needs an opaque fill. A clipping parent needs 4 px of padding.
pub fn ring(t: &Theme, surface: Rgba) -> Vec<BoxShadow> {
    let spread = |color: Hsla, by: f32| BoxShadow {
        color,
        offset: point(px(0.), px(0.)),
        blur_radius: px(0.),
        spread_radius: px(by),
        inset: false,
    };
    vec![spread(t.focus.into(), 4.), spread(surface.into(), 2.)]
}
