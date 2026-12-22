//! Downloads go through the persisted queue, so quitting mid-way resumes them at the next start.
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

use gpui::{AppContext, TestAppContext};
use romhop_gui::Ui;
use romhop_gui::platform::NullPlatform;
use romhop_gui::screens::download::DownloadBar;
use romhop_gui::shell::Shell;
use romhop_gui::theme::Theme;
use romhop_ui_model::AppEvent;
use romhop_ui_model::fakes::{Fakes, sample_roms};

#[gpui::test]
fn a_download_is_in_the_queue_until_it_settles(cx: &mut TestAppContext) {
    let fakes = Fakes::new();
    // As if the app quit before the first item finished.
    fakes.downloads.quit_before_download.store(true, Ordering::SeqCst);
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
    let sink = ui.events.clone();
    let (_shell, cx) = cx.add_window_view(|_, cx| Shell::new(ui, rx, None, cx));
    let roms: Vec<_> = sample_roms().into_iter().take(2).collect();
    let ids: Vec<i64> = roms.iter().map(|r| r.id).collect();
    sink.emit(AppEvent::DownloadRequested(roms));
    for _ in 0..3 {
        cx.executor().advance_clock(Duration::from_millis(100));
        cx.run_until_parked();
    }

    let queued: Vec<i64> = fakes.downloads.queued.lock().unwrap().iter().map(|r| r.id).collect();
    assert_eq!(queued, ids);
}

#[gpui::test]
fn a_restored_queue_shows_as_running_right_at_launch(cx: &mut TestAppContext) {
    let fakes = Fakes::new();
    *fakes.downloads.queued.lock().unwrap() = sample_roms().into_iter().take(2).collect();
    let (events, _rx) = romhop_ui_model::channel();
    let ui = Ui {
        services: fakes.services(),
        events,
        platform: Arc::new(NullPlatform),
    };
    // No parking: the queue has not run yet, as while the server is still being asked.
    let bar = cx.update(|cx| {
        cx.set_global(Theme::moss_dark());
        cx.set_global(ui.clone());
        cx.new(|cx| DownloadBar::new(ui, cx))
    });
    assert!(cx.read_entity(&bar, |bar, _| bar.vm().is_running()));
}
