use romhop_ui_model::vm::notify::notification_for;
use romhop_ui_model::{ActivityEvent, ActivityKind};

fn ev(kind: ActivityKind, msg: &str) -> ActivityEvent {
    ActivityEvent::new(kind, msg)
}

#[test]
fn no_notification_when_disabled_or_window_focused() {
    let e = ev(ActivityKind::SyncPush, "Synced save.sav");
    assert!(notification_for(&e, false, false).is_none());
    assert!(notification_for(&e, true, true).is_none());
    assert!(notification_for(&e, false, true).is_none());
}

#[test]
fn every_kind_notifies_when_enabled_and_unfocused() {
    for kind in [
        ActivityKind::SyncPush,
        ActivityKind::DownloadDone,
        ActivityKind::UploadDone,
        ActivityKind::SettingsSaved,
        ActivityKind::Pull,
        ActivityKind::Error,
    ] {
        let n = notification_for(&ev(kind, "msg"), true, false).expect("should notify");
        assert_eq!(n.body, "msg");
    }
}

#[test]
fn error_uses_error_title_and_critical() {
    let n = notification_for(&ev(ActivityKind::Error, "Download failed"), true, false).unwrap();
    assert_eq!(n.title, "romhop — Error");
    assert!(n.critical);
}

#[test]
fn non_error_uses_plain_title_and_info() {
    for kind in [
        ActivityKind::SyncPush,
        ActivityKind::DownloadDone,
        ActivityKind::UploadDone,
        ActivityKind::SettingsSaved,
        ActivityKind::Pull,
    ] {
        let n = notification_for(&ev(kind, "ok"), true, false).unwrap();
        assert_eq!(n.title, "romhop");
        assert!(!n.critical);
    }
}
