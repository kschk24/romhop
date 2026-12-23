//! Gallery filter rows (spec §6.1): the "Filters" menu of the narrow layout by keyboard.
use std::sync::Arc;
use std::time::Duration;

use gpui::{KeyDownEvent, KeyUpEvent, Keystroke, TestAppContext, VisualTestContext, px, size};
use romhop_gui::Ui;
use romhop_gui::covers::CoverLoader;
use romhop_gui::platform::NullPlatform;
use romhop_gui::screens::gallery::GalleryView;
use romhop_gui::theme::Theme;
use romhop_gui::widgets::focus;
use romhop_ui_model::fakes::Fakes;

/// Keyboard clicks fire on key up, so a press needs both events.
fn press(cx: &mut VisualTestContext, key: &'static str) {
    let keystroke = Keystroke::parse(key).unwrap();
    cx.simulate_event(KeyDownEvent {
        keystroke: keystroke.clone(),
        is_held: false,
        prefer_character_input: false,
    });
    cx.simulate_event(KeyUpEvent { keystroke });
}

#[gpui::test]
fn filters_menu_opens_picks_a_platform_and_closes_by_keyboard(cx: &mut TestAppContext) {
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
    let covers = CoverLoader::app(ui.services.library.clone());
    let (view, cx) = cx.add_window_view(|_, cx| GalleryView::new(ui, covers, cx));
    cx.simulate_resize(size(px(500.), px(600.)));
    cx.update(|window, _| window.activate_window());
    cx.executor().advance_clock(Duration::from_millis(100));
    cx.run_until_parked();
    for event in rx.drain() {
        view.update(cx, |g, cx| g.on_event(&event, cx));
    }
    cx.run_until_parked();

    // Search, then the menu trigger. Opening it focuses its first dropdown (platform).
    press(cx, "tab");
    press(cx, "tab");
    press(cx, "enter");
    cx.read(|cx| assert!(view.read(cx).filters_open()));
    press(cx, "enter");
    press(cx, "down");
    press(cx, "enter");
    cx.read(|cx| assert!(view.read(cx).filter().platform.is_some()));
    // The first Escape after a pick closes the panel, and the focus returns to the trigger.
    press(cx, "escape");
    cx.read(|cx| assert!(!view.read(cx).filters_open()));
    press(cx, "enter");
    cx.read(|cx| assert!(view.read(cx).filters_open()));
}
