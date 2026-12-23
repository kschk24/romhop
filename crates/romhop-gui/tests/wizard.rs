//! The setup wizard in the shell: completed by keyboard alone. Also: the warning for a token the keyring refused.
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

use gpui::{Entity, KeyDownEvent, KeyUpEvent, Keystroke, TestAppContext, VisualContext as _, VisualTestContext};
use romhop_gui::Ui;
use romhop_gui::platform::NullPlatform;
use romhop_gui::shell::{ActiveDialog, Shell};
use romhop_gui::theme::Theme;
use romhop_gui::widgets::focus;
use romhop_ui_model::fakes::Fakes;
use romhop_ui_model::vm::settings::SaveBar;
use romhop_ui_model::{AppEvent, DialogRequest, SettingsService};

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
        romhop_gui::widgets::text_input::bind_keys(cx);
    });
    let (shell, cx) = cx.add_window_view(|_, cx| Shell::new(ui, rx, None, cx));
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    (shell, cx)
}

#[gpui::test]
fn the_wizard_is_completed_by_keyboard_alone(cx: &mut TestAppContext) {
    let tmp = tempfile::tempdir().unwrap();
    let fakes = Fakes::new();
    let mut settings = fakes.settings.load();
    settings.romm_url = "http://romm.local".into();
    settings.roms_root = tmp.path().join("roms");
    fakes.settings.save(&settings).unwrap();
    let before = fakes.settings.saves.load(Ordering::SeqCst);

    let (shell, cx) = open(cx, &fakes);
    cx.update_window_entity(&shell, |shell, window, cx| {
        shell.handle(AppEvent::OpenDialog(DialogRequest::Wizard), Some(window), cx)
    });
    cx.run_until_parked();
    // URL, token, "Test connection", "Cancel", "Next". (The app focuses the URL field itself on the
    // next frame, which the test window never draws.)
    for _ in 0..5 {
        press(cx, "tab");
    }
    press(cx, "enter");
    // Folders: the focus is back in the first field. "Next" is the ninth stop after it.
    for _ in 0..9 {
        press(cx, "tab");
    }
    press(cx, "enter");
    // Finish: the focus stayed on the main button.
    press(cx, "enter");

    assert_eq!(fakes.settings.saves.load(Ordering::SeqCst), before + 1);
    cx.read(|cx| assert!(!matches!(shell.read(cx).dialog, Some(ActiveDialog::Wizard(_)))));
}

const REFUSED: &str = "Your keyring did not save the token";

fn warned(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> bool {
    cx.executor().advance_clock(Duration::from_millis(500));
    cx.run_until_parked();
    cx.read(|cx| {
        let now = cx.background_executor().now();
        let toasts = shell.read(cx).toasts.read(cx).vm.toasts(now);
        toasts.iter().any(|t| t.message == REFUSED && t.is_error())
    })
}

fn configured(fakes: &Fakes, root: &std::path::Path) {
    let mut settings = fakes.settings.load();
    settings.romm_url = "http://romm.local".into();
    settings.roms_root = root.join("roms");
    fakes.settings.save(&settings).unwrap();
    *fakes.settings.token_warning.lock().unwrap() = Some(REFUSED.into());
}

#[gpui::test]
fn the_wizard_warns_when_the_token_was_not_stored(cx: &mut TestAppContext) {
    let tmp = tempfile::tempdir().unwrap();
    let fakes = Fakes::new();
    configured(&fakes, tmp.path());

    let (shell, cx) = open(cx, &fakes);
    cx.update_window_entity(&shell, |shell, window, cx| {
        shell.handle(AppEvent::OpenDialog(DialogRequest::Wizard), Some(window), cx)
    });
    cx.run_until_parked();
    press(cx, "tab");
    press(cx, "tab");
    cx.simulate_input("rmm_x");
    for _ in 0..3 {
        press(cx, "tab");
    }
    press(cx, "enter");
    for _ in 0..9 {
        press(cx, "tab");
    }
    press(cx, "enter");
    press(cx, "enter");

    assert!(warned(&shell, cx));
}

#[gpui::test]
fn settings_warn_when_the_token_was_not_stored(cx: &mut TestAppContext) {
    let tmp = tempfile::tempdir().unwrap();
    let fakes = Fakes::new();
    configured(&fakes, tmp.path());
    std::fs::create_dir_all(tmp.path().join("roms")).unwrap();

    let (shell, cx) = open(cx, &fakes);
    let view = cx.read(|cx| shell.read(cx).settings.clone());
    let input = cx.read(|cx| view.read(cx).input("api_token").unwrap().clone());
    cx.update(|_, cx| input.update(cx, |i, cx| i.edit(cx, |b| b.insert("rmm_x"))));
    cx.run_until_parked();
    cx.update(|window, cx| view.update(cx, |v, cx| v.save(window, cx)));
    cx.run_until_parked();

    assert!(warned(&shell, cx));
    cx.read(|cx| assert_eq!(view.read(cx).vm().save_bar(), SaveBar::SavedWithProblem(REFUSED.into())));
}
