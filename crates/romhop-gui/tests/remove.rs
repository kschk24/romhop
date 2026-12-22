//! The remove dialog in the shell: it starts on Cancel, so Enter deletes nothing.
use std::sync::Arc;
use std::time::Duration;

use gpui::{KeyDownEvent, KeyUpEvent, Keystroke, TestAppContext, VisualContext as _, VisualTestContext};
use romhop_gui::Ui;
use romhop_gui::platform::NullPlatform;
use romhop_gui::shell::{ActiveDialog, Shell};
use romhop_gui::theme::Theme;
use romhop_gui::widgets::focus;
use romhop_ui_model::fakes::{Fakes, sample_roms};
use romhop_ui_model::{AppEvent, DialogRequest};

fn press(cx: &mut VisualTestContext, key: &'static str) {
    let keystroke = Keystroke::parse(key).unwrap();
    cx.simulate_event(KeyDownEvent {
        keystroke: keystroke.clone(),
        is_held: false,
        prefer_character_input: false,
    });
    cx.simulate_event(KeyUpEvent { keystroke });
    // Events drain on a timer.
    cx.executor().advance_clock(Duration::from_millis(100));
    cx.run_until_parked();
}

#[gpui::test]
fn focus_starts_on_cancel(cx: &mut TestAppContext) {
    let fakes = Fakes::new();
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
    let roms = sample_roms().into_iter().take(1).collect();
    cx.update_window_entity(&shell, |shell, window, cx| {
        shell.handle(AppEvent::OpenDialog(DialogRequest::Remove(roms)), Some(window), cx)
    });
    cx.run_until_parked();
    assert!(cx.read(|cx| matches!(shell.read(cx).dialog, Some(ActiveDialog::Remove(_)))));

    press(cx, "enter");
    assert!(cx.read(|cx| shell.read(cx).dialog.is_none()), "Cancel closed it");
    assert!(fakes.library.removed.lock().unwrap().is_empty(), "nothing was removed");
}
