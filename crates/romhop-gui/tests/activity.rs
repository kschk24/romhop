//! The Activity log: keyboard scrolling, and new rows that leave a scrolled view alone.
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use gpui::{Entity, Modifiers, MouseButton, ScrollDelta, ScrollEvent, TestAppContext, VisualTestContext, point, px};
use romhop_gui::Ui;
use romhop_gui::platform::NullPlatform;
use romhop_gui::shell::Shell;
use romhop_gui::theme::Theme;
use romhop_gui::widgets::focus;
use romhop_ui_model::events::ActivityEvent;
use romhop_ui_model::fakes::Fakes;
use romhop_ui_model::vm::layout::SIDE;
use romhop_ui_model::vm::toast::TOAST_TTL;
use romhop_ui_model::{ActivityKind, AppEvent, Route};

fn push(shell: &Entity<Shell>, cx: &mut VisualTestContext, n: usize) {
    cx.update(|window, cx| {
        shell.update(cx, |s, cx| {
            for i in 0..n {
                // Every third message is long, so rows differ in height.
                let message = "Synced a save file. ".repeat(if i % 3 == 0 { 12 } else { 1 });
                let ev = ActivityEvent {
                    kind: ActivityKind::SyncPush,
                    message,
                    timestamp: SystemTime::now(),
                };
                s.handle(AppEvent::Activity(ev), Some(window), cx);
            }
            s.route = Route::ActivityLog;
            cx.notify();
        });
    });
    cx.run_until_parked();
}

#[gpui::test]
fn keys_scroll_and_new_rows_leave_a_scrolled_view_alone(cx: &mut TestAppContext) {
    let (events, rx) = romhop_ui_model::channel();
    let ui = Ui {
        services: Fakes::new().services(),
        events,
        platform: Arc::new(NullPlatform),
    };
    cx.update(|cx| {
        cx.set_global(Theme::moss_dark());
        cx.set_global(ui.clone());
        focus::bind_keys(cx);
    });
    let (shell, cx) = cx.add_window_view(|_, cx| Shell::new(ui, rx, None, cx));
    cx.update(|window, _| window.activate_window());
    cx.executor().advance_clock(Duration::from_millis(200));
    cx.run_until_parked();
    push(&shell, cx, 500);
    let log = cx.read(|cx| shell.read(cx).activity_log.clone());
    let top = |cx: &mut VisualTestContext| cx.read(|cx| log.read(cx).scroll_top());

    push(&shell, cx, 1);
    assert_eq!(top(cx), (0, 0.), "at the top the newest row stays in view");

    cx.update(|window, cx| log.update(cx, |l, cx| l.focus_list(window, cx)));
    cx.simulate_keystrokes("down");
    cx.run_until_parked();
    assert_ne!(top(cx), (0, 0.));
    cx.simulate_keystrokes("pagedown");
    cx.run_until_parked();
    let paged = top(cx);
    assert!(paged.0 > 3, "{paged:?}");

    push(&shell, cx, 2);
    assert_eq!(top(cx), (paged.0 + 2, paged.1), "the same row stays on top");

    cx.simulate_keystrokes("end");
    cx.run_until_parked();
    let end = top(cx);
    assert!(end.0 > 400, "{end:?}");
    cx.simulate_keystrokes("up");
    cx.run_until_parked();
    assert_ne!(top(cx), end, "Up moves away from the end at once");
    cx.simulate_keystrokes("home");
    cx.run_until_parked();
    assert_eq!(top(cx), (0, 0.));

    let width = cx.update(|window, _| f32::from(window.viewport_size().width));
    cx.simulate_event(ScrollEvent {
        position: point(px(300.), px(300.)),
        delta: ScrollDelta::Pixels(point(px(0.), px(-200.))),
        ..Default::default()
    });
    cx.run_until_parked();
    assert_ne!(top(cx), (0, 0.), "the wheel scrolls");
    cx.simulate_keystrokes("home");
    cx.run_until_parked();

    // Info toasts lie over the top of the scrollbar; they expire by the app's clock.
    cx.executor().advance_clock(TOAST_TTL);
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    // The thumb sits at the right edge of the panel, just below the header.
    let x = px(width - SIDE - 17.);
    let none = Modifiers::none();
    cx.simulate_mouse_down(point(x, px(165.)), MouseButton::Left, none);
    cx.simulate_mouse_move(point(x, px(500.)), MouseButton::Left, none);
    cx.simulate_mouse_up(point(x, px(500.)), MouseButton::Left, none);
    cx.run_until_parked();
    assert!(top(cx).0 > 100, "dragging the thumb scrolls far: {:?}", top(cx));
}
