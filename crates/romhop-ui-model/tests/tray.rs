use std::sync::Arc;

use romhop_ui_model::fakes::{downloads_state, queued_game};
use romhop_ui_model::vm::tray::{TrayAction, TrayVm, action_events};
use romhop_ui_model::{AppEvent, Current, Halt, Phase, Problem, QueueEntry, Rom, Route, SyncEvent, SyncState};

fn labels(vm: &TrayVm) -> Vec<String> {
    vm.entries().into_iter().map(|e| e.label).collect()
}

#[test]
fn menu_labels_follow_sync_state() {
    let mut vm = TrayVm::new();
    assert_eq!(labels(&vm), ["Library", "Settings", "Activity", "Start sync", "Quit"]);
    assert!(!vm.sync_running());
    assert!(vm.on_event(&AppEvent::Sync(SyncEvent::State(SyncState::Watching))));
    assert!(vm.sync_running());
    assert_eq!(labels(&vm)[3], "Stop sync");
    // Same-class change: label unchanged, tooltip changes -> still reported.
    assert!(vm.on_event(&AppEvent::Sync(SyncEvent::State(SyncState::Pushing))));
    assert!(!vm.on_event(&AppEvent::Sync(SyncEvent::State(SyncState::Pushing))));
    vm.on_event(&AppEvent::Sync(SyncEvent::State(SyncState::Error)));
    assert_eq!(labels(&vm)[3], "Start sync");
}

/// "Zelda" at `done` of 100, `games` left.
fn downloading(done: u64, games: usize, phase: Phase, halt: Halt) -> AppEvent {
    let mut state = downloads_state();
    state.current = Some(Current {
        game: Arc::new(queued_game(Rom {
            name: "Zelda".into(),
            ..Rom::default()
        })),
        done,
        total: Some(100),
        phase,
        resumes: false,
    });
    state.remaining.games = games;
    state.halt = halt;
    AppEvent::Downloads(Arc::new(state))
}

#[test]
fn tooltip_shows_download_progress_and_sync() {
    let mut vm = TrayVm::new();
    assert_eq!(vm.tooltip(), "romhop: idle - sync off");
    vm.on_event(&AppEvent::Sync(SyncEvent::State(SyncState::Watching)));
    vm.on_event(&downloading(0, 4, Phase::Connecting, Halt::None));
    assert_eq!(vm.tooltip(), "romhop: Downloading Zelda \u{b7} 4 left - sync watching");
    assert!(vm.on_event(&downloading(43, 4, Phase::Downloading, Halt::None)));
    assert_eq!(
        vm.tooltip(),
        "romhop: Downloading Zelda 43% \u{b7} 4 left - sync watching"
    );
    assert!(vm.on_event(&AppEvent::Downloads(Arc::new(downloads_state()))));
    assert_eq!(vm.tooltip(), "romhop: idle - sync watching");
}

#[test]
fn tooltip_says_when_the_queue_is_paused() {
    let mut vm = TrayVm::new();
    let mut state = downloads_state();
    state.halt = Halt::Paused;
    state.remaining.games = 4;
    vm.on_event(&AppEvent::Downloads(Arc::new(state.clone())));
    assert_eq!(vm.tooltip(), "romhop: Paused \u{b7} 4 left - sync off");
    state.remaining.games = 0;
    vm.on_event(&AppEvent::Downloads(Arc::new(state)));
    assert_eq!(vm.tooltip(), "romhop: Paused - sync off");
    vm.on_event(&downloading(43, 4, Phase::Pausing, Halt::Paused));
    assert_eq!(vm.tooltip(), "romhop: Paused \u{b7} 4 left - sync off");
    // Unpacking goes on.
    vm.on_event(&downloading(100, 1, Phase::Finishing, Halt::Paused));
    assert_eq!(vm.tooltip(), "romhop: Downloading Zelda 100% - sync off");
}

#[test]
fn tooltip_says_when_a_problem_stopped_the_queue() {
    let mut vm = TrayVm::new();
    let mut state = downloads_state();
    state.halt = Halt::Problem(Problem::DiskFull);
    state.remaining.games = 4;
    vm.on_event(&AppEvent::Downloads(Arc::new(state.clone())));
    assert_eq!(vm.tooltip(), "romhop: Downloads stopped \u{b7} 4 left - sync off");
    state.remaining.games = 0;
    vm.on_event(&AppEvent::Downloads(Arc::new(state)));
    assert_eq!(vm.tooltip(), "romhop: Downloads stopped - sync off");
}

#[test]
fn actions_map_to_events() {
    assert!(matches!(
        action_events(TrayAction::ShowSettings, false).as_slice(),
        [AppEvent::Navigate(Route::Settings), AppEvent::ShowWindow]
    ));
    assert!(matches!(
        action_events(TrayAction::ShowActivity, false).as_slice(),
        [AppEvent::Navigate(Route::ActivityLog), AppEvent::ShowWindow]
    ));
    assert!(matches!(
        action_events(TrayAction::ShowLibrary, false).as_slice(),
        [AppEvent::Navigate(Route::Library), AppEvent::ShowWindow]
    ));
    assert!(matches!(
        action_events(TrayAction::ToggleSync, true).as_slice(),
        [AppEvent::SyncToggleRequested(false)]
    ));
    assert!(matches!(
        action_events(TrayAction::ToggleSync, false).as_slice(),
        [AppEvent::SyncToggleRequested(true)]
    ));
    assert!(matches!(
        action_events(TrayAction::Quit, false).as_slice(),
        [AppEvent::Quit]
    ));
}

#[test]
fn set_sync_state_drives_menu_tooltip_and_reports_change() {
    use romhop_ui_model::{SyncState, vm::tray::TrayAction};
    let mut vm = TrayVm::new();
    assert!(vm.set_sync_state(SyncState::Watching));
    assert!(!vm.set_sync_state(SyncState::Watching), "same state: no change");
    assert!(
        vm.entries()
            .iter()
            .any(|e| e.action == TrayAction::ToggleSync && e.label == "Stop sync")
    );
    assert!(vm.set_sync_state(SyncState::Off));
    assert!(
        vm.entries()
            .iter()
            .any(|e| e.action == TrayAction::ToggleSync && e.label == "Start sync")
    );
    assert!(vm.tooltip().contains("sync off"));
}

#[test]
fn tooltip_names_the_chosen_game_during_a_switch() {
    let AppEvent::Downloads(state) = downloading(43, 2, Phase::Switching, Halt::None) else {
        unreachable!()
    };
    let mut state = (*state).clone();
    state.waiting = [QueueEntry::Game(queued_game(Rom {
        id: 2,
        name: "Metroid".into(),
        ..Rom::default()
    }))]
    .into();
    state.chosen = Some(2);
    let mut vm = TrayVm::new();
    vm.on_event(&AppEvent::Downloads(Arc::new(state)));
    assert_eq!(vm.tooltip(), "romhop: Downloading Metroid \u{b7} 2 left - sync off");
}
