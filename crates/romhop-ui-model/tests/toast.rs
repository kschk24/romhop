use std::time::{Duration, SystemTime};

use romhop_ui_model::events::{ActivityEvent, ActivityKind};
use romhop_ui_model::vm::toast::{MAX_TOASTS, TOAST_TTL, ToastVm};

fn at(kind: ActivityKind, msg: &str, t: SystemTime) -> ActivityEvent {
    ActivityEvent {
        kind,
        message: msg.to_string(),
        timestamp: t,
    }
}

fn info(msg: &str, t: SystemTime) -> ActivityEvent {
    at(ActivityKind::SyncPush, msg, t)
}

fn err(msg: &str, t: SystemTime) -> ActivityEvent {
    at(ActivityKind::Error, msg, t)
}

#[test]
fn toasts_capped_and_oldest_dropped() {
    let t0 = SystemTime::UNIX_EPOCH + Duration::from_secs(1000);
    let mut vm = ToastVm::new();
    for i in 0..MAX_TOASTS + 2 {
        vm.push(info(&format!("msg {i}"), t0));
    }
    let msgs: Vec<String> = vm.toasts(t0).into_iter().map(|e| e.message).collect();
    assert_eq!(msgs, ["msg 2", "msg 3", "msg 4"]);
}

#[test]
fn info_toast_expires_error_toast_is_sticky() {
    let t0 = SystemTime::UNIX_EPOCH + Duration::from_secs(1000);
    let mut vm = ToastVm::new();
    vm.push(info("ok", t0));
    vm.push(err("bad", t0));
    let before_ttl = t0 + TOAST_TTL - Duration::from_millis(1);
    assert_eq!(vm.toasts(before_ttl).len(), 2);
    let after_ttl = t0 + TOAST_TTL + Duration::from_secs(60);
    let msgs: Vec<String> = vm.toasts(after_ttl).into_iter().map(|e| e.message).collect();
    assert_eq!(msgs, ["bad"]);
    // expire() reports the drop once, then nothing more to drop
    assert!(vm.expire(after_ttl));
    assert!(!vm.expire(after_ttl));
}

#[test]
fn dismiss_toast_removes_by_live_index() {
    let t0 = SystemTime::UNIX_EPOCH + Duration::from_secs(1000);
    let mut vm = ToastVm::new();
    vm.push(info("a", t0));
    vm.push(err("b", t0));
    vm.push(err("c", t0));
    vm.dismiss_toast(1);
    let msgs: Vec<String> = vm.toasts(t0).into_iter().map(|e| e.message).collect();
    assert_eq!(msgs, ["a", "c"]);
    vm.dismiss_toast(99); // out of range: no panic, no change
    assert_eq!(vm.toasts(t0).len(), 2);
}
