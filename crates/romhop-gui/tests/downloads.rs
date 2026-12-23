//! The Downloads screen in the shell, against the fake queue.
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

use gpui::{
    AppContext as _, Entity, KeyDownEvent, KeyUpEvent, Keystroke, Modifiers, MouseButton, MouseDownEvent, MouseUpEvent,
    Pixels, Point, ScrollDelta, ScrollEvent, TestAppContext, VisualTestContext, point, px, size,
};
use romhop_gui::Ui;
use romhop_gui::platform::NullPlatform;
use romhop_gui::screens::downloads::{Action, DownloadsView};
use romhop_gui::shell::Shell;
use romhop_gui::theme::Theme;
use romhop_ui_model::fakes::{Fakes, downloads_state, queued_game, sample_roms};
use romhop_ui_model::vm::download::FooterAction;
use romhop_ui_model::vm::downloads::RowKey;
use romhop_ui_model::{
    AppEvent, Current, DownloadsState, EntryId, Error, Finished, Halt, Outcome, Phase, Problem, QueueEntry, Route,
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
        romhop_gui::widgets::focus::bind_keys(cx);
    });
    let for_shell = ui.clone();
    let (shell, cx) = cx.add_window_view(|_, cx| Shell::new(for_shell, rx, None, cx));
    cx.update_entity(&shell, |shell, _| shell.join_downloads());
    // Tab and Escape during a drag act on the active window.
    cx.update(|window, _| window.activate_window());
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
        resumes: false,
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

/// The Downloads screen at 1280x800 with game 1 downloading and 2 to `games` waiting.
fn open_queue<'a>(
    cx: &'a mut TestAppContext,
    fakes: &Fakes,
    games: i64,
) -> (Entity<Shell>, Entity<DownloadsView>, &'a mut VisualTestContext) {
    fakes.downloads.hold.store(true, Ordering::SeqCst);
    fakes.downloads.set_state(running(1, games));
    let (shell, view, cx) = open(cx, fakes);
    cx.simulate_resize(size(px(1280.), px(800.)));
    settle(cx);
    fakes.downloads.calls.lock().unwrap().clear();
    (shell, view, cx)
}

/// Games `first` to `last`, the first of them downloading.
fn running(first: i64, last: i64) -> DownloadsState {
    let mut state = paused(last);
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
        resumes: false,
    });
    state.waiting = waiting.into();
    state
}

fn waiting(fakes: &Fakes) -> Vec<i64> {
    let state = fakes.services().downloads.state();
    state
        .waiting
        .iter()
        .filter_map(|e| match e.id() {
            EntryId::Game(id) => Some(id),
            EntryId::Update => None,
        })
        .collect()
}

fn calls(fakes: &Fakes) -> Vec<&'static str> {
    fakes.downloads.calls.lock().unwrap().clone()
}

/// The center of the element with this selector.
fn center(cx: &mut VisualTestContext, selector: &str) -> Point<Pixels> {
    let selector: &'static str = selector.to_string().leak();
    cx.debug_bounds(selector).expect(selector).center()
}

fn top(cx: &mut VisualTestContext, selector: &'static str) -> f32 {
    cx.debug_bounds(selector).expect(selector).top().into()
}

/// The keyboard's row, as the ring shows it.
fn focused(view: &Entity<DownloadsView>, cx: &mut VisualTestContext) -> Option<RowKey> {
    cx.update(|window, cx| view.read(cx).ring_on(window))
}

fn row(id: i64) -> Option<RowKey> {
    Some(RowKey::Waiting(EntryId::Game(id)))
}

fn tab_to(view: &Entity<DownloadsView>, cx: &mut VisualTestContext, key: Option<RowKey>) {
    for _ in 0..30 {
        cx.simulate_keystrokes("tab");
        settle(cx);
        if focused(view, cx) == key {
            return;
        }
    }
    panic!("Tab never reached {key:?}");
}

/// Take the row of `id` and move to `to`, without letting go.
fn drag(cx: &mut VisualTestContext, id: i64, to: Point<Pixels>) {
    let from = center(cx, &format!("row-Game({id})"));
    cx.simulate_mouse_down(from, MouseButton::Left, Modifiers::default());
    cx.simulate_mouse_move(from + point(px(0.), px(8.)), MouseButton::Left, Modifiers::default());
    cx.simulate_mouse_move(to, MouseButton::Left, Modifiers::default());
    cx.run_until_parked();
}

fn release(cx: &mut VisualTestContext, at: Point<Pixels>) {
    cx.simulate_mouse_up(at, MouseButton::Left, Modifiers::default());
    cx.run_until_parked();
}

/// Just inside the upper or lower edge of a row.
fn edge_of(cx: &mut VisualTestContext, id: i64, upper: bool) -> Point<Pixels> {
    center(cx, &format!("row-Game({id})")) + point(px(0.), px(if upper { -12. } else { 12. }))
}

#[gpui::test]
fn alt_up_down_and_home_move_the_focused_row(cx: &mut TestAppContext) {
    let fakes = Fakes::new();
    let (_shell, view, cx) = open_queue(cx, &fakes, 5);
    tab_to(&view, cx, row(2));
    // At the ends nothing happens.
    cx.simulate_keystrokes("alt-up");
    cx.simulate_keystrokes("end");
    cx.simulate_keystrokes("alt-down");
    assert_eq!(calls(&fakes), [""; 0]);
    assert_eq!(focused(&view, cx), row(5));

    cx.simulate_keystrokes("alt-up");
    settle(cx);
    assert_eq!(waiting(&fakes), [2, 3, 5, 4]);
    assert_eq!(focused(&view, cx), row(5));
    cx.simulate_keystrokes("alt-down");
    settle(cx);
    assert_eq!(waiting(&fakes), [2, 3, 4, 5]);
    cx.simulate_keystrokes("alt-home");
    settle(cx);
    assert_eq!(waiting(&fakes), [5, 2, 3, 4]);
    // Game 5 left the list for the card; the focus is on the row in its place.
    assert_eq!(focused(&view, cx), row(4));
    cx.simulate_keystrokes("down down up home end up");
    assert_eq!(focused(&view, cx), row(3));
    // A held Alt+Home moves nothing: each repeat would put another game on the card.
    cx.simulate_event(KeyDownEvent {
        keystroke: Keystroke::parse("alt-home").unwrap(),
        is_held: true,
        prefer_character_input: false,
    });
    settle(cx);
    assert_eq!(waiting(&fakes), [5, 2, 3, 4]);
}

#[gpui::test]
fn delete_removes_it_and_keeps_the_focus_in_the_list(cx: &mut TestAppContext) {
    let fakes = Fakes::new();
    let (_shell, view, cx) = open_queue(cx, &fakes, 4);
    tab_to(&view, cx, row(2));
    cx.simulate_keystrokes("down delete");
    settle(cx);
    assert_eq!(waiting(&fakes), [2, 4]);
    assert_eq!(focused(&view, cx), row(4));
    cx.simulate_keystrokes("delete");
    settle(cx);
    assert_eq!(focused(&view, cx), row(2));
    // The last row: the card's first button, "Pause".
    cx.simulate_keystrokes("delete");
    settle(cx);
    assert_eq!(focused(&view, cx), None);
    let keystroke = Keystroke::parse("enter").unwrap();
    cx.simulate_event(KeyDownEvent {
        keystroke: keystroke.clone(),
        is_held: false,
        prefer_character_input: false,
    });
    cx.simulate_event(KeyUpEvent { keystroke });
    settle(cx);
    assert_eq!(calls(&fakes).last(), Some(&"pause"));
}

#[gpui::test]
fn a_row_that_starts_downloading_hands_the_focus_on(cx: &mut TestAppContext) {
    let fakes = Fakes::new();
    let (_shell, view, cx) = open_queue(cx, &fakes, 4);
    tab_to(&view, cx, row(2));
    fakes.downloads.set_state(running(2, 4));
    settle(cx);
    assert_eq!(focused(&view, cx), row(3));
}

#[gpui::test]
fn each_section_is_one_tab_stop_and_enter_tries_again(cx: &mut TestAppContext) {
    let fakes = Fakes::new();
    fakes.downloads.hold.store(true, Ordering::SeqCst);
    let mut state = running(1, 3);
    state.finished = [Finished {
        game: Arc::new(queued_game(sample_roms().remove(2))),
        outcome: Outcome::Failed(Arc::new(Error::NotOnServer)),
        at: std::time::SystemTime::UNIX_EPOCH,
    }]
    .into();
    let failed = RowKey::Finished(sample_roms()[2].id, std::time::SystemTime::UNIX_EPOCH);
    fakes.downloads.set_state(state);
    let (_shell, view, cx) = open(cx, &fakes);
    fakes.downloads.calls.lock().unwrap().clear();
    tab_to(&view, cx, row(2));
    // "Clear", then the section: no button of a row in between.
    cx.simulate_keystrokes("tab tab");
    settle(cx);
    assert_eq!(focused(&view, cx), Some(failed));
    cx.simulate_keystrokes("delete alt-up");
    assert_eq!(calls(&fakes), [""; 0]);
    cx.simulate_keystrokes("enter");
    settle(cx);
    assert_eq!(calls(&fakes), ["retry"]);
}

#[gpui::test]
fn keys_do_nothing_behind_a_dialog(cx: &mut TestAppContext) {
    let fakes = Fakes::new();
    let (shell, view, cx) = open_queue(cx, &fakes, 4);
    tab_to(&view, cx, row(2));
    cx.update_entity(&shell, |shell, cx| {
        shell.open_dialog(romhop_ui_model::DialogRequest::WhatsNew, cx)
    });
    settle(cx);
    cx.simulate_keystrokes("delete alt-down");
    assert_eq!(calls(&fakes), [""; 0]);
}

#[gpui::test]
fn dragging_a_row_moves_it(cx: &mut TestAppContext) {
    let fakes = Fakes::new();
    let (_shell, _view, cx) = open_queue(cx, &fakes, 5);
    let above = edge_of(cx, 3, true);
    drag(cx, 5, above);
    // The line lies in the gap above the row of game 3, and the copy follows the pointer.
    let row_top = top(cx, "row-Game(3)");
    assert_eq!(top(cx, "drop-line"), row_top - 2.);
    assert!(cx.debug_bounds("drag-copy").is_some());
    release(cx, above);
    settle(cx);
    assert_eq!(waiting(&fakes), [2, 5, 3, 4]);
    assert!(cx.debug_bounds("drop-line").is_none());
    assert!(cx.debug_bounds("drag-copy").is_none());

    // Below the last row is the end, outside the list is nowhere.
    let below = edge_of(cx, 4, false) + point(px(0.), px(120.));
    drag(cx, 2, below);
    release(cx, below);
    settle(cx);
    assert_eq!(waiting(&fakes), [5, 3, 4, 2]);
    fakes.downloads.calls.lock().unwrap().clear();
    let outside = point(below.x, px(20.));
    drag(cx, 2, outside);
    assert!(cx.debug_bounds("drop-line").is_none());
    release(cx, outside);
    // A click without a move starts nothing.
    let at = center(cx, "row-Game(3)");
    cx.simulate_click(at, Modifiers::default());
    assert_eq!(calls(&fakes), [""; 0]);
}

#[gpui::test]
fn a_drop_after_the_game_started_does_nothing(cx: &mut TestAppContext) {
    let fakes = Fakes::new();
    let (_shell, _view, cx) = open_queue(cx, &fakes, 5);
    let below = edge_of(cx, 5, false);
    drag(cx, 2, below);
    fakes.downloads.set_state(running(2, 5));
    settle(cx);
    assert!(cx.debug_bounds("drop-line").is_none());
    release(cx, below);
    assert_eq!(calls(&fakes), [""; 0]);
    // Gone from the queue altogether.
    let below = edge_of(cx, 5, false);
    drag(cx, 3, below);
    fakes.downloads.set_state(running(4, 5));
    settle(cx);
    release(cx, below);
    assert_eq!(calls(&fakes), [""; 0]);
}

#[gpui::test]
fn escape_ends_the_drag_without_leaving_the_screen(cx: &mut TestAppContext) {
    let fakes = Fakes::new();
    let (shell, _view, cx) = open_queue(cx, &fakes, 4);
    let above = edge_of(cx, 2, true);
    drag(cx, 4, above);
    cx.simulate_keystrokes("escape");
    settle(cx);
    assert_eq!(route(&shell, cx), Route::Downloads);
    assert!(!cx.update(|_, cx| cx.has_active_drag()));
    assert!(cx.debug_bounds("drop-line").is_none());
    release(cx, above);
    assert_eq!(calls(&fakes), [""; 0]);
    cx.simulate_keystrokes("escape");
    settle(cx);
    assert_eq!(route(&shell, cx), Route::Library);
}

#[gpui::test]
fn a_press_on_remove_that_moves_drags_nothing(cx: &mut TestAppContext) {
    let fakes = Fakes::new();
    let (_shell, _view, cx) = open_queue(cx, &fakes, 4);
    let at = center(cx, "remove-Game(3)");
    cx.simulate_mouse_down(at, MouseButton::Left, Modifiers::default());
    let moved = at + point(px(5.), px(3.));
    cx.simulate_mouse_move(moved, MouseButton::Left, Modifiers::default());
    assert!(!cx.update(|_, cx| cx.has_active_drag()));
    release(cx, moved);
    // Still on the button: a click.
    assert_eq!(calls(&fakes), ["remove"]);

    // Moved off the button: neither.
    let at = center(cx, "remove-Game(4)");
    cx.simulate_mouse_down(at, MouseButton::Left, Modifiers::default());
    let off = at + point(px(-60.), px(0.));
    cx.simulate_mouse_move(off, MouseButton::Left, Modifiers::default());
    assert!(!cx.update(|_, cx| cx.has_active_drag()));
    release(cx, off);
    assert_eq!(calls(&fakes), ["remove"]);
}

/// One frame, `ms` later.
fn after(cx: &mut VisualTestContext, ms: u64) {
    cx.executor().advance_clock(Duration::from_millis(ms));
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
}

#[gpui::test]
fn a_click_on_remove_slides_the_rows_below_up(cx: &mut TestAppContext) {
    let fakes = Fakes::new();
    let (_shell, _view, cx) = open_queue(cx, &fakes, 4);
    let start = top(cx, "row-Game(3)");
    let at = center(cx, "remove-Game(2)");
    cx.simulate_click(at, Modifiers::default());
    assert_eq!(top(cx, "row-Game(3)"), start);
    after(cx, 150);
    let midway = top(cx, "row-Game(3)");
    assert!(midway < start && midway > start - 40., "{midway}");
    after(cx, 200);
    assert_eq!(top(cx, "row-Game(3)"), start - 40.);
}

#[gpui::test]
fn a_dropped_row_slides_from_where_it_was_released(cx: &mut TestAppContext) {
    let fakes = Fakes::new();
    let (_shell, _view, cx) = open_queue(cx, &fakes, 4);
    let above = edge_of(cx, 2, true);
    drag(cx, 4, above);
    let copy = top(cx, "drag-copy");
    release(cx, above);
    assert_eq!(top(cx, "row-Game(4)"), copy);
}

#[gpui::test]
fn reduced_motion_moves_rows_at_once(cx: &mut TestAppContext) {
    let fakes = Fakes::new();
    let (_shell, _view, cx) = open_queue(cx, &fakes, 4);
    cx.update(|_, cx| cx.set_reduce_motion(true));
    let start = top(cx, "row-Game(3)");
    let at = center(cx, "remove-Game(2)");
    cx.simulate_click(at, Modifiers::default());
    assert_eq!(top(cx, "row-Game(3)"), start - 40.);
}

#[gpui::test]
fn an_action_without_a_change_does_not_slide_the_next_one(cx: &mut TestAppContext) {
    let fakes = Fakes::new();
    let (_shell, view, cx) = open_queue(cx, &fakes, 4);
    let start = top(cx, "row-Game(3)");
    cx.update_entity(&view, |view, cx| view.act(Action::Remove(EntryId::Game(99)), cx));
    fakes.downloads.set_state(running(2, 4));
    after(cx, 100);
    assert_eq!(top(cx, "row-Game(3)"), start - 40.);
}

#[gpui::test]
fn a_drag_near_the_edge_scrolls_until_it_ends(cx: &mut TestAppContext) {
    let fakes = Fakes::new();
    let (_shell, view, cx) = open_queue(cx, &fakes, 60);
    let list = cx.debug_bounds("downloads-list").unwrap();
    let near = point(center(cx, "row-Game(2)").x, list.bottom() - px(20.));
    drag(cx, 2, near);
    let scrolled =
        |view: &Entity<DownloadsView>, cx: &mut VisualTestContext| cx.read_entity(view, |view, _| view.scrolled());
    let start = scrolled(&view, cx);
    after(cx, 500);
    // 300 px/s, for half a second.
    let moved = scrolled(&view, cx) - start;
    assert!((moved - 150.).abs() < 1., "{moved}");
    release(cx, near);
    let end = scrolled(&view, cx);
    after(cx, 500);
    after(cx, 500);
    assert_eq!(scrolled(&view, cx), end);
}

#[gpui::test]
fn a_stalled_download_shows_zero_speed(cx: &mut TestAppContext) {
    let fakes = Fakes::new();
    fakes.downloads.hold.store(true, Ordering::SeqCst);
    let mut state = downloading(1);
    state.speed.now = 4 << 20;
    state.speed.samples = [3 << 20, 4 << 20].into();
    fakes.downloads.set_state(state.clone());
    let (_shell, view, cx) = open(cx, &fakes);
    let now = |cx: &mut VisualTestContext| cx.read_entity(&view, |view, _| view.vm().graph(false).now);
    let curve = |cx: &mut VisualTestContext| cx.read_entity(&view, |view, _| view.vm().history().0.to_vec());
    assert_eq!(now(cx), "4.0 MB/s");
    assert_eq!(curve(cx), [3 << 20, 4 << 20]);

    // Nothing arrives, so no event does either.
    state.speed.now = 0;
    state.speed.samples = [3 << 20, 4 << 20, 0].into();
    fakes.downloads.set_state_quietly(state);
    cx.executor().advance_clock(Duration::from_millis(1100));
    cx.run_until_parked();
    assert_eq!(now(cx), "0.0 MB/s");
    assert_eq!(curve(cx), [3 << 20, 4 << 20, 0]);
}

#[gpui::test]
fn a_row_that_leaves_without_a_ring_takes_the_cursor_with_it(cx: &mut TestAppContext) {
    let fakes = Fakes::new();
    let (_shell, view, cx) = open_queue(cx, &fakes, 4);
    // A click focuses the row without a ring.
    let at = center(cx, "row-Game(2)");
    cx.simulate_click(at, Modifiers::default());
    fakes.downloads.set_state(running(2, 4));
    settle(cx);
    cx.simulate_keystrokes("delete alt-down alt-home");
    settle(cx);
    assert_eq!(calls(&fakes), [""; 0]);
    cx.simulate_keystrokes("down");
    assert_eq!(focused(&view, cx), row(3));
    cx.simulate_keystrokes("delete");
    settle(cx);
    assert_eq!(waiting(&fakes), [4]);
}

#[gpui::test]
fn another_screen_or_a_dialog_ends_the_drag(cx: &mut TestAppContext) {
    let fakes = Fakes::new();
    let (shell, _view, cx) = open_queue(cx, &fakes, 4);
    let above = edge_of(cx, 2, true);
    drag(cx, 4, above);
    cx.update_entity(&shell, |shell, cx| shell.navigate(Route::Settings, cx));
    cx.run_until_parked();
    assert!(!cx.update(|_, cx| cx.has_active_drag()));
    release(cx, above);
    cx.update_entity(&shell, |shell, cx| shell.navigate(Route::Downloads, cx));
    settle(cx);
    drag(cx, 4, above);
    cx.update_entity(&shell, |shell, cx| {
        shell.open_dialog(romhop_ui_model::DialogRequest::WhatsNew, cx)
    });
    cx.run_until_parked();
    assert!(!cx.update(|_, cx| cx.has_active_drag()));
    release(cx, above);
    assert_eq!(calls(&fakes), [""; 0]);
}

#[gpui::test]
fn a_drop_in_a_scrolled_list_lands_under_the_pointer(cx: &mut TestAppContext) {
    let fakes = Fakes::new();
    let (_shell, view, cx) = open_queue(cx, &fakes, 60);
    let position = center(cx, "downloads-list");
    cx.simulate_event(ScrollEvent {
        position,
        delta: ScrollDelta::Pixels(point(px(0.), px(-400.))),
        ..Default::default()
    });
    settle(cx);
    assert_eq!(cx.read_entity(&view, |view, _| view.scrolled()), 400.);
    let above = edge_of(cx, 13, true);
    drag(cx, 15, above);
    release(cx, above);
    settle(cx);
    assert_eq!(waiting(&fakes)[9..14], [11, 12, 15, 13, 14]);
}

#[gpui::test]
fn opening_the_screen_reads_the_queue_as_it_is(cx: &mut TestAppContext) {
    let fakes = Fakes::new();
    fakes.downloads.hold.store(true, Ordering::SeqCst);
    fakes.downloads.set_state(paused(3));
    let (shell, _ui, cx) = shell(cx, &fakes);
    let view = cx.read_entity(&shell, |shell, _| shell.downloads.clone());
    // No time passes, so the event of this change is not handled yet.
    fakes.downloads.set_state(paused(5));
    cx.update_entity(&shell, |shell, cx| shell.navigate(Route::Downloads, cx));
    cx.read_entity(&view, |view, _| assert_eq!(view.vm().waiting_rows().len(), 4));
}

#[gpui::test]
fn a_paused_queue_keeps_its_speed_current_while_the_screen_is_open(cx: &mut TestAppContext) {
    let fakes = Fakes::new();
    fakes.downloads.hold.store(true, Ordering::SeqCst);
    let mut state = downloading(1);
    state.speed.now = 4 << 20;
    state.speed.samples = [4 << 20].into();
    fakes.downloads.set_state(state);
    let (_shell, view, cx) = open(cx, &fakes);

    // Pause: the last event still carries the speed.
    let mut state = paused(2);
    state.speed.now = 4 << 20;
    state.speed.samples = [4 << 20].into();
    fakes.downloads.set_state(state.clone());
    settle(cx);

    state.speed.now = 0;
    state.speed.samples = [4 << 20, 0, 0].into();
    fakes.downloads.set_state_quietly(state);
    cx.executor().advance_clock(Duration::from_millis(1100));
    cx.run_until_parked();
    cx.read_entity(&view, |view, _| {
        assert_eq!(view.vm().graph(false).now, "0.0 MB/s");
        assert_eq!(view.vm().history().0.to_vec(), [4 << 20, 0, 0]);
    });
}

#[gpui::test]
fn move_to_top_by_click_reaches_the_service_with_the_rows_game(cx: &mut TestAppContext) {
    let fakes = Fakes::new();
    let (_shell, _view, cx) = open_queue(cx, &fakes, 4);
    // The first row leads onto the card too.
    assert!(cx.debug_bounds("top-Game(2)").is_some());
    click(cx, "top-Game(3)");
    settle(cx);
    assert_eq!(calls(&fakes), ["move_to_top"]);
    assert_eq!(waiting(&fakes), [3, 2, 4]);
}

#[gpui::test]
fn enter_moves_the_focused_row_to_the_top_but_not_while_held(cx: &mut TestAppContext) {
    let fakes = Fakes::new();
    let (_shell, view, cx) = open_queue(cx, &fakes, 4);
    tab_to(&view, cx, row(2));
    cx.simulate_keystrokes("down");
    cx.simulate_event(KeyDownEvent {
        keystroke: Keystroke::parse("enter").unwrap(),
        is_held: true,
        prefer_character_input: false,
    });
    settle(cx);
    assert_eq!(calls(&fakes), [""; 0]);
    cx.simulate_keystrokes("enter");
    settle(cx);
    assert_eq!(calls(&fakes), ["move_to_top"]);
    assert_eq!(waiting(&fakes), [3, 2, 4]);
    // Game 3 left the list for the card.
    assert_eq!(focused(&view, cx), row(2));
}

fn press_enter(cx: &mut VisualTestContext) {
    cx.simulate_keystrokes("enter");
    settle(cx);
}

#[gpui::test]
fn a_second_enter_does_not_undo_the_choice(cx: &mut TestAppContext) {
    let fakes = Fakes::new();
    let (_shell, view, cx) = open_queue(cx, &fakes, 4);
    fakes.downloads.set_state(paused(3));
    settle(cx);
    tab_to(&view, cx, row(2));
    cx.simulate_keystrokes("down");
    // The second one comes while the two games are still changing places.
    cx.simulate_keystrokes("enter enter");
    settle(cx);
    assert_eq!(calls(&fakes), ["move_to_top"]);
    // Game 3 is on the card; the focus is on another game, and after the swap Enter counts again.
    assert_eq!(focused(&view, cx), row(2));
    after(cx, 200);
    press_enter(cx);
    assert_eq!(calls(&fakes), ["move_to_top", "move_to_top"]);
}

#[gpui::test]
fn a_held_delete_removes_one_row(cx: &mut TestAppContext) {
    let fakes = Fakes::new();
    let (_shell, view, cx) = open_queue(cx, &fakes, 4);
    tab_to(&view, cx, row(2));
    cx.simulate_event(KeyDownEvent {
        keystroke: Keystroke::parse("delete").unwrap(),
        is_held: true,
        prefer_character_input: false,
    });
    settle(cx);
    assert_eq!(waiting(&fakes), [2, 3, 4]);
}

#[gpui::test]
fn move_to_top_swaps_by_click_and_by_enter(cx: &mut TestAppContext) {
    let fakes = Fakes::new();
    let (_shell, view, cx) = open_queue(cx, &fakes, 4);
    let start = top(cx, "row-Game(2)");
    let row_cover = bounds(cx, "row-Game(3)");
    let at = center(cx, "top-Game(3)");
    cx.simulate_click(at, Modifiers::default());
    // Both games are still where they were, drawn above everything else.
    assert_eq!(bounds(cx, "swap-3").origin, row_cover.origin);
    assert!(bounds(cx, "swap-1").top() < bounds(cx, "card").bottom());
    assert!(cx.debug_bounds("row-Game(3)").is_none(), "its row is gone");
    assert!(cx.debug_bounds("remove-Game(1)").is_none(), "no buttons on the way");
    after(cx, 300);
    let up = bounds(cx, "swap-cover-3").size.height;
    assert!(up > px(32.) && up < px(100.), "{up:?}");
    let midway = top(cx, "row-Game(2)");
    assert!(midway > start && midway < start + 40., "{midway}");
    after(cx, 299);
    // The last frame is the resting one.
    let card = bounds(cx, "card");
    let cover = bounds(cx, "swap-cover-3");
    assert_eq!(cover.size, size(px(75.), px(100.)));
    assert_eq!(cover.origin, card.origin + point(px(12.), px(12.)));
    assert_eq!(bounds(cx, "swap-1").origin.y.as_f32(), top(cx, "row-Game(1)"));
    after(cx, 10);
    assert!(cx.debug_bounds("swap-3").is_none() && cx.debug_bounds("swap-1").is_none());
    assert_eq!(top(cx, "row-Game(2)"), start + 40.);

    // The core is through with the switch.
    fakes.downloads.set_state(running(1, 4));
    settle(cx);
    tab_to(&view, cx, row(2));
    cx.simulate_keystrokes("end enter");
    assert!(cx.debug_bounds("swap-4").is_some() && cx.debug_bounds("swap-1").is_some());
}

fn bounds(cx: &mut VisualTestContext, selector: &str) -> gpui::Bounds<Pixels> {
    let selector: &'static str = selector.to_string().leak();
    cx.debug_bounds(selector).expect(selector)
}

fn click(cx: &mut VisualTestContext, selector: &str) {
    let at = center(cx, selector);
    cx.simulate_click(at, Modifiers::default());
}

#[gpui::test]
fn a_second_swap_starts_where_the_parts_are(cx: &mut TestAppContext) {
    let fakes = Fakes::new();
    let (_shell, _view, cx) = open_queue(cx, &fakes, 5);
    click(cx, "top-Game(3)");
    after(cx, 100);
    let (first, second) = (bounds(cx, "swap-3"), bounds(cx, "swap-1"));
    click(cx, "top-Game(5)");
    assert_eq!(bounds(cx, "swap-3"), first);
    assert_eq!(bounds(cx, "swap-1"), second);
    assert!(cx.debug_bounds("swap-5").is_some());
    after(cx, 650);
    assert!(cx.debug_bounds("swap-5").is_none());
}

#[gpui::test]
fn a_swap_ends_at_once_when_it_does_not_happen(cx: &mut TestAppContext) {
    let fakes = Fakes::new();
    let (_shell, view, cx) = open_queue(cx, &fakes, 4);
    click(cx, "top-Game(3)");
    after(cx, 100);
    // The chosen game is removed: game 1 keeps the card.
    fakes.services().downloads.remove(EntryId::Game(3));
    after(cx, 100);
    assert!(cx.debug_bounds("swap-3").is_none() && cx.debug_bounds("swap-1").is_none());
    cx.read_entity(&view, |view, _| assert_eq!(view.vm().card().unwrap().game, Some(1)));
}

#[gpui::test]
fn a_game_chosen_while_unpacking_rises_when_its_turn_comes(cx: &mut TestAppContext) {
    let fakes = Fakes::new();
    let mut state = running(1, 4);
    state.current.as_mut().unwrap().phase = Phase::Finishing;
    let (shell, view, cx) = open_queue(cx, &fakes, 4);
    fakes.downloads.set_state(state.clone());
    settle(cx);
    click(cx, "top-Game(3)");
    settle(cx);
    assert!(cx.debug_bounds("swap-3").is_none());
    cx.read_entity(&view, |view, _| {
        assert_eq!(view.vm().starts_next(), Some(3));
        assert_eq!(view.vm().waiting_rows()[0].note, Some("Starts next"));
    });
    // Game 1 is done.
    let mut next = paused(4);
    next.halt = Halt::None;
    let waiting = next.waiting.to_vec();
    next.waiting = [2, 1, 3].map(|i| waiting[i].clone()).into();
    let QueueEntry::Game(done) = &waiting[0] else {
        unreachable!()
    };
    next.finished = [Finished {
        game: Arc::new(done.clone()),
        outcome: Outcome::Downloaded,
        at: std::time::SystemTime::UNIX_EPOCH,
    }]
    .into();
    let below = top(cx, "row-Game(2)");
    fakes.downloads.set_state_quietly(next.clone());
    let event = AppEvent::Downloads(Arc::new(next));
    cx.update(|window, cx| shell.update(cx, |shell, cx| shell.handle(event, Some(window), cx)));
    cx.run_until_parked();
    assert!(cx.debug_bounds("swap-3").is_some(), "it rises");
    assert!(cx.debug_bounds("swap-1").is_some(), "the finished one fades");
    after(cx, 400);
    // The rows below the risen one slide up.
    let midway = top(cx, "row-Game(2)");
    assert!(midway < below && midway > below - 40., "{midway} {below}");
    after(cx, 250);
    assert!(cx.debug_bounds("swap-3").is_none());
}

#[gpui::test]
fn alt_home_swaps_but_not_while_held_nor_twice_at_once(cx: &mut TestAppContext) {
    let fakes = Fakes::new();
    let (_shell, view, cx) = open_queue(cx, &fakes, 4);
    tab_to(&view, cx, row(2));
    cx.simulate_keystrokes("down alt-home");
    assert!(cx.debug_bounds("swap-3").is_some() && cx.debug_bounds("swap-1").is_some());
    cx.simulate_keystrokes("end alt-home");
    settle(cx);
    assert_eq!(calls(&fakes), ["move_to_top"]);
}

#[gpui::test]
fn reduced_motion_swaps_at_once(cx: &mut TestAppContext) {
    let fakes = Fakes::new();
    let (_shell, _view, cx) = open_queue(cx, &fakes, 4);
    cx.update(|_, cx| cx.set_reduce_motion(true));
    let start = top(cx, "row-Game(2)");
    click(cx, "top-Game(3)");
    assert!(cx.debug_bounds("swap-3").is_none() && cx.debug_bounds("swap-1").is_none());
    assert_eq!(top(cx, "row-Game(2)"), start + 40.);
}

#[gpui::test]
fn a_row_dropped_on_the_card_moves_to_the_top(cx: &mut TestAppContext) {
    let fakes = Fakes::new();
    let (_shell, _view, cx) = open_queue(cx, &fakes, 4);
    let card = center(cx, "card");
    drag(cx, 3, card);
    assert!(cx.debug_bounds("card-drop").is_some());
    assert!(cx.debug_bounds("drop-line").is_none());
    let copy = bounds(cx, "drag-copy");
    release(cx, card);
    assert_eq!(calls(&fakes), ["move_to_top"]);
    assert_eq!(waiting(&fakes), [3, 2, 4]);
    assert_eq!(bounds(cx, "swap-3").origin, copy.origin, "from where it was let go");
    assert!(cx.debug_bounds("card-drop").is_none());
}

#[gpui::test]
fn a_paused_card_takes_a_drop_too(cx: &mut TestAppContext) {
    let fakes = Fakes::new();
    let (_shell, _view, cx) = open_queue(cx, &fakes, 4);
    fakes.downloads.set_state(paused(4));
    settle(cx);
    let card = center(cx, "card");
    drag(cx, 3, card);
    release(cx, card);
    assert_eq!(calls(&fakes), ["move_to_top"]);
    assert_eq!(waiting(&fakes), [3, 1, 2, 4]);
}

#[gpui::test]
fn the_card_takes_neither_the_update_nor_a_drop_during_a_problem(cx: &mut TestAppContext) {
    let fakes = Fakes::new();
    let (_shell, _view, cx) = open_queue(cx, &fakes, 4);
    let mut state = running(1, 4);
    let mut waiting = state.waiting.to_vec();
    waiting.push(QueueEntry::Update { version: None });
    state.waiting = waiting.into();
    fakes.downloads.set_state(state);
    settle(cx);
    let card = center(cx, "card");
    let from = center(cx, "row-Update");
    cx.simulate_mouse_down(from, MouseButton::Left, Modifiers::default());
    cx.simulate_mouse_move(from + point(px(0.), px(-8.)), MouseButton::Left, Modifiers::default());
    cx.simulate_mouse_move(card, MouseButton::Left, Modifiers::default());
    cx.run_until_parked();
    assert!(cx.debug_bounds("card-drop").is_none());
    release(cx, card);
    assert_eq!(calls(&fakes), [""; 0]);

    let mut state = paused(4);
    state.halt = Halt::Problem(Problem::DiskFull);
    fakes.downloads.set_state(state);
    settle(cx);
    drag(cx, 3, card);
    assert!(cx.debug_bounds("card-drop").is_none());
    release(cx, card);
    assert_eq!(calls(&fakes), [""; 0]);
}

#[gpui::test]
fn a_row_out_of_view_starts_at_the_edge_of_the_list(cx: &mut TestAppContext) {
    let fakes = Fakes::new();
    let (_shell, view, cx) = open_queue(cx, &fakes, 40);
    assert!(cx.debug_bounds("row-Game(30)").is_none());
    cx.update_entity(&view, |view, cx| view.act(Action::MoveToTop(EntryId::Game(30)), cx));
    cx.run_until_parked();
    let list = bounds(cx, "downloads-list");
    assert_eq!(bounds(cx, "swap-30").bottom(), list.bottom());
}

#[gpui::test]
fn a_game_falling_into_a_partly_scrolled_row_is_cut_where_the_list_begins(cx: &mut TestAppContext) {
    let fakes = Fakes::new();
    let (_shell, view, cx) = open_queue(cx, &fakes, 40);
    let list = bounds(cx, "downloads-list");
    // The header and half of the first row are out of view.
    cx.simulate_event(ScrollEvent {
        position: list.center(),
        delta: ScrollDelta::Pixels(point(px(0.), px(-56.))),
        ..Default::default()
    });
    settle(cx);
    let card = bounds(cx, "card");
    click(cx, "top-Game(3)");
    let cut = |cx: &mut VisualTestContext| cx.read_entity(&view, |view, _| view.cut_above(1)).map(px);
    assert_eq!(cut(cx), Some(card.top()), "on the card");
    after(cx, 599);
    let at = cut(cx).unwrap();
    assert!((list.top() - at).abs() < px(1.), "in its row: {at:?}");
    assert!(bounds(cx, "swap-1").top() < list.top());
}

/// Game `current` downloading, `waiting` behind it, `done` finished.
fn queue_of(current: i64, waiting: &[i64], done: &[i64]) -> DownloadsState {
    let game = |id| {
        let mut rom = sample_roms().remove(0);
        rom.id = id;
        queued_game(rom)
    };
    let mut state = downloads_state();
    state.current = Some(Current {
        game: Arc::new(game(current)),
        done: 1,
        total: Some(2),
        phase: Phase::Downloading,
        resumes: false,
    });
    state.waiting = waiting
        .iter()
        .map(|&id| QueueEntry::Game(game(id)))
        .collect::<Vec<_>>()
        .into();
    state.finished = done
        .iter()
        .map(|&id| Finished {
            game: Arc::new(game(id)),
            outcome: Outcome::Downloaded,
            at: std::time::SystemTime::UNIX_EPOCH,
        })
        .collect::<Vec<_>>()
        .into();
    state.remaining.games = waiting.len() + 1;
    state
}

/// The screen gets `state` at once, without the shell's timer.
fn arrive(shell: &Entity<Shell>, fakes: &Fakes, cx: &mut VisualTestContext, state: DownloadsState) {
    fakes.downloads.set_state_quietly(state.clone());
    let event = AppEvent::Downloads(Arc::new(state));
    cx.update(|window, cx| shell.update(cx, |shell, cx| shell.handle(event, Some(window), cx)));
    cx.run_until_parked();
}

#[gpui::test]
fn the_real_state_arriving_in_the_middle_moves_nothing(cx: &mut TestAppContext) {
    let fakes = Fakes::new();
    let (shell, _view, cx) = open_queue(cx, &fakes, 4);
    click(cx, "top-Game(3)");
    after(cx, 200);
    let at = (bounds(cx, "swap-3"), bounds(cx, "swap-1"));
    arrive(&shell, &fakes, cx, queue_of(3, &[1, 2, 4], &[]));
    assert_eq!((bounds(cx, "swap-3"), bounds(cx, "swap-1")), at);
}

#[gpui::test]
fn a_chosen_game_that_finishes_on_the_way_swaps_back(cx: &mut TestAppContext) {
    let fakes = Fakes::new();
    let (shell, _view, cx) = open_queue(cx, &fakes, 4);
    click(cx, "top-Game(3)");
    after(cx, 100);
    let at = bounds(cx, "swap-1");
    arrive(&shell, &fakes, cx, queue_of(1, &[2, 4], &[3]));
    assert_eq!(bounds(cx, "swap-1"), at, "from where it is");
    assert!(cx.debug_bounds("swap-3").is_some(), "the finished one fades");
    after(cx, 210);
    assert!(cx.debug_bounds("swap-3").is_none(), "faded");
    after(cx, 90);
    assert!(bounds(cx, "swap-1").top() < at.top(), "back up");
    after(cx, 350);
    assert!(cx.debug_bounds("swap-1").is_none() && cx.debug_bounds("swap-3").is_none());
}

#[gpui::test]
fn an_interrupted_game_that_finishes_in_its_fall_fades_out(cx: &mut TestAppContext) {
    let fakes = Fakes::new();
    let (shell, _view, cx) = open_queue(cx, &fakes, 4);
    click(cx, "top-Game(3)");
    after(cx, 100);
    let at = bounds(cx, "swap-1");
    arrive(&shell, &fakes, cx, queue_of(3, &[2, 4], &[1]));
    assert_eq!(bounds(cx, "swap-1"), at, "still there");
    after(cx, 210);
    assert!(cx.debug_bounds("swap-1").is_none());
    assert!(cx.debug_bounds("swap-3").is_some(), "the other goes on");
}

#[gpui::test]
fn nothing_on_a_moving_game_takes_a_click(cx: &mut TestAppContext) {
    let fakes = Fakes::new();
    let (shell, _view, cx) = open_queue(cx, &fakes, 4);
    click(cx, "top-Game(3)");
    arrive(&shell, &fakes, cx, queue_of(3, &[1, 2, 4], &[]));
    after(cx, 100);
    fakes.downloads.calls.lock().unwrap().clear();
    click(cx, "remove-Game(1)");
    click(cx, "card-Pause");
    click(cx, "card-Cancel");
    assert_eq!(calls(&fakes), [""; 0]);
    after(cx, 600);
    click(cx, "card-Pause");
    assert_eq!(calls(&fakes), ["pause"]);
}

#[gpui::test]
fn a_double_click_on_move_to_top_puts_one_game_on_the_card(cx: &mut TestAppContext) {
    let fakes = Fakes::new();
    let (_shell, _view, cx) = open_queue(cx, &fakes, 4);
    fakes.downloads.set_state(paused(4));
    settle(cx);
    let at = center(cx, "top-Game(3)");
    for click_count in [1, 2] {
        cx.simulate_event(MouseDownEvent {
            button: MouseButton::Left,
            position: at,
            modifiers: Modifiers::default(),
            click_count,
            first_mouse: false,
        });
        cx.simulate_event(MouseUpEvent {
            button: MouseButton::Left,
            position: at,
            modifiers: Modifiers::default(),
            click_count,
        });
        settle(cx);
    }
    assert_eq!(calls(&fakes), ["move_to_top"]);
}

#[gpui::test]
fn without_motion_a_quick_second_enter_chooses_nothing(cx: &mut TestAppContext) {
    let fakes = Fakes::new();
    let (_shell, view, cx) = open_queue(cx, &fakes, 4);
    cx.update(|_, cx| cx.set_reduce_motion(true));
    fakes.downloads.set_state(paused(3));
    settle(cx);
    tab_to(&view, cx, row(2));
    cx.simulate_keystrokes("down");
    cx.simulate_keystrokes("enter enter");
    settle(cx);
    assert_eq!(calls(&fakes), ["move_to_top"]);
    after(cx, 200);
    press_enter(cx);
    assert_eq!(calls(&fakes), ["move_to_top", "move_to_top"]);
}

#[gpui::test]
fn a_chosen_game_cancelled_on_its_way_swaps_back(cx: &mut TestAppContext) {
    let fakes = Fakes::new();
    let (shell, _view, cx) = open_queue(cx, &fakes, 4);
    click(cx, "top-Game(3)");
    arrive(&shell, &fakes, cx, queue_of(3, &[1, 2, 4], &[]));
    after(cx, 100);
    let at = bounds(cx, "swap-1");
    arrive(&shell, &fakes, cx, queue_of(1, &[2, 4], &[]));
    assert_eq!(bounds(cx, "swap-1"), at, "from where it is");
    after(cx, 300);
    assert!(bounds(cx, "swap-1").top() < at.top(), "back up");
}

#[gpui::test]
fn a_third_game_that_ended_fades_when_the_next_swap_begins(cx: &mut TestAppContext) {
    let fakes = Fakes::new();
    let (shell, _view, cx) = open_queue(cx, &fakes, 5);
    click(cx, "top-Game(3)");
    arrive(&shell, &fakes, cx, queue_of(3, &[1, 2, 4, 5], &[]));
    after(cx, 700);
    click(cx, "top-Game(4)");
    arrive(&shell, &fakes, cx, queue_of(4, &[3, 1, 2, 5], &[]));
    after(cx, 100);
    // Game 3 is still falling; it fails while another one is chosen.
    fakes.downloads.set_state_quietly(queue_of(4, &[1, 2, 5], &[3]));
    click(cx, "top-Game(5)");
    cx.run_until_parked();
    assert!(cx.debug_bounds("swap-3").is_some(), "it fades");
    after(cx, 210);
    assert!(cx.debug_bounds("swap-3").is_none());
}

#[gpui::test]
fn the_dragged_copy_stays_in_line_with_the_rows(cx: &mut TestAppContext) {
    let fakes = Fakes::new();
    let (_shell, _view, cx) = open_queue(cx, &fakes, 5);
    let row = bounds(cx, "row-Game(5)");
    let to = edge_of(cx, 3, true) + point(px(200.), px(0.));
    drag(cx, 5, to);
    let copy = bounds(cx, "drag-copy");
    assert_eq!((copy.left(), copy.size.width), (row.left(), row.size.width));
    // Taken 8 px below its middle, where the drag began.
    assert_eq!(copy.center().y, to.y - px(8.), "it goes with the pointer up and down");
    assert_eq!(top(cx, "drop-line"), top(cx, "row-Game(3)") - 2.);
    // Not above the cards, not below the list.
    let card = bounds(cx, "card");
    cx.simulate_mouse_move(point(to.x, px(20.)), MouseButton::Left, Modifiers::default());
    cx.run_until_parked();
    assert_eq!(bounds(cx, "drag-copy").top(), card.top());
    let list = bounds(cx, "downloads-list");
    cx.simulate_mouse_move(point(to.x, px(795.)), MouseButton::Left, Modifiers::default());
    cx.run_until_parked();
    assert!(bounds(cx, "drag-copy").bottom() <= list.bottom());
    assert_eq!(bounds(cx, "drag-copy").left(), row.left());
}

#[gpui::test]
fn at_the_height_of_the_cards_the_graph_is_the_download_card_too(cx: &mut TestAppContext) {
    let fakes = Fakes::new();
    let (_shell, _view, cx) = open_queue(cx, &fakes, 4);
    let graph = center(cx, "graph-card");
    drag(cx, 3, graph);
    assert!(cx.debug_bounds("card-drop").is_some());
    release(cx, graph);
    assert_eq!(calls(&fakes), ["move_to_top"]);
    assert_eq!(waiting(&fakes), [3, 2, 4]);
}

#[gpui::test]
fn the_gaps_around_the_list_drop_and_a_drop_aside_does_not(cx: &mut TestAppContext) {
    let fakes = Fakes::new();
    let (_shell, _view, cx) = open_queue(cx, &fakes, 5);
    let (card, list) = (bounds(cx, "card"), bounds(cx, "downloads-list"));
    let above = point(list.center().x, card.bottom() + px(3.));
    drag(cx, 4, above);
    assert!(cx.debug_bounds("drop-line").is_some() && cx.debug_bounds("card-drop").is_none());
    release(cx, above);
    settle(cx);
    assert_eq!(waiting(&fakes), [4, 2, 3, 5]);
    let below = point(list.center().x, list.bottom() + px(3.));
    drag(cx, 4, below);
    release(cx, below);
    settle(cx);
    assert_eq!(waiting(&fakes), [2, 3, 5, 4]);
    fakes.downloads.calls.lock().unwrap().clear();
    // Beside the panel.
    for x in [2., 1278.] {
        let aside = point(px(x), center(cx, "row-Game(2)").y);
        drag(cx, 4, aside);
        assert!(cx.debug_bounds("drop-line").is_none());
        release(cx, aside);
    }
    assert_eq!(calls(&fakes), [""; 0]);
}

#[gpui::test]
fn the_copy_is_in_line_with_a_scrolled_list(cx: &mut TestAppContext) {
    let fakes = Fakes::new();
    let (_shell, _view, cx) = open_queue(cx, &fakes, 40);
    let position = bounds(cx, "downloads-list").center();
    cx.simulate_event(ScrollEvent {
        position,
        delta: ScrollDelta::Pixels(point(px(0.), px(-200.))),
        ..Default::default()
    });
    settle(cx);
    let row = bounds(cx, "row-Game(10)");
    let to = row.center() + point(px(150.), px(60.));
    drag(cx, 10, to);
    let copy = bounds(cx, "drag-copy");
    assert_eq!((copy.left(), copy.size.width), (row.left(), row.size.width));
    assert_eq!(copy.top(), row.top() + px(52.));
}
