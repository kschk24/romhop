//! Gallery busy-state selection (TASK-072.20).
use romhop_ui_model::vm::busy::{BusyState, label, select};

#[test]
fn priority_scan_load_unconfigured_error_loaded() {
    assert_eq!(select(true, true, true, Some("x")), BusyState::Scanning);
    assert_eq!(
        select(false, true, true, None),
        BusyState::Scanning,
        "wizard just finished"
    );
    assert_eq!(select(true, true, false, Some("x")), BusyState::Loading);
    assert_eq!(select(false, true, false, None), BusyState::Loading);
    assert_eq!(select(false, false, false, Some("x")), BusyState::NotConfigured);
    assert_eq!(
        select(true, false, false, Some("boom")),
        BusyState::Error("boom".into())
    );
    assert_eq!(select(true, false, false, None), BusyState::Loaded);
}

#[test]
fn labels_only_for_busy_states() {
    assert_eq!(label(&BusyState::Scanning), Some("Scan running…"));
    assert_eq!(label(&BusyState::Loading), Some("Loading library…"));
    for s in [
        BusyState::NotConfigured,
        BusyState::Loaded,
        BusyState::Error("e".into()),
    ] {
        assert_eq!(label(&s), None);
    }
}
