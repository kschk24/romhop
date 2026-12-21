//! Conflict view-model rules: both times in local time, "unknown" fallback, blocking answer.
use std::time::{Duration, SystemTime};

use chrono::{DateTime, Local, Utc};
use romhop_ui_model::events::{self, AppEvent, DialogRequest, EventReceiver};
use romhop_ui_model::services::PullSummary;
use romhop_ui_model::vm::conflict::{
    ConflictChoice, ConflictRequest, ConflictVm, PullConflict, ask_blocking, summary_line,
};

fn conflict(remote: Option<&str>, local: SystemTime) -> PullConflict {
    PullConflict {
        file_name: "save.srm".into(),
        local_modified: local,
        remote_updated: remote.map(String::from),
    }
}

fn local_fmt(t: SystemTime) -> String {
    let utc: DateTime<Utc> = t.into();
    utc.with_timezone(&Local).format("%Y-%m-%d %H:%M").to_string()
}

/// Waits for the next dialog request emitted by the blocking resolver.
fn next_request(rx: &EventReceiver) -> ConflictRequest {
    loop {
        for event in rx.drain() {
            if let AppEvent::OpenDialog(DialogRequest::Conflict(req)) = event {
                return req;
            }
        }
        std::thread::sleep(Duration::from_millis(1));
    }
}

#[test]
fn both_times_shown_in_local_timezone() {
    let local = SystemTime::UNIX_EPOCH + Duration::from_secs(1_800_000_000);
    let vm = ConflictVm::new(conflict(Some("2027-01-15T08:30:00Z"), local));
    assert_eq!(vm.file_name(), "save.srm");
    assert_eq!(vm.local_label(), local_fmt(local));
    let remote_utc = DateTime::parse_from_rfc3339("2027-01-15T08:30:00Z").unwrap();
    assert_eq!(
        vm.remote_label(),
        remote_utc.with_timezone(&Local).format("%Y-%m-%d %H:%M").to_string()
    );
}

#[test]
fn remote_unknown_when_missing_or_unparsable() {
    let local = SystemTime::UNIX_EPOCH;
    assert_eq!(ConflictVm::new(conflict(None, local)).remote_label(), "unknown");
    assert_eq!(
        ConflictVm::new(conflict(Some("not a date"), local)).remote_label(),
        "unknown"
    );
    assert_eq!(ConflictVm::new(conflict(Some(""), local)).remote_label(), "unknown");
}

#[test]
fn ask_blocking_returns_the_dialog_answer() {
    let (sink, rx) = events::channel();
    let c = conflict(None, SystemTime::UNIX_EPOCH);
    let answer = std::thread::spawn(move || ask_blocking(&sink, &c));
    next_request(&rx).reply.send(ConflictChoice::UseRemote).unwrap();
    assert_eq!(answer.join().unwrap(), ConflictChoice::UseRemote);
}

#[test]
fn dropped_dialog_means_keep_local() {
    let (sink, rx) = events::channel();
    let c = conflict(None, SystemTime::UNIX_EPOCH);
    let answer = std::thread::spawn(move || ask_blocking(&sink, &c));
    drop(next_request(&rx));
    assert_eq!(answer.join().unwrap(), ConflictChoice::KeepLocal);
}

#[test]
fn summary_line_lists_missing_and_failed_only_when_set() {
    let base = PullSummary {
        written: 2,
        skipped: 1,
        kept: 3,
        failed: 0,
        missing: 0,
    };
    assert_eq!(summary_line(&base), "Written: 2  Skipped: 1  Kept: 3");
    let both = PullSummary {
        missing: 4,
        failed: 5,
        ..base.clone()
    };
    assert_eq!(
        summary_line(&both),
        "Written: 2  Skipped: 1  Kept: 3  Missing on RomM: 4  Failed: 5"
    );
}
