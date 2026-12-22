use std::time::{Duration, SystemTime};

use romhop_ui_model::events::{ActivityEvent, ActivityKind};
use romhop_ui_model::vm::activity::{ActivityVm, log_line};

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
fn log_line_is_time_two_spaces_message() {
    let line = log_line(&info("Synced foo.srm", SystemTime::UNIX_EPOCH));
    let (ts, msg) = line.split_once("  ").expect("two-space separator");
    assert_eq!(msg, "Synced foo.srm");
    assert_eq!(ts.len(), 8);
    assert_eq!(ts.matches(':').count(), 2);
}
