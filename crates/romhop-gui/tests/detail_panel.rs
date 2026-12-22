//! The detail panel with the keyboard: Escape closes it, "Try again" reloads.
use std::sync::Arc;
use std::time::Duration;

use gpui::{Entity, TestAppContext, VisualTestContext};
use romhop_gui::Ui;
use romhop_gui::platform::NullPlatform;
use romhop_gui::shell::Shell;
use romhop_gui::theme::Theme;
use romhop_gui::widgets::focus;
use romhop_ui_model::AppEvent;
use romhop_ui_model::fakes::{Fakes, sample_roms};
use romhop_ui_model::vm::detail::TextBlock;

fn settle(cx: &mut VisualTestContext) {
    // The shell drains its events on a timer.
    for _ in 0..3 {
        cx.executor().advance_clock(Duration::from_millis(100));
        cx.run_until_parked();
    }
}

fn open<'a>(cx: &'a mut TestAppContext, fakes: &Fakes) -> (Entity<Shell>, &'a mut VisualTestContext) {
    let (events, rx) = romhop_ui_model::channel();
    let ui = Ui {
        services: fakes.services(),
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
    settle(cx);
    (shell, cx)
}

fn focus_game(shell: &Entity<Shell>, cx: &mut VisualTestContext) {
    let rom = sample_roms().remove(0);
    cx.update(|window, cx| {
        shell.update(cx, |s, cx| s.handle(AppEvent::RomFocused(rom), Some(window), cx));
    });
    settle(cx);
}

#[gpui::test]
fn escape_closes_only_with_the_focus_inside(cx: &mut TestAppContext) {
    let fakes = Fakes::new();
    let (shell, cx) = open(cx, &fakes);
    let detail = cx.read(|cx| shell.read(cx).detail.clone());
    let gallery = cx.read(|cx| shell.read(cx).gallery.clone());
    focus_game(&shell, cx);

    cx.update(|window, cx| gallery.update(cx, |g, cx| g.focus_grid(window, cx)));
    cx.simulate_keystrokes("escape");
    assert!(cx.read(|cx| detail.read(cx).is_open()), "the grid has the focus");

    cx.update(|window, cx| detail.update(cx, |d, cx| d.focus_panel(window, cx)));
    cx.simulate_keystrokes("escape");
    settle(cx);
    assert!(!cx.read(|cx| detail.read(cx).is_open()));
    let grid = cx.read(|cx| gallery.read(cx).grid_focus());
    cx.update(|window, _| assert!(grid.is_focused(window), "the focus goes back to the grid"));
}

#[gpui::test]
fn try_again_reloads_the_details(cx: &mut TestAppContext) {
    let fakes = Fakes::new();
    let (shell, cx) = open(cx, &fakes);
    let detail = cx.read(|cx| shell.read(cx).detail.clone());
    *fakes.library.fail.lock().unwrap() = Some("offline".into());
    focus_game(&shell, cx);
    assert_eq!(cx.read(|cx| detail.read(cx).text_block()), TextBlock::Failed);

    *fakes.library.fail.lock().unwrap() = None;
    cx.update(|window, cx| detail.update(cx, |d, cx| d.retry(window, cx)));
    settle(cx);
    assert!(matches!(
        cx.read(|cx| detail.read(cx).text_block()),
        TextBlock::Summary(_)
    ));
}
