//! "What's new" in the shell: opens once the window is shown, scrolls and closes by keyboard.
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

use gpui::{KeyDownEvent, KeyUpEvent, Keystroke, TestAppContext, VisualTestContext};
use romhop_gui::Ui;
use romhop_gui::platform::NullPlatform;
use romhop_gui::shell::{ActiveDialog, Shell};
use romhop_gui::theme::Theme;
use romhop_gui::widgets::focus;
use romhop_ui_model::AppEvent;
use romhop_ui_model::fakes::Fakes;

fn settle(cx: &mut VisualTestContext) {
    // Events drain on a timer.
    cx.executor().advance_clock(Duration::from_millis(100));
    cx.run_until_parked();
}

fn press(cx: &mut VisualTestContext, key: &'static str) {
    let keystroke = Keystroke::parse(key).unwrap();
    cx.simulate_event(KeyDownEvent {
        keystroke: keystroke.clone(),
        is_held: false,
        prefer_character_input: false,
    });
    cx.simulate_event(KeyUpEvent { keystroke });
    settle(cx);
}

#[gpui::test]
fn opens_when_the_window_is_shown_and_works_by_keyboard(cx: &mut TestAppContext) {
    let fakes = Fakes::new();
    fakes.settings.whats_new.store(true, Ordering::SeqCst);
    let (events, rx) = romhop_ui_model::channel();
    let ui = Ui {
        services: fakes.services(),
        events: events.clone(),
        platform: Arc::new(NullPlatform),
    };
    cx.update(|cx| {
        cx.set_global(Theme::moss_dark());
        cx.set_global(ui.clone());
        focus::bind_keys(cx);
    });
    let (shell, cx) = cx.add_window_view(|_, cx| Shell::new(ui, rx, None, cx));
    cx.update(|window, _| window.activate_window());
    let open = |cx: &mut VisualTestContext| {
        cx.read(|cx| match &shell.read(cx).dialog {
            Some(ActiveDialog::WhatsNew(d)) => Some(d.clone()),
            _ => None,
        })
    };

    events.emit(AppEvent::WindowVisible(false));
    settle(cx);
    assert!(open(cx).is_none(), "not while hidden in the tray");

    events.emit(AppEvent::WindowVisible(true));
    settle(cx);
    let dialog = open(cx).expect("opens with the window");
    assert!(!fakes.settings.whats_new.load(Ordering::SeqCst), "marked as seen");

    press(cx, "pagedown");
    let page = cx.read(|cx| dialog.read(cx).scrolled());
    assert!(page > 0., "keys scroll the text");
    press(cx, "home");
    assert_eq!(cx.read(|cx| dialog.read(cx).scrolled()), 0.);

    press(cx, "escape");
    assert!(open(cx).is_none());
    events.emit(AppEvent::WindowVisible(true));
    settle(cx);
    assert!(open(cx).is_none(), "only once");
}
