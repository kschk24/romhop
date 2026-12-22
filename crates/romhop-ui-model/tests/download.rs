//! Download bar rules, ported from Python test_gui_app.py / test_gui_workers.py download cases.
use std::path::PathBuf;
use std::sync::Arc;

use romhop_ui_model::fakes::{FakeDownloads, sample_roms};
use romhop_ui_model::services::DownloadSummary;
use romhop_ui_model::vm::download::DownloadVm;
use romhop_ui_model::{AppEvent, CancelToken, DownloadEvent as E, DownloadService, EventSink, Rom, channel};

fn started(vm: &mut DownloadVm, name: &str, index: usize, total: usize) {
    vm.apply(&E::ItemStarted {
        rom_id: index as i64,
        name: name.into(),
        index,
        total,
    });
}

fn finished(vm: &mut DownloadVm, completed: usize, skipped: usize, failed: usize, cancelled: bool) {
    vm.apply(&E::BatchFinished {
        completed,
        skipped,
        failed,
        cancelled,
    });
}

fn progress(vm: &mut DownloadVm, done: u64, total: Option<u64>, bytes_per_sec: f64) {
    vm.apply(&E::Progress {
        rom_id: 2,
        done,
        total,
        bytes_per_sec,
    });
}

fn result(vm: &DownloadVm) -> (String, bool) {
    let r = vm.result().expect("a result");
    (r.text, r.failed)
}

#[test]
fn buttons_hint_and_cancel_follow_selection_and_batch() {
    let mut vm = DownloadVm::new();
    assert!(!vm.can_start());
    assert_eq!(vm.idle_hint(), Some("Select games to download"));

    vm.set_selected_ids(vec![1, 2, 3]);
    assert!(vm.can_start());
    assert_eq!(vm.button_label(), "Download (3)");
    assert_eq!(vm.idle_hint(), None);

    vm.apply(&E::BatchStarted { total: 3 });
    assert!(vm.is_running());
    assert!(!vm.can_start());
    assert_eq!(vm.running_label(), "Starting download\u{2026}");
    assert_eq!(vm.cancel_label(), "Cancel");
    assert!(!vm.cancel_all_visible(), "nothing queued behind the batch");

    assert!(vm.request_cancel());
    assert!(!vm.request_cancel());
    assert!(!vm.can_cancel());
    assert_eq!(vm.cancel_label(), "Cancelling\u{2026}");

    finished(&mut vm, 0, 0, 0, true);
    assert!(!vm.is_running());
    assert!(vm.can_start());
    assert_eq!(result(&vm), ("Download cancelled".into(), false));
}

#[test]
fn running_row_has_position_bytes_and_speed() {
    let mut vm = DownloadVm::new();
    vm.apply(&E::BatchStarted { total: 5 });
    started(&mut vm, "Sonic", 2, 5);
    assert_eq!(vm.running_label(), "4 left \u{b7} Sonic");
    assert_eq!(vm.fraction(), Some(0.));
    assert_eq!(vm.numbers(80), "");

    progress(&mut vm, 50, Some(100), 2048.0);
    assert_eq!(vm.fraction(), Some(0.5));
    assert_eq!(vm.numbers(80), "50 / 100 B \u{b7} 2.0 KB/s");

    // Unknown size: bytes so far, and the bar shows a moving segment.
    progress(&mut vm, 1536, None, 0.0);
    assert_eq!(vm.fraction(), None);
    assert_eq!(vm.numbers(80), "1.5 KB \u{b7} 0 B/s");
}

#[test]
fn numbers_give_way_as_the_row_narrows() {
    let mut vm = DownloadVm::new();
    // Items 2 to 5 of the batch and three games behind it.
    vm.apply_queue(&romhop_ui_model::QueueEvent::Changed {
        pending: 7,
        update_queued: false,
    });
    vm.apply(&E::BatchStarted { total: 5 });
    started(&mut vm, "Frog Quest", 2, 5);
    progress(&mut vm, 12 << 20, Some(40 << 20), 1_258_291.2);
    // Four of the batch and the three behind it.
    assert_eq!(vm.running_label(), "7 left \u{b7} Frog Quest");
    // The label takes 19 characters, the gap 2.
    let full = "12.0 / 40.0 MB \u{b7} 1.2 MB/s";
    assert_eq!(vm.numbers(21 + full.chars().count()), full);
    assert_eq!(vm.numbers(21 + full.chars().count() - 1), "12.0 / 40.0 MB");
    assert_eq!(vm.numbers(35), "12.0 / 40.0 MB");
    assert_eq!(vm.numbers(34), "30%");
    assert_eq!(vm.numbers(5), "30%", "the name is cut last, by the view");
}

#[test]
fn progress_survives_files_over_u32() {
    let mut vm = DownloadVm::new();
    vm.apply(&E::BatchStarted { total: 1 });
    started(&mut vm, "Bravely Default", 1, 1);
    let big: u64 = 4_294_967_295;
    progress(&mut vm, big / 2, Some(big), 5_000_000.0);
    let fraction = vm.fraction().unwrap();
    assert!((0.49..0.51).contains(&fraction), "{fraction}");
    let txt = vm.numbers(200);
    assert!(txt.contains("2.0 / 4.0 GB"), "{txt}");
    progress(&mut vm, u64::MAX, Some(u64::MAX), 1.0);
    assert_eq!(vm.fraction(), Some(1.));
}

#[test]
fn a_later_game_cannot_hide_a_failure() {
    let mut vm = DownloadVm::new();
    vm.apply(&E::BatchStarted { total: 5 });
    started(&mut vm, "Animal Crossing", 1, 5);
    let line = vm.apply(&E::ItemFailed {
        rom_id: 1,
        message: "rescan in RomM".into(),
    });
    assert_eq!(
        line.as_deref(),
        Some("Download of Animal Crossing failed: rescan in RomM")
    );
    started(&mut vm, "Zelda", 2, 5);
    assert!(vm.is_running());
    finished(&mut vm, 4, 0, 1, false);
    assert_eq!(result(&vm), ("1 failed, 4 downloaded".into(), true));

    vm.apply(&E::BatchStarted { total: 1 });
    assert_eq!(vm.result(), None, "a new batch drops the old result");
    finished(&mut vm, 4, 2, 0, false);
    assert_eq!(result(&vm), ("4 downloaded, 2 already local".into(), false));
}

#[test]
fn result_goes_away_when_the_selection_changes() {
    let mut vm = DownloadVm::new();
    vm.set_selected_ids(vec![1]);
    vm.apply(&E::BatchStarted { total: 1 });
    finished(&mut vm, 1, 0, 0, false);
    vm.set_selected_ids(vec![1]);
    assert!(vm.result().is_some(), "the same selection again is no change");
    vm.set_selected_ids(vec![]);
    assert_eq!(vm.result(), None);
    assert!(vm.idle_hint().is_some());
}

#[test]
fn queue_left_over_cancel_all_and_batch_remove() {
    use romhop_ui_model::QueueEvent;
    let mut vm = DownloadVm::new();
    vm.apply_queue(&QueueEvent::Changed {
        pending: 3,
        update_queued: true,
    });
    assert_eq!(
        vm.queued_left().as_deref(),
        Some("3 queued, continue at the next start")
    );
    assert!(vm.cancel_all_visible());
    assert_eq!(vm.idle_hint(), None);

    vm.apply(&E::BatchStarted { total: 2 });
    assert_eq!(vm.queued_left(), None);
    assert!(vm.cancel_all_visible());
    assert!(vm.request_cancel_all()); // running batch is told to stop
    assert!(!vm.cancel_all_visible());

    // A queued update alone is shown by the banner, not here.
    vm.apply_queue(&QueueEvent::Changed {
        pending: 0,
        update_queued: true,
    });
    assert!(!vm.cancel_all_visible());
    assert_eq!(DownloadVm::resumed_message(1), "Resumed 1 queued download");
    assert_eq!(DownloadVm::resumed_message(4), "Resumed 4 queued downloads");

    // Batch Remove counts only downloaded selected roms.
    vm.set_downloaded([1, 2]);
    vm.set_selected_ids(vec![2, 3]);
    assert_eq!(vm.removable_ids(), vec![2]);
    assert_eq!(vm.remove_label(), "Remove (1)");
    vm.apply(&E::ItemFinished {
        rom_id: 3,
        path: PathBuf::from("/r/x"),
    });
    assert_eq!(vm.removable_ids(), vec![2, 3]);
    vm.mark_removed(&[2, 3]);
    assert!(!vm.remove_visible());
}

#[test]
fn fake_service_events_drive_vm_and_cancel_stops_batch() {
    let svc = Arc::new(FakeDownloads::default());
    svc.fail_ids.lock().unwrap().insert(2);
    let (sink, rx) = channel();
    let roms: Vec<_> = sample_roms().into_iter().take(3).collect();

    let summary = fetch(&*svc, roms.clone(), &sink, &CancelToken::new());
    assert_eq!((summary.completed, summary.failed, summary.cancelled), (2, 1, false));
    let mut vm = DownloadVm::new();
    vm.set_selected_ids(vec![1, 2, 3]);
    for ev in rx.drain() {
        if let AppEvent::Download(d) = ev {
            vm.apply(&d);
        }
    }
    assert!(!vm.is_running());
    assert_eq!(result(&vm), ("1 failed, 2 downloaded".into(), true));

    // Pre-cancelled: nothing runs, batch still finishes (cancelled, no error).
    let cancel = CancelToken::new();
    cancel.cancel();
    let summary = fetch(&*svc, roms, &sink, &cancel);
    assert!(summary.cancelled);
    assert_eq!(summary.completed, 0);
    let mut saw_item = false;
    for ev in rx.drain() {
        if let AppEvent::Download(d) = ev {
            saw_item |= matches!(d, E::ItemStarted { .. } | E::ItemFailed { .. });
            vm.apply(&d);
        }
    }
    assert!(!saw_item);
    assert_eq!(result(&vm), ("Download cancelled".into(), false));
}

#[test]
fn the_running_batch_does_not_count_as_queued() {
    use romhop_ui_model::QueueEvent;
    let mut vm = DownloadVm::new();
    // The queue holds the batch itself until each item settles.
    vm.apply_queue(&QueueEvent::Changed {
        pending: 2,
        update_queued: false,
    });
    vm.apply(&E::BatchStarted { total: 2 });
    assert_eq!(vm.numbers(80), "");
}

/// Queue `roms` and run the queue, as the footer does.
fn fetch(svc: &dyn DownloadService, roms: Vec<Rom>, sink: &EventSink, cancel: &CancelToken) -> DownloadSummary {
    svc.enqueue(roms, sink);
    svc.run_queue(sink, cancel)
}

#[test]
fn cancel_covers_one_game_and_is_offered_again_for_the_next() {
    let mut vm = DownloadVm::new();
    let queued = |pending| romhop_ui_model::QueueEvent::Changed {
        pending,
        update_queued: false,
    };
    vm.apply_queue(&queued(2));
    vm.apply(&E::BatchStarted { total: 2 });
    assert!(vm.cancel_all_visible(), "Cancel only drops one of the two");
    assert_eq!(vm.current_id(), None);
    started(&mut vm, "A", 1, 2);
    assert_eq!(vm.current_id(), Some(1));
    assert!(vm.request_cancel());
    vm.apply_queue(&queued(1));
    started(&mut vm, "B", 2, 2);
    assert!(vm.can_cancel());
    assert!(!vm.cancel_all_visible(), "Cancel does the same for the last game");
}
