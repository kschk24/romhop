//! Sync VM, ported from Python tests/test_gui_app.py sync parts + test_gui_tray.py.
use std::path::PathBuf;

use romhop_ui_model::vm::sync::{StatusClass, SyncVm, status_class};
use romhop_ui_model::{SyncEvent, SyncState};

#[test]
fn status_class_per_state() {
    assert_eq!(status_class(SyncState::Off), StatusClass::Off);
    assert_eq!(status_class(SyncState::Watching), StatusClass::Ok);
    assert_eq!(status_class(SyncState::Starting), StatusClass::Busy);
    assert_eq!(status_class(SyncState::Pushing), StatusClass::Busy);
    assert_eq!(status_class(SyncState::Error), StatusClass::Error);
}

#[test]
fn toggle_on_then_off_follows_events() {
    let mut vm = SyncVm::new(false);
    assert_eq!(
        (vm.state(), vm.class(), vm.label()),
        (SyncState::Off, StatusClass::Off, "Sync: off".into())
    );
    vm.set_enabled(true);
    assert!(vm.enabled());
    assert_eq!(vm.state(), SyncState::Starting);
    vm.apply(&SyncEvent::State(SyncState::Watching));
    assert_eq!(vm.class(), StatusClass::Ok);
    assert!(vm.label().contains("watching"));
    assert!(vm.tooltip().contains("watching"));
    vm.set_enabled(false);
    assert_eq!(vm.class(), StatusClass::Off);
    // A late event from the winding-down run must not turn the dot green again.
    vm.apply(&SyncEvent::State(SyncState::Watching));
    assert_eq!(vm.state(), SyncState::Off);
    vm.apply(&SyncEvent::Stopped { error: None });
    assert_eq!(vm.label(), "Sync: off");
}

#[test]
fn file_messages_show_and_keep_watching() {
    let mut vm = SyncVm::new(true);
    vm.apply(&SyncEvent::State(SyncState::Watching));
    vm.apply(&SyncEvent::Pushed {
        file_name: "foo.srm".into(),
    });
    assert_eq!(vm.label(), "Synced foo.srm");
    vm.apply(&SyncEvent::State(SyncState::Pushing));
    vm.apply(&SyncEvent::State(SyncState::Watching));
    assert_eq!(vm.label(), "Synced foo.srm", "message survives watch/push flips");
    vm.apply(&SyncEvent::Failed {
        path: PathBuf::from("/s/bar.srm"),
        message: "HTTP 500".into(),
    });
    assert_eq!(vm.label(), "bar.srm: HTTP 500");
    assert_eq!(vm.class(), StatusClass::Ok, "per-file failure keeps watching");
    vm.apply(&SyncEvent::Ambiguous {
        path: PathBuf::from("/s/x.srm"),
        candidates: vec!["SNES".into(), "NES".into()],
    });
    let l = vm.label();
    assert!(
        l.contains("x.srm") && l.contains("SNES, NES") && l.contains("core mapping"),
        "{l}"
    );
}

#[test]
fn loop_error_turns_red_with_message() {
    let mut vm = SyncVm::new(true);
    vm.apply(&SyncEvent::State(SyncState::Watching));
    vm.apply(&SyncEvent::Stopped {
        error: Some("saves dir missing".into()),
    });
    assert_eq!(vm.class(), StatusClass::Error);
    assert_eq!(vm.label(), "Sync error: saves dir missing");
    assert_eq!(vm.last_message(), Some("saves dir missing"));
    vm.set_enabled(true);
    assert_eq!(vm.state(), SyncState::Error, "already enabled: no-op");
    // Toggle off+on restarts.
    vm.set_enabled(false);
    vm.set_enabled(true);
    assert_eq!(vm.state(), SyncState::Starting);
}

#[test]
fn enabled_on_startup_starts_off_until_view_starts_run() {
    let mut vm = SyncVm::new(true);
    assert!(vm.enabled());
    assert_eq!(vm.state(), SyncState::Off);
    vm.set_enabled(true);
    assert_eq!(
        vm.state(),
        SyncState::Starting,
        "startup with sync_enabled goes green without a toggle"
    );
}

#[test]
fn watch_settings_change_restarts_only_while_running() {
    let base = romhop_core::config::default_settings();
    let mut vm = SyncVm::new(false);
    vm.track_settings(&base);
    let mut changed = base.clone();
    changed.saves_dir = PathBuf::from("/other/saves");
    assert!(!vm.settings_need_restart(&changed), "sync off: nothing to restart");

    vm.set_enabled(true);
    vm.apply(&SyncEvent::State(SyncState::Watching));
    assert!(!vm.settings_need_restart(&changed), "same as remembered");
    let mut s = changed.clone();
    s.sort_states_by_core = !s.sort_states_by_core;
    assert!(vm.settings_need_restart(&s), "sort flag");
    let mut s2 = s.clone();
    s2.states_dir = PathBuf::from("/other/states");
    assert!(vm.settings_need_restart(&s2), "states dir");
    let mut s3 = s2.clone();
    s3.sync_enabled = !s3.sync_enabled;
    assert!(!vm.settings_need_restart(&s3), "unrelated field");
}

#[test]
fn restart_ignores_the_cancelled_runs_stop() {
    let mut vm = SyncVm::new(true);
    vm.set_enabled(true);
    vm.apply(&SyncEvent::State(SyncState::Watching));
    vm.apply(&SyncEvent::Pushed {
        file_name: "a.srm".into(),
    });
    vm.begin_restart();
    assert_eq!((vm.state(), vm.last_message()), (SyncState::Starting, None));
    vm.apply(&SyncEvent::Stopped { error: None });
    assert_eq!(vm.state(), SyncState::Starting, "old run's stop swallowed");
    vm.apply(&SyncEvent::State(SyncState::Watching));
    vm.apply(&SyncEvent::Stopped {
        error: Some("real".into()),
    });
    assert_eq!(vm.state(), SyncState::Error, "later stops count again");
}

#[test]
fn toggle_save_with_changed_dirs_does_not_cause_spurious_restart_later() {
    use romhop_ui_model::vm::sync::SettingsAction;
    let base = romhop_core::config::default_settings();
    let mut vm = SyncVm::new(false);
    vm.track_settings(&base);
    // Settings view saves: sync switched on AND a folder changed in one go.
    let mut s = base.clone();
    s.sync_enabled = true;
    s.saves_dir = PathBuf::from("/other/saves");
    assert_eq!(vm.on_settings_saved(&s), SettingsAction::Start);
    vm.set_enabled(true);
    vm.apply(&SyncEvent::State(SyncState::Watching));
    // The run started with the new folder; the next save of the same values must be a no-op.
    assert_eq!(vm.on_settings_saved(&s), SettingsAction::Nothing);
    let mut t = s.clone();
    t.states_dir = PathBuf::from("/other/states");
    assert_eq!(vm.on_settings_saved(&t), SettingsAction::Restart);
    t.sync_enabled = false;
    assert_eq!(vm.on_settings_saved(&t), SettingsAction::Stop);
}

#[test]
fn footer_button_and_tooltip_texts() {
    let mut vm = SyncVm::new(false);
    assert_eq!(
        (vm.button_label(false), vm.button_tooltip()),
        ("Sync off", "Sync off".to_string())
    );
    vm.set_enabled(true);
    assert_eq!(vm.button_label(false), "Sync starting");
    vm.apply(&SyncEvent::State(SyncState::Watching));
    assert_eq!(vm.button_label(false), "Sync watching");
    assert_eq!(vm.button_label(true), "Sync");
    vm.apply(&SyncEvent::Pushed {
        file_name: "foo.srm".into(),
    });
    assert_eq!(vm.button_tooltip(), "Synced foo.srm");
    vm.apply(&SyncEvent::Stopped {
        error: Some("boom".into()),
    });
    assert_eq!(
        (vm.button_label(false), vm.button_tooltip()),
        ("Sync error", "boom".to_string())
    );
}
