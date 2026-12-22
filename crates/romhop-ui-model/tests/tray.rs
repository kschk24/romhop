use romhop_ui_model::vm::tray::{TrayAction, TrayVm, action_events};
use romhop_ui_model::{AppEvent, DownloadEvent, Route, SyncEvent, SyncState};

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

#[test]
fn tooltip_shows_download_progress_and_sync() {
    let mut vm = TrayVm::new();
    assert_eq!(vm.tooltip(), "romhop: idle - sync off");
    vm.on_event(&AppEvent::Sync(SyncEvent::State(SyncState::Watching)));
    vm.on_event(&AppEvent::Download(DownloadEvent::ItemStarted {
        rom_id: 1,
        name: "Zelda".into(),
        index: 2,
        total: 5,
    }));
    assert_eq!(vm.tooltip(), "romhop: Downloading Zelda \u{b7} 4 left - sync watching");
    assert!(vm.on_event(&AppEvent::Download(DownloadEvent::Progress {
        rom_id: 1,
        done: 43,
        total: Some(100),
        bytes_per_sec: 1.0,
    })));
    assert_eq!(
        vm.tooltip(),
        "romhop: Downloading Zelda 43% \u{b7} 4 left - sync watching"
    );
    assert!(vm.on_event(&AppEvent::Download(DownloadEvent::BatchFinished {
        completed: 5,
        skipped: 0,
        failed: 0,
        cancelled: false,
    })));
    assert_eq!(vm.tooltip(), "romhop: idle - sync watching");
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
