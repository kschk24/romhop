//! Opens the real window with fake services, renders for ~2 s, quits. Needs a display: runs only with
//! `ROMHOP_GUI_SMOKE=1` (CI: `xvfb-run`, gpui x11 backend). `harness = false`: GPUI wants the main thread.
use std::time::Duration;

use romhop_gui::platform::NullPlatform;
use romhop_gui::{AppState, Ui};
use romhop_ui_model::fakes::Fakes;

fn main() {
    if std::env::var("ROMHOP_GUI_SMOKE").as_deref() != Ok("1") {
        println!("smoke: skipped (set ROMHOP_GUI_SMOKE=1 with a display)");
        return;
    }
    let (events, rx) = romhop_ui_model::channel();
    let ui = Ui {
        services: Fakes::new().services(),
        events,
        platform: std::sync::Arc::new(NullPlatform),
    };
    gpui_platform::application().run(move |cx: &mut gpui::App| {
        romhop_gui::start(ui, rx, None, cx);
        cx.spawn(async move |cx| {
            cx.background_executor().timer(Duration::from_secs(2)).await;
            cx.update(|cx| {
                assert!(cx.global::<AppState>().window.is_some(), "window opened");
                let fonts = cx.text_system().all_font_names();
                assert!(
                    fonts.iter().any(|f| f == romhop_gui::theme::FONT_FAMILY),
                    "bundled font registered"
                );
                println!("smoke: window rendered with fakes");
                cx.quit();
            });
        })
        .detach();
    });
}
