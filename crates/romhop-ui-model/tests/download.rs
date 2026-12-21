//! Download bar rules, ported from Python test_gui_app.py / test_gui_workers.py download cases.
use std::path::PathBuf;
use std::sync::Arc;

use romhop_ui_model::fakes::{FakeDownloads, sample_roms};
use romhop_ui_model::vm::download::DownloadVm;
use romhop_ui_model::{AppEvent, CancelToken, DownloadEvent as E, DownloadService, channel};

fn started(vm: &mut DownloadVm, name: &str, index: usize, total: usize) {
    vm.apply(&E::ItemStarted {
        rom_id: index as i64,
        name: name.into(),
        index,
        total,
    });
}

#[test]
fn button_and_cancel_follow_selection_and_batch() {
    let mut vm = DownloadVm::new();
    assert!(!vm.can_start());
    assert_eq!(vm.button_label(), "Download (0)");
    assert!(!vm.cancel_visible()); // hidden when idle

    vm.set_selection(3);
    assert!(vm.can_start());
    assert_eq!(vm.button_label(), "Download (3)");

    assert!(vm.begin());
    assert!(!vm.begin()); // no second batch while one runs
    vm.apply(&E::BatchStarted { total: 3 });
    assert!(vm.is_running());
    assert!(!vm.can_start());
    assert_eq!(vm.button_label(), "Downloading…");
    assert!(vm.cancel_visible());
    assert_eq!(vm.cancel_label(), "Cancel");

    assert!(vm.request_cancel());
    assert!(!vm.request_cancel());
    assert!(!vm.can_cancel());
    assert_eq!(vm.cancel_label(), "Cancelling…");

    vm.apply(&E::BatchFinished {
        completed: 0,
        skipped: 0,
        failed: 0,
        cancelled: true,
    });
    assert!(!vm.is_running());
    assert!(!vm.cancel_visible()); // hidden again after the batch
    assert!(vm.can_start());
    assert_eq!(vm.status_label(), "Cancelled");
}

#[test]
fn progress_label_shows_position_bytes_and_speed() {
    let mut vm = DownloadVm::new();
    vm.apply(&E::BatchStarted { total: 5 });
    started(&mut vm, "Sonic", 2, 5);
    assert!(vm.status_label().contains("2/5"));
    assert!(vm.status_label().contains("Sonic"));
    assert_eq!(vm.progress_permille(), 0);

    vm.apply(&E::Progress {
        rom_id: 2,
        done: 50,
        total: Some(100),
        bytes_per_sec: 2048.0,
    });
    assert_eq!(vm.progress_permille(), 500);
    assert_eq!(vm.status_label(), "2/5 Sonic — 50 B / 100 B · 2.0 KB/s");

    // Unknown size: bytes so far only, bar busy.
    vm.apply(&E::Progress {
        rom_id: 2,
        done: 1536,
        total: None,
        bytes_per_sec: 0.0,
    });
    assert_eq!(vm.progress_permille(), 0);
    assert_eq!(vm.status_label(), "2/5 Sonic — 1.5 KB · 0 B/s");

    vm.apply(&E::ItemFinished {
        rom_id: 2,
        path: PathBuf::from("/r/Sonic.md"),
    });
    assert_eq!(vm.progress_permille(), 1000);
}

#[test]
fn progress_survives_files_over_u32() {
    let mut vm = DownloadVm::new();
    vm.apply(&E::BatchStarted { total: 1 });
    started(&mut vm, "Bravely Default", 1, 1);
    let big: u64 = 4_294_967_295;
    vm.apply(&E::Progress {
        rom_id: 1,
        done: big / 2,
        total: Some(big),
        bytes_per_sec: 5_000_000.0,
    });
    assert_eq!(vm.progress_permille(), 499);
    let txt = vm.status_label();
    assert!(txt.contains("2.0 GB / 4.0 GB"), "{txt}");
    assert!(txt.contains("MB/s"), "{txt}");
    // Even a 20 TB total stays within the scale.
    vm.apply(&E::Progress {
        rom_id: 1,
        done: u64::MAX,
        total: Some(u64::MAX),
        bytes_per_sec: 1.0,
    });
    assert_eq!(vm.progress_permille(), 1000);
}

#[test]
fn item_error_shows_in_download_area_and_summary_counts_it() {
    let mut vm = DownloadVm::new();
    vm.apply(&E::BatchStarted { total: 2 });
    started(&mut vm, "Animal Crossing", 1, 2);
    vm.apply(&E::ItemFailed {
        rom_id: 1,
        message: "no downloadable files (id 1) — rescan in RomM".into(),
    });
    let txt = vm.status_label();
    assert!(txt.starts_with("Failed: Animal Crossing"), "{txt}");
    assert!(txt.to_lowercase().contains("rescan"));
    assert!(vm.is_running()); // batch goes on

    vm.apply(&E::BatchFinished {
        completed: 1,
        skipped: 0,
        failed: 1,
        cancelled: false,
    });
    assert_eq!(vm.status_label(), "Downloaded 1, 1 failed");
    vm.apply(&E::BatchStarted { total: 1 });
    vm.apply(&E::BatchFinished {
        completed: 1,
        skipped: 0,
        failed: 0,
        cancelled: false,
    });
    assert_eq!(vm.status_label(), "Downloaded 1");
    vm.apply(&E::BatchStarted { total: 2 });
    vm.apply(&E::BatchFinished {
        completed: 1,
        skipped: 1,
        failed: 0,
        cancelled: false,
    });
    assert_eq!(vm.status_label(), "Downloaded 1, 1 already local");
}

#[test]
fn fake_service_events_drive_vm_and_cancel_stops_batch() {
    let svc = Arc::new(FakeDownloads::default());
    svc.fail_ids.lock().unwrap().insert(2);
    let (sink, rx) = channel();
    let roms: Vec<_> = sample_roms().into_iter().take(3).collect();

    let summary = svc.download(roms.clone(), &sink, &CancelToken::new());
    assert_eq!((summary.completed, summary.failed, summary.cancelled), (2, 1, false));
    let mut vm = DownloadVm::new();
    vm.set_selection(3);
    for ev in rx.drain() {
        if let AppEvent::Download(d) = ev {
            vm.apply(&d);
        }
    }
    assert!(!vm.is_running());
    assert_eq!(vm.status_label(), "Downloaded 2, 1 failed");

    // Pre-cancelled: nothing runs, batch still finishes (cancelled, no error).
    let cancel = CancelToken::new();
    cancel.cancel();
    let summary = svc.download(roms, &sink, &cancel);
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
    assert_eq!(vm.status_label(), "Cancelled");
}

#[test]
fn queue_count_cancel_all_and_batch_remove() {
    use romhop_ui_model::QueueEvent;
    let mut vm = DownloadVm::new();
    assert_eq!(vm.queue_label(), "");
    assert!(!vm.cancel_all_visible());

    vm.apply_queue(&QueueEvent::Changed {
        pending: 3,
        update_queued: false,
    });
    assert_eq!(vm.queue_label(), "3 queued");
    assert!(vm.cancel_all_visible()); // queue alone, no batch running
    vm.apply_queue(&QueueEvent::Changed {
        pending: 3,
        update_queued: true,
    });
    assert_eq!(vm.queue_label(), "3 queued · update");
    vm.apply_queue(&QueueEvent::Changed {
        pending: 0,
        update_queued: true,
    });
    assert_eq!(vm.queue_label(), "Update queued");

    vm.apply(&E::BatchStarted { total: 2 });
    assert!(vm.request_cancel_all()); // running batch is told to stop
    assert_eq!(vm.queue_label(), "");
    assert!(vm.cancel_all_visible()); // batch still running until BatchFinished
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
