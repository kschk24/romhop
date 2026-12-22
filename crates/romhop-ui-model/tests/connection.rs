use romhop_ui_model::ConnectionState as C;
use romhop_ui_model::vm::connection::{POLL_INTERVAL, PollGate, activity_line, lamp_class, should_poll, tooltip};
use romhop_ui_model::vm::sync::StatusClass;

#[test]
fn lamp_class_per_state() {
    assert_eq!(lamp_class(&C::Unknown), StatusClass::Off);
    assert_eq!(lamp_class(&C::Checking), StatusClass::Busy);
    assert_eq!(lamp_class(&C::Ok), StatusClass::Ok);
    assert_eq!(lamp_class(&C::Error("x".into())), StatusClass::Error);
}

#[test]
fn tooltip_shows_host_and_state() {
    let url = "https://romm.example.com/some/path";
    assert_eq!(tooltip(url, &C::Ok), "romm.example.com: connected");
    assert_eq!(
        tooltip(url, &C::Error("401 Unauthorized".into())),
        "romm.example.com: 401 Unauthorized"
    );
    assert_eq!(tooltip("romm.lan:8080", &C::Checking), "romm.lan:8080: checking...");
    assert_eq!(tooltip("", &C::Unknown), "RomM: not checked yet");
}

#[test]
fn poll_only_when_visible_and_idle() {
    assert_eq!(POLL_INTERVAL.as_secs(), 60);
    assert!(should_poll(true, &C::Ok));
    assert!(should_poll(true, &C::Error("e".into())));
    assert!(!should_poll(false, &C::Ok));
    assert!(!should_poll(true, &C::Checking));
}

#[test]
fn activity_only_on_class_change_and_never_for_checking() {
    let e = C::Error("down".into());
    assert_eq!(
        activity_line(&C::Unknown, &C::Ok, "h").as_deref(),
        Some("Connected to h")
    );
    assert_eq!(
        activity_line(&C::Ok, &e, "h").as_deref(),
        Some("Connection to h failed: down")
    );
    assert_eq!(activity_line(&C::Ok, &C::Ok, "h"), None);
    assert_eq!(activity_line(&e, &C::Error("other".into()), "h"), None);
    assert_eq!(activity_line(&C::Ok, &C::Checking, "h"), None);
}

#[test]
fn poll_gate_pauses_when_hidden_and_rechecks_once_on_show() {
    let mut gate = PollGate::new(true);
    assert!(gate.poll_due(&C::Ok));
    assert!(!gate.set_visible(true), "already visible: no extra check");
    assert!(!gate.set_visible(false));
    assert!(!gate.poll_due(&C::Ok), "hidden: polling paused");
    assert!(gate.set_visible(true), "shown again: one re-check");
    assert!(!gate.set_visible(true));
    assert!(
        !PollGate::new(false).poll_due(&C::Error("e".into())),
        "starts hidden with --tray"
    );
}

#[test]
fn footer_label_per_state() {
    use romhop_ui_model::vm::connection::label;
    assert_eq!(label(&C::Ok), "RomM connected");
    assert_eq!(label(&C::Checking), "Checking RomM\u{2026}");
    assert_eq!(label(&C::Unknown), "RomM not checked");
    assert_eq!(label(&C::Error("401".into())), "RomM error");
}
