//! The grid with the keyboard: one tab stop, movement, selection, details, scrolling into view.
use std::sync::Arc;
use std::time::Duration;

use gpui::{Entity, TestAppContext, VisualTestContext};
use romhop_gui::Ui;
use romhop_gui::platform::NullPlatform;
use romhop_gui::shell::Shell;
use romhop_gui::theme::Theme;
use romhop_gui::widgets::focus;
use romhop_ui_model::fakes::{FakeLibrary, Fakes, sample_roms};

fn roms(n: i64) -> Vec<romhop_ui_model::Rom> {
    let base = sample_roms().remove(0);
    (1..=n)
        .map(|id| {
            let mut r = base.clone();
            r.id = id;
            r.name = format!("Game {id:03}");
            r
        })
        .collect()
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
    // The shell drains its events on a timer.
    for _ in 0..3 {
        cx.executor().advance_clock(Duration::from_millis(100));
        cx.run_until_parked();
    }
    (shell, cx)
}

#[gpui::test]
fn keys_move_select_and_scroll(cx: &mut TestAppContext) {
    let mut fakes = Fakes::new();
    fakes.library = Arc::new(FakeLibrary::with_roms(roms(200)));
    let (shell, cx) = open(cx, &fakes);
    let gallery = cx.read(|cx| shell.read(cx).gallery.clone());
    cx.update(|window, cx| gallery.update(cx, |g, cx| g.focus_grid(window, cx)));

    cx.simulate_keystrokes("space right shift-space");
    let selected = |cx: &mut VisualTestContext| cx.read(|cx| gallery.read(cx).selected_ids());
    assert_eq!(selected(cx), [1, 2]);

    cx.simulate_keystrokes("end");
    cx.run_until_parked();
    assert_eq!(cx.read(|cx| gallery.read(cx).cursor_game()), Some(200));
    assert!(
        cx.read(|cx| gallery.read(cx).scrolled()) > 0.,
        "the last row is in view"
    );
    cx.simulate_keystrokes("home");
    cx.run_until_parked();
    assert_eq!(cx.read(|cx| gallery.read(cx).scrolled()), 0.);
}

#[gpui::test]
fn the_cached_library_stays_when_the_server_cannot_be_reached(cx: &mut TestAppContext) {
    let mut fakes = Fakes::new();
    let library = FakeLibrary::default();
    *library.cached.lock().unwrap() = Some(roms(3));
    *library.fail.lock().unwrap() = Some("offline".into());
    fakes.library = Arc::new(library);
    let (shell, cx) = open(cx, &fakes);
    let gallery = cx.read(|cx| shell.read(cx).gallery.clone());
    cx.update(|window, cx| gallery.update(cx, |g, cx| g.focus_grid(window, cx)));

    cx.simulate_keystrokes("space");
    cx.read(|cx| assert_eq!(gallery.read(cx).selected_ids(), [1]));
}
