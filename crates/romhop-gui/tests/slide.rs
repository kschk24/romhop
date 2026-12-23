//! The Downloads panel sliding out of the footer and back, on the fake services.
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

use gpui::{AppContext as _, Entity, Modifiers, Pixels, Point, TestAppContext, VisualTestContext, point, px, size};
use romhop_gui::Ui;
use romhop_gui::platform::NullPlatform;
use romhop_gui::shell::Shell;
use romhop_gui::theme::Theme;
use romhop_ui_model::fakes::{Fakes, downloads_state, queued_game, sample_roms};
use romhop_ui_model::{Current, DownloadsState, Halt, Phase, QueueEntry, Route};

fn open<'a>(
    cx: &'a mut TestAppContext,
    fakes: &Fakes,
    state: DownloadsState,
) -> (Entity<Shell>, &'a mut VisualTestContext) {
    fakes.downloads.hold.store(true, Ordering::SeqCst);
    fakes.downloads.set_state(state);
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
    let (shell, cx) = cx.add_window_view(|_, cx| Shell::new(ui, rx, None, cx));
    cx.update_entity(&shell, |shell, _| shell.join_downloads());
    cx.simulate_resize(size(px(1280.), px(800.)));
    cx.update(|window, _| window.activate_window());
    for _ in 0..5 {
        after(cx, 100);
    }
    (shell, cx)
}

fn after(cx: &mut VisualTestContext, ms: u64) {
    cx.executor().advance_clock(Duration::from_millis(ms));
    cx.run_until_parked();
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
}

fn route(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Route {
    cx.read_entity(shell, |shell, _| shell.route)
}

fn navigate(shell: &Entity<Shell>, cx: &mut VisualTestContext, route: Route) {
    cx.update_entity(shell, |shell, cx| shell.navigate(route, cx));
    after(cx, 0);
}

fn detail_open(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> bool {
    cx.read(|cx| shell.read(cx).detail.read(cx).is_open())
}

/// Top of the panel below the main area's, `None` when it is not drawn.
fn panel(cx: &mut VisualTestContext) -> Option<f32> {
    cx.debug_bounds("downloads-panel").map(|b| f32::from(b.top()) - 104.)
}

/// A click, and the events it sends taken up by the shell.
fn click(cx: &mut VisualTestContext, at: Point<Pixels>) {
    cx.simulate_click(at, Modifiers::default());
    after(cx, 100);
}

/// Click the bar and step until the route changed, so the slide has only just started.
fn click_bar(shell: &Entity<Shell>, cx: &mut VisualTestContext) {
    let (before, at) = (route(shell, cx), bar(cx));
    cx.simulate_click(at, Modifiers::default());
    for _ in 0..100 {
        after(cx, 1);
        if route(shell, cx) != before {
            return;
        }
    }
    panic!("the bar did nothing");
}

fn center(cx: &mut VisualTestContext, selector: &'static str) -> Point<Pixels> {
    cx.debug_bounds(selector).expect(selector).center()
}

/// The free space of the footer's download part: just left of its last button.
fn bar(cx: &mut VisualTestContext) -> Point<Pixels> {
    let all = cx.debug_bounds("download-open").expect("the footer");
    point(all.left() + px(6.), all.center().y)
}

/// Two games, stopped by the user: the card shows the first.
fn queue(halt: Halt) -> DownloadsState {
    let mut state = downloads_state();
    let game = |id| {
        let mut rom = sample_roms().remove(0);
        rom.id = id;
        QueueEntry::Game(queued_game(rom))
    };
    state.waiting = [1, 2].map(game).to_vec().into();
    state.remaining.games = 2;
    state.halt = halt;
    state
}

fn paused() -> DownloadsState {
    queue(Halt::Paused)
}

fn running() -> DownloadsState {
    let mut state = queue(Halt::None);
    let mut rom = sample_roms().remove(0);
    rom.id = 9;
    state.current = Some(Current {
        game: Arc::new(queued_game(rom)),
        done: 1,
        total: Some(2),
        phase: Phase::Downloading,
        resumes: false,
    });
    state
}

#[gpui::test]
fn every_way_in_and_out_slides(cx: &mut TestAppContext) {
    let fakes = Fakes::new();
    let (shell, cx) = open(cx, &fakes, paused());
    let from = [Route::Library, Route::Settings, Route::ActivityLog];
    for (i, screen) in from.into_iter().enumerate() {
        navigate(&shell, cx, screen);
        match i {
            0 => navigate(&shell, cx, Route::Downloads),
            // "Show downloads" and the bar both send this event.
            _ => click_bar(&shell, cx),
        }
        assert_eq!(route(&shell, cx), Route::Downloads);
        assert!(panel(cx).is_some_and(|y| y > 600.), "starts below the main area");
        after(cx, 175);
        assert!(panel(cx).is_some_and(|y| y > 0. && y < 318.), "eased out");
        after(cx, 175);
        assert_eq!(panel(cx), Some(0.), "open");
        match i {
            0 => cx.simulate_keystrokes("escape"),
            1 => navigate(&shell, cx, Route::Settings),
            _ => click_bar(&shell, cx),
        }
        after(cx, 0);
        assert_ne!(route(&shell, cx), Route::Downloads);
        assert!(panel(cx).is_some_and(|y| y < 40.), "still nearly open");
        after(cx, 125);
        assert!(panel(cx).is_some_and(|y| y > 318.), "on its way down");
        after(cx, 125);
        assert_eq!(panel(cx), None);
    }
}

#[gpui::test]
fn reversing_in_the_middle_goes_on_from_there(cx: &mut TestAppContext) {
    let fakes = Fakes::new();
    let (shell, cx) = open(cx, &fakes, paused());
    navigate(&shell, cx, Route::Downloads);
    after(cx, 100);
    let at = panel(cx).unwrap();
    navigate(&shell, cx, Route::Library);
    assert_eq!(panel(cx), Some(at));
    after(cx, 50);
    let down = panel(cx).unwrap();
    assert!(down > at);
    navigate(&shell, cx, Route::Downloads);
    assert_eq!(panel(cx), Some(down));
    after(cx, 350);
    assert_eq!(panel(cx), Some(0.));
}

#[gpui::test]
fn the_screen_behind_a_closing_panel_takes_the_click(cx: &mut TestAppContext) {
    let fakes = Fakes::new();
    let (shell, cx) = open(cx, &fakes, paused());
    let tile = center(cx, "tile-1");
    navigate(&shell, cx, Route::Downloads);
    after(cx, 500);
    click(cx, tile);
    assert!(!detail_open(&shell, cx), "covered");
    navigate(&shell, cx, Route::Library);
    assert!(panel(cx) == Some(0.), "the panel is still over the tile");
    click(cx, tile);
    assert!(detail_open(&shell, cx));
}

#[gpui::test]
fn a_closing_panel_takes_no_click_and_no_key(cx: &mut TestAppContext) {
    let fakes = Fakes::new();
    let (shell, cx) = open(cx, &fakes, running());
    navigate(&shell, cx, Route::Downloads);
    after(cx, 500);
    let pause = center(cx, "card-Pause");
    cx.simulate_keystrokes("tab");
    after(cx, 0);
    navigate(&shell, cx, Route::Library);
    fakes.downloads.calls.lock().unwrap().clear();
    click(cx, pause);
    cx.simulate_keystrokes("enter");
    after(cx, 0);
    assert!(fakes.downloads.calls.lock().unwrap().is_empty());
}

#[gpui::test]
fn a_footer_button_does_only_its_own_thing(cx: &mut TestAppContext) {
    let fakes = Fakes::new();
    let (shell, cx) = open(cx, &fakes, running());
    let cancel = center(cx, "footer-cancel");
    click(cx, cancel);
    assert!(fakes.downloads.calls.lock().unwrap().contains(&"cancel_current"));
    assert_eq!(route(&shell, cx), Route::Library);
}

#[gpui::test]
fn reduced_motion_changes_at_once(cx: &mut TestAppContext) {
    cx.update(|cx| cx.set_reduce_motion(true));
    let fakes = Fakes::new();
    let (shell, cx) = open(cx, &fakes, paused());
    navigate(&shell, cx, Route::Downloads);
    assert_eq!(panel(cx), Some(0.));
    navigate(&shell, cx, Route::Library);
    assert_eq!(panel(cx), None);
}

#[gpui::test]
fn the_focus_is_back_after_closing(cx: &mut TestAppContext) {
    let fakes = Fakes::new();
    let (_shell, cx) = open(cx, &fakes, paused());
    let tile = center(cx, "tile-1");
    click(cx, tile);
    let before = cx.update(|window, cx| window.focused(cx));
    assert!(before.is_some());
    let bar = bar(cx);
    click(cx, bar);
    after(cx, 500);
    assert_ne!(cx.update(|window, cx| window.focused(cx)), before);
    cx.simulate_keystrokes("escape");
    after(cx, 500);
    assert_eq!(cx.update(|window, cx| window.focused(cx)), before);
}

#[gpui::test]
fn a_press_on_a_footer_button_released_on_the_bar_does_nothing(cx: &mut TestAppContext) {
    let fakes = Fakes::new();
    let (shell, cx) = open(cx, &fakes, running());
    let (cancel, bar) = (center(cx, "footer-cancel"), bar(cx));
    cx.simulate_mouse_down(cancel, gpui::MouseButton::Left, Modifiers::default());
    cx.simulate_mouse_up(bar, gpui::MouseButton::Left, Modifiers::default());
    after(cx, 100);
    assert!(!fakes.downloads.calls.lock().unwrap().contains(&"cancel_current"));
    assert_eq!(route(&shell, cx), Route::Library);
}

#[gpui::test]
fn the_covered_screen_takes_no_click_while_the_panel_opens(cx: &mut TestAppContext) {
    let fakes = Fakes::new();
    let (shell, cx) = open(cx, &fakes, paused());
    let tile = center(cx, "tile-1");
    navigate(&shell, cx, Route::Downloads);
    after(cx, 20);
    assert!(
        panel(cx).is_some_and(|y| y > f32::from(tile.y)),
        "not over the tile yet"
    );
    click(cx, tile);
    assert!(!detail_open(&shell, cx));
}

#[gpui::test]
fn the_filters_menu_closes_when_the_library_gets_covered(cx: &mut TestAppContext) {
    let fakes = Fakes::new();
    let (shell, cx) = open(cx, &fakes, paused());
    cx.simulate_resize(size(px(820.), px(600.)));
    after(cx, 100);
    let trigger = center(cx, "filters");
    click(cx, trigger);
    let gallery = cx.read_entity(&shell, |shell, _| shell.gallery.clone());
    assert!(cx.read_entity(&gallery, |g, _| g.filters_open()));
    navigate(&shell, cx, Route::Downloads);
    assert!(!cx.read_entity(&gallery, |g, _| g.filters_open()));
}
