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
