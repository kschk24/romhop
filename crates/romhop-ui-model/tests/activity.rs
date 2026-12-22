use std::time::{Duration, SystemTime};

use romhop_ui_model::events::{ActivityEvent, ActivityKind};
use romhop_ui_model::vm::activity::{ActivityVm, time_text};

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

#[test]
fn history_is_newest_first_and_keeps_everything() {
    let t0 = SystemTime::UNIX_EPOCH + Duration::from_secs(1000);
    let mut vm = ActivityVm::new();
    for (i, m) in ["a", "b", "c", "d", "e"].iter().enumerate() {
        vm.push(info(m, t0 + Duration::from_secs(i as u64)));
    }
    let msgs: Vec<String> = vm.history().into_iter().map(|e| e.message).collect();
    assert_eq!(msgs, ["e", "d", "c", "b", "a"]);
}

#[test]
fn rows_are_newest_first_with_a_time_column() {
    let mut vm = ActivityVm::new();
    assert!(vm.is_empty());
    vm.push(info("old", SystemTime::UNIX_EPOCH));
    vm.push(info("new", SystemTime::UNIX_EPOCH));
    assert_eq!(vm.len(), 2);
    assert_eq!(vm.row(0).map(|e| e.message.as_str()), Some("new"));
    assert!(vm.row(2).is_none());
    let time = time_text(vm.row(0).unwrap());
    assert_eq!((time.len(), time.matches(':').count()), (8, 2));
}
