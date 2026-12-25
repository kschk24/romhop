//! A start while RomM does not answer: one toast, however many parts of the app notice.
use std::sync::Arc;
use std::time::Duration;

use gpui::{Entity, TestAppContext, VisualContext as _, VisualTestContext};
use romhop_gui::Ui;
use romhop_gui::platform::NullPlatform;
use romhop_gui::shell::{ActiveDialog, Shell};
use romhop_gui::theme::Theme;
use romhop_ui_model::AppEvent;
use romhop_ui_model::fakes::{Fakes, sample_roms};

fn settle(cx: &mut VisualTestContext) {
    // Each event round drains on a timer.
    for _ in 0..10 {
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
    });
    let (shell, cx) = cx.add_window_view(|_, cx| Shell::new(ui, rx, None, cx));
    settle(cx);
    (shell, cx)
}

fn error_toasts(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Vec<String> {
    cx.read(|cx| {
        let toasts = &shell.read(cx).toasts.read(cx).vm;
        let live = toasts.toasts(cx.background_executor().now());
        live.into_iter().filter(|t| t.is_error()).map(|t| t.message).collect()
    })
}

fn unreachable_romm() -> Fakes {
    let fakes = Fakes::new();
    // The fake sync blocks its thread until cancelled.
    fakes.settings.settings.lock().unwrap().sync_enabled = false;
    *fakes.settings.ping_ok.lock().unwrap() = false;
    *fakes.library.fail.lock().unwrap() = Some("Could not reach RomM.".into());
    fakes
}

#[gpui::test]
fn a_start_without_romm_shows_one_toast_and_no_wizard(cx: &mut TestAppContext) {
    let fakes = unreachable_romm();
    let (shell, cx) = open(cx, &fakes);
    let toasts = error_toasts(&shell, cx);
    assert_eq!(toasts.len(), 1, "{toasts:?}");
    cx.read(|cx| assert!(!matches!(shell.read(cx).dialog, Some(ActiveDialog::Wizard(_)))));

    // The same outage noticed again, then a new one after RomM was back.
    let gallery = cx.read(|cx| shell.read(cx).gallery.clone());
    cx.update(|_, cx| gallery.update(cx, |g, cx| g.reload(cx)));
    settle(cx);
    assert_eq!(error_toasts(&shell, cx).len(), 1);

    *fakes.settings.ping_ok.lock().unwrap() = true;
    cx.update_window_entity(&shell, |shell, window, cx| {
        shell.handle(AppEvent::ConnectionCheckRequested, Some(window), cx)
    });
    settle(cx);
    *fakes.settings.ping_ok.lock().unwrap() = false;
    cx.update(|_, cx| gallery.update(cx, |g, cx| g.reload(cx)));
    settle(cx);
    assert_eq!(error_toasts(&shell, cx).len(), 2);
}

#[gpui::test]
fn a_cached_library_shows_one_toast_too(cx: &mut TestAppContext) {
    let fakes = unreachable_romm();
    *fakes.library.cached.lock().unwrap() = Some(sample_roms());
    let (shell, cx) = open(cx, &fakes);
    let toasts = error_toasts(&shell, cx);
    assert_eq!(toasts.len(), 1, "{toasts:?}");
}
