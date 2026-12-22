//! The Downloads screen in the shell, against the fake queue.
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

use gpui::{AppContext as _, Entity, Modifiers, MouseButton, TestAppContext, VisualTestContext, px, size};
use romhop_gui::Ui;
use romhop_gui::platform::NullPlatform;
use romhop_gui::screens::downloads::{Action, DownloadsView};
use romhop_gui::shell::Shell;
use romhop_gui::theme::Theme;
use romhop_ui_model::fakes::{Fakes, downloads_state, queued_game, sample_roms};
use romhop_ui_model::vm::download::FooterAction;
use romhop_ui_model::{
    AppEvent, Current, DownloadsState, EntryId, Error, Finished, Halt, Outcome, Phase, QueueEntry, Route,
};

fn shell<'a>(cx: &'a mut TestAppContext, fakes: &Fakes) -> (Entity<Shell>, Ui, &'a mut VisualTestContext) {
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

fn route(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Route {
    cx.read_entity(shell, |shell, _| shell.route)
}

/// Paused, with `games` waiting.
fn paused(games: i64) -> DownloadsState {
    let mut state = downloads_state();
    state.waiting = (1..=games)
        .map(|id| {
            let mut rom = sample_roms().remove(0);
            rom.id = id;
            QueueEntry::Game(queued_game(rom))
        })
        .collect();
    state.remaining.games = state.waiting.len();
    state.halt = Halt::Paused;
    state
}

/// The shell on the Downloads screen.
fn open<'a>(
    cx: &'a mut TestAppContext,
    fakes: &Fakes,
) -> (Entity<Shell>, Entity<DownloadsView>, &'a mut VisualTestContext) {
    let (shell, ui, cx) = shell(cx, fakes);
    ui.events.emit(AppEvent::ToggleDownloads);
    settle(cx);
    let view = cx.read_entity(&shell, |shell, _| shell.downloads.clone());
    (shell, view, cx)
}

#[gpui::test]
fn show_downloads_opens_and_escape_returns_to_the_previous_screen(cx: &mut TestAppContext) {
    let fakes = Fakes::new();
    let (shell, ui, cx) = shell(cx, &fakes);
    cx.update_entity(&shell, |shell, cx| shell.navigate(Route::Settings, cx));
    let footer = cx.read_entity(&shell, |shell, _| shell.download.clone());
    cx.update_entity(&footer, |bar, cx| bar.act(FooterAction::Downloads, cx));
    settle(cx);
    assert_eq!(route(&shell, cx), Route::Downloads);
    assert_eq!(
        cx.read_entity(&footer, |bar, _| bar.vm().downloads_label()),
        "Hide downloads"
    );
    cx.simulate_keystrokes("escape");
    settle(cx);
    assert_eq!(route(&shell, cx), Route::Settings);

    // "Hide downloads" does the same.
    for _ in 0..2 {
        ui.events.emit(AppEvent::ToggleDownloads);
        settle(cx);
    }
    assert_eq!(route(&shell, cx), Route::Settings);
}

#[gpui::test]
fn escape_closes_an_open_dialog_first(cx: &mut TestAppContext) {
    let fakes = Fakes::new();
    let (shell, _view, cx) = open(cx, &fakes);
    cx.update_entity(&shell, |shell, cx| {
        shell.open_dialog(romhop_ui_model::DialogRequest::WhatsNew, cx)
    });
    settle(cx);
    cx.simulate_keystrokes("escape");
    settle(cx);
    assert!(cx.read_entity(&shell, |shell, _| shell.dialog.is_none()));
    assert_eq!(route(&shell, cx), Route::Downloads);
}

#[gpui::test]
fn move_to_top_and_remove_call_the_service(cx: &mut TestAppContext) {
    let fakes = Fakes::new();
    fakes.downloads.hold.store(true, Ordering::SeqCst);
    fakes.downloads.set_state(paused(3));
    let (_shell, view, cx) = open(cx, &fakes);
    fakes.downloads.calls.lock().unwrap().clear();
    cx.update_entity(&view, |view, cx| {
        view.act(Action::MoveToTop(EntryId::Game(3)), cx);
        view.act(Action::Remove(EntryId::Game(2)), cx);
    });
    assert_eq!(*fakes.downloads.calls.lock().unwrap(), ["move_to_top", "remove"]);
    let state = fakes.services().downloads.state();
    let ids: Vec<EntryId> = state.waiting.iter().map(QueueEntry::id).collect();
    assert_eq!(ids, [EntryId::Game(3), EntryId::Game(1)]);
    // Game 3 is on the card now.
    cx.read_entity(&view, |view, _| assert_eq!(view.vm().waiting_rows().len(), 1));
}

#[gpui::test]
fn try_again_puts_the_game_back(cx: &mut TestAppContext) {
    let fakes = Fakes::new();
    fakes.downloads.hold.store(true, Ordering::SeqCst);
    let mut state = downloads_state();
    state.finished = [Finished {
        game: Arc::new(queued_game(sample_roms().remove(0))),
        outcome: Outcome::Failed(Arc::new(Error::NotOnServer)),
        at: std::time::SystemTime::UNIX_EPOCH,
    }]
    .into();
    fakes.downloads.set_state(state);
    let (_shell, view, cx) = open(cx, &fakes);
    cx.update_entity(&view, |view, cx| view.act(Action::Retry(1), cx));
    let state = fakes.services().downloads.state();
    assert!(state.finished.is_empty());
    assert_eq!(
        state.waiting.iter().map(QueueEntry::id).collect::<Vec<_>>(),
        [EntryId::Game(1)]
    );
}

#[gpui::test]
fn only_visible_rows_are_drawn_with_500_games(cx: &mut TestAppContext) {
    let fakes = Fakes::new();
    fakes.downloads.hold.store(true, Ordering::SeqCst);
    fakes.downloads.set_state(paused(500));
    let (_shell, view, cx) = open(cx, &fakes);
    let (rows, drawn) = cx.read_entity(&view, |view, _| (view.vm().waiting_rows().len(), view.drawn_rows()));
    assert_eq!(rows, 499);
    assert!(drawn > 0 && drawn < 40, "{drawn} rows drawn");
}

#[gpui::test]
fn the_button_becomes_an_icon_without_room(cx: &mut TestAppContext) {
    let fakes = Fakes::new();
    fakes.downloads.hold.store(true, Ordering::SeqCst);
    fakes.downloads.set_state(paused(1));
    // Selected games that are not queued and two of them local: "Download (5)" and "Remove (2)".
    fakes.library.downloaded.lock().unwrap().extend([2, 3]);
    let (_shell, ui, cx) = shell(cx, &fakes);
    ui.events
        .emit(AppEvent::SelectionChanged(sample_roms().into_iter().skip(1).collect()));
    cx.simulate_resize(size(px(1280.), px(800.)));
    settle(cx);
    assert!(cx.debug_bounds("downloads-label").is_some());
    cx.simulate_resize(size(px(820.), px(600.)));
    settle(cx);
    assert!(cx.debug_bounds("downloads-icon").is_some());
}

/// Press on the element with this selector, let the queue change, then release at the same place.
fn click_across_a_change(cx: &mut VisualTestContext, fakes: &Fakes, selector: &'static str, next: DownloadsState) {
    let at = cx.debug_bounds(selector).expect(selector).center();
    cx.simulate_mouse_down(at, MouseButton::Left, Modifiers::default());
    fakes.downloads.set_state(next);
    settle(cx);
    cx.simulate_mouse_up(at, MouseButton::Left, Modifiers::default());
    settle(cx);
}

/// Games from `first` on, the first of them downloading.
fn downloading(first: i64) -> DownloadsState {
    let mut state = paused(4);
    state.halt = Halt::None;
    let mut waiting = state.waiting.to_vec();
    waiting.drain(..first as usize - 1);
    let QueueEntry::Game(game) = waiting.remove(0) else {
        unreachable!()
    };
    state.current = Some(Current {
        game: Arc::new(game),
        done: 1,
        total: Some(2),
        phase: Phase::Downloading,
    });
    state.waiting = waiting.into();
    state
}

#[gpui::test]
fn a_click_across_a_change_does_not_hit_another_game(cx: &mut TestAppContext) {
    let fakes = Fakes::new();
    fakes.downloads.hold.store(true, Ordering::SeqCst);
    fakes.downloads.set_state(downloading(1));
    let (shell, _view, cx) = open(cx, &fakes);
    cx.simulate_resize(size(px(1280.), px(800.)));
    settle(cx);
    fakes.downloads.calls.lock().unwrap().clear();
    let calls = || fakes.downloads.calls.lock().unwrap().clone();

    // Game 1 settles while "Remove" of game 2, the first row, is pressed: game 3 takes its place.
    click_across_a_change(cx, &fakes, "remove-Game(2)", downloading(2));
    assert_eq!(calls(), [""; 0]);
    // The same for the card's Cancel: game 2 is on it, then game 3.
    click_across_a_change(cx, &fakes, "card-Cancel", downloading(3));
    assert_eq!(calls(), [""; 0]);
    // And for the footer's.
    click_across_a_change(cx, &fakes, "footer-cancel", downloading(4));
    assert_eq!(calls(), [""; 0]);
    assert_eq!(route(&shell, cx), Route::Downloads);
}
