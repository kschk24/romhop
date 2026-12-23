//! The footer and the shell against the download queue (fake).
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

use gpui::{AppContext, Entity, TestAppContext, VisualTestContext};
use romhop_gui::Ui;
use romhop_gui::platform::NullPlatform;
use romhop_gui::screens::download::DownloadBar;
use romhop_gui::shell::Shell;
use romhop_gui::theme::Theme;
use romhop_ui_model::fakes::{Fakes, downloads_state, queued_game, sample_roms};
use romhop_ui_model::vm::download::FooterAction;
use romhop_ui_model::{AppEvent, ConnectionState, Current, DownloadsState, EntryId, Phase, QueueEntry, Settings};

fn ui(cx: &mut TestAppContext, fakes: &Fakes) -> (Ui, romhop_ui_model::EventReceiver) {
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
    (ui, rx)
}

fn shell<'a>(cx: &'a mut TestAppContext, fakes: &Fakes) -> (Entity<Shell>, Ui, &'a mut VisualTestContext) {
    let (ui, rx) = ui(cx, fakes);
    let for_shell = ui.clone();
    let (shell, cx) = cx.add_window_view(|_, cx| Shell::new(for_shell, rx, None, cx));
    cx.update_entity(&shell, |shell, _| shell.join_downloads());
    settle(cx);
    (shell, ui, cx)
}

fn settle(cx: &mut VisualTestContext) {
    for _ in 0..5 {
        cx.executor().advance_clock(Duration::from_millis(100));
        cx.run_until_parked();
    }
}

fn bar(cx: &mut TestAppContext, fakes: &Fakes) -> Entity<DownloadBar> {
    let (ui, _rx) = ui(cx, fakes);
    cx.update(|cx| cx.new(|cx| DownloadBar::new(ui, cx)))
}

/// Game 1 downloads.
fn downloading() -> DownloadsState {
    let mut state = downloads_state();
    state.current = Some(Current {
        game: Arc::new(queued_game(sample_roms().remove(0))),
        done: 1,
        total: Some(2),
        phase: Phase::Downloading,
        resumes: false,
    });
    state
}

fn waiting_ids(fakes: &Fakes) -> Vec<EntryId> {
    let state = fakes.services().downloads.state();
    state.waiting.iter().map(QueueEntry::id).collect()
}

fn games(ids: &[i64]) -> Vec<EntryId> {
    ids.iter().map(|id| EntryId::Game(*id)).collect()
}

#[gpui::test]
fn a_restored_queue_shows_as_running_right_at_launch(cx: &mut TestAppContext) {
    let fakes = Fakes::new();
    let mut state = downloads_state();
    state.waiting = sample_roms()
        .into_iter()
        .take(2)
        .map(|r| QueueEntry::Game(queued_game(r)))
        .collect();
    fakes.downloads.set_state(state);
    // No parking and no event: the queue has not run yet, as while the server is still being asked.
    let bar = bar(cx, &fakes);
    assert!(cx.read_entity(&bar, |bar, _| bar.vm().is_running()));
}

#[gpui::test]
fn games_selected_while_one_downloads_can_be_added(cx: &mut TestAppContext) {
    let fakes = Fakes::new();
    fakes.downloads.hold.store(true, Ordering::SeqCst);
    fakes.downloads.set_state(downloading());
    let bar = bar(cx, &fakes);
    let roms: Vec<_> = sample_roms().into_iter().take(3).collect();
    cx.update_entity(&bar, |bar, cx| {
        bar.on_event(&AppEvent::SelectionChanged(roms), cx);
        // Game 1 is in the queue already.
        assert_eq!(bar.vm().download_ids(), [2, 3]);
        bar.act(FooterAction::Download, cx);
        assert!(bar.vm().download_ids().is_empty());
        assert_eq!(bar.vm().footer().after[0].action, FooterAction::Cancel);
    });
    assert_eq!(waiting_ids(&fakes), games(&[2, 3]));
}

#[gpui::test]
fn the_speed_is_polled_while_a_game_downloads(cx: &mut TestAppContext) {
    let fakes = Fakes::new();
    // Not run: the fake sends no event, as the manager while a download stalls.
    fakes.downloads.set_state(downloading());
    let bar = bar(cx, &fakes);
    fakes.downloads.set_state(downloads_state());
    cx.executor().advance_clock(Duration::from_millis(1100));
    cx.run_until_parked();
    assert!(!cx.read_entity(&bar, |bar, _| bar.vm().is_downloading()));

    // Idle: nothing asks any more.
    fakes.downloads.set_state(downloading());
    cx.executor().advance_clock(Duration::from_secs(5));
    cx.run_until_parked();
    assert!(!cx.read_entity(&bar, |bar, _| bar.vm().is_downloading()));
}

#[gpui::test]
fn an_event_from_before_a_click_does_not_replace_the_newer_queue(cx: &mut TestAppContext) {
    let fakes = Fakes::new();
    let (shell, ui, cx) = shell(cx, &fakes);
    fakes.downloads.set_state(downloading());
    ui.events.emit(AppEvent::Downloads(Arc::new(downloads_state())));
    settle(cx);
    assert!(cx.read_entity(&shell, |shell, cx| shell.download.read(cx).vm().is_downloading()));
}

#[gpui::test]
fn requested_games_are_queued_while_the_queue_is_busy(cx: &mut TestAppContext) {
    let fakes = Fakes::new();
    fakes.downloads.hold.store(true, Ordering::SeqCst);
    let (_shell, ui, cx) = shell(cx, &fakes);
    for rom in sample_roms().into_iter().take(2) {
        ui.events.emit(AppEvent::DownloadRequested(vec![rom]));
    }
    settle(cx);
    assert_eq!(waiting_ids(&fakes), games(&[1, 2]));
}

#[gpui::test]
fn the_shell_runs_the_queue_once_and_reports_to_it(cx: &mut TestAppContext) {
    let fakes = Fakes::new();
    let (_shell, ui, cx) = shell(cx, &fakes);
    fakes.downloads.calls.lock().unwrap().clear();
    ui.events
        .emit(AppEvent::Connection(ConnectionState::Error("down".into())));
    ui.events.emit(AppEvent::Connection(ConnectionState::Ok));
    ui.events.emit(AppEvent::SettingsSaved(Box::new(Settings {
        sync_enabled: false,
        ..fakes.services().settings.load()
    })));
    settle(cx);
    // Saving the settings makes the lamp check again, so a second "restored" may follow.
    let calls = fakes.downloads.calls.lock().unwrap().clone();
    assert_eq!(calls[..2], ["connection_restored", "settings_changed"]);
    assert_eq!(fakes.downloads.runs.load(Ordering::SeqCst), 1);

    let quit = fakes.downloads.quit.lock().unwrap().clone().expect("run was called");
    assert!(!quit.is_cancelled());
    ui.events.emit(AppEvent::Quit);
    settle(cx);
    assert!(quit.is_cancelled());
}

#[gpui::test]
fn an_update_row_without_an_update_lets_the_games_go_on(cx: &mut TestAppContext) {
    let fakes = Fakes::new();
    let mut state = downloads_state();
    state.waiting = [
        QueueEntry::Update { version: None },
        QueueEntry::Game(queued_game(sample_roms().remove(0))),
    ]
    .into();
    fakes.downloads.set_state(state);
    let (_shell, _ui, cx) = shell(cx, &fakes);
    settle(cx);
    assert!(fakes.downloads.calls.lock().unwrap().contains(&"continue_after_update"));
    assert_eq!(*fakes.downloads.ran.lock().unwrap(), [1]);
}

/// The screen has no timer of its own: the footer's poll passes on what it read.
#[gpui::test]
fn the_poll_feeds_the_open_downloads_screen(cx: &mut TestAppContext) {
    let fakes = Fakes::new();
    fakes.downloads.set_state(downloading());
    let (ui, rx) = ui(cx, &fakes);
    let bar = cx.update(|cx| cx.new(|cx| DownloadBar::new(ui, cx)));
    let polled = |cx: &mut TestAppContext| {
        cx.executor().advance_clock(Duration::from_millis(1100));
        cx.run_until_parked();
        rx.drain().iter().any(|e| matches!(e, AppEvent::Downloads(_)))
    };
    assert!(!polled(cx));
    cx.update_entity(&bar, |bar, cx| bar.set_open(true, cx));
    assert!(polled(cx));
}
