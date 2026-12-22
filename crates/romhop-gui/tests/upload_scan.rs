//! The upload and scan result dialogs in the shell: list keys, closing and reopening a running
//! upload, stopping it.
use std::sync::Arc;

use gpui::{Entity, KeyDownEvent, KeyUpEvent, Keystroke, TestAppContext, VisualContext as _, VisualTestContext};
use romhop_gui::Ui;
use romhop_gui::platform::NullPlatform;
use romhop_gui::shell::{ActiveDialog, Shell};
use romhop_gui::theme::Theme;
use romhop_gui::widgets::focus;
use romhop_ui_model::fakes::Fakes;
use romhop_ui_model::{AppEvent, DialogRequest};

fn press(cx: &mut VisualTestContext, key: &'static str) {
    let keystroke = Keystroke::parse(key).unwrap();
    cx.simulate_event(KeyDownEvent {
        keystroke: keystroke.clone(),
        is_held: false,
        prefer_character_input: false,
    });
    cx.simulate_event(KeyUpEvent { keystroke });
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
    cx.run_until_parked();
    (shell, cx)
}

#[gpui::test]
fn the_list_is_one_tab_stop_and_the_upload_survives_closing(cx: &mut TestAppContext) {
    let fakes = Fakes::new();
    let (shell, cx) = open(cx, &fakes);
    let request = |cx: &mut VisualTestContext, event: AppEvent| {
        cx.update_window_entity(&shell, |shell, window, cx| shell.handle(event, Some(window), cx));
        cx.run_until_parked();
    };
    request(cx, AppEvent::OpenDialog(DialogRequest::Upload));

    // Dropdown, "Select all", then the list ("Clear" is disabled).
    press(cx, "tab");
    press(cx, "tab");
    press(cx, "space");
    press(cx, "down");
    press(cx, "shift-space");
    // The footer is two stops further: Close, then "Upload 2 games".
    press(cx, "tab");
    press(cx, "tab");
    press(cx, "enter");
    let dialog = |cx: &mut VisualTestContext| {
        cx.read(|cx| match &shell.read(cx).dialog {
            Some(ActiveDialog::Upload(d)) => Some(d.clone()),
            _ => None,
        })
    };
    let first = dialog(cx).unwrap();
    assert!(cx.read(|cx| first.read(cx).is_running()), "the batch started");

    // The fake finishes at once but its events are not drained yet: the upload still counts.
    press(cx, "escape");
    request(cx, AppEvent::CloseDialog);
    assert!(dialog(cx).is_none());
    request(cx, AppEvent::OpenDialog(DialogRequest::Upload));
    assert_eq!(dialog(cx), Some(first.clone()), "the same upload reopens");
    assert_eq!(*fakes.upload.uploaded.lock().unwrap(), ["Local Snes", "Local Gba"]);
}
