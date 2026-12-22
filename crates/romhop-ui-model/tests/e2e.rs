//! End-to-end flow over fakes and the real view-models (spec §11): setup wizard -> library ->
//! selection across platforms -> download events -> sync toggle. No window.
use std::time::{Duration, Instant};

use romhop_ui_model::fakes::Fakes;
use romhop_ui_model::vm::activity::ActivityVm;
use romhop_ui_model::vm::download::DownloadVm;
use romhop_ui_model::vm::gallery::{GalleryFilter, GalleryVm};
use romhop_ui_model::vm::sync::{StatusClass, SyncVm};
use romhop_ui_model::vm::wizard::{WizardPage, WizardVm, should_auto_launch};
use romhop_ui_model::{
    ActivityKind, AppEvent, CancelToken, DownloadEvent, EventReceiver, SyncEvent, SyncState, channel,
};

/// Drain until `pred` matches an event (2 s cap); returns everything drained.
fn drain_until(rx: &EventReceiver, pred: impl Fn(&AppEvent) -> bool) -> Vec<AppEvent> {
    let start = Instant::now();
    let mut all = Vec::new();
    loop {
        let batch = rx.drain();
        let hit = batch.iter().any(&pred);
        all.extend(batch);
        if hit {
            return all;
        }
        assert!(start.elapsed() < Duration::from_secs(2), "timed out; got {all:?}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn wizard_library_selection_download_sync() {
    let fakes = Fakes::unconfigured();
    let svc = fakes.services();

    // 1. Wizard auto-launches, Test gates Next, RetroArch detection fills paths, Finish saves.
    assert!(should_auto_launch(&svc.settings.load(), svc.settings.has_token()));
    let detected = svc.settings.detect_retroarch().expect("fake detects retroarch");
    let mut wiz = WizardVm::new(svc.settings.load(), Some(detected.clone()));
    assert_eq!(wiz.page(), WizardPage::Connection);
    wiz.set_url("http://romm.test");
    wiz.set_token("tok");
    assert!(!wiz.can_next(), "Next blocked until Test ok");
    wiz.test_started();
    wiz.test_finished(svc.settings.test_connection("http://romm.test", "tok").map_err(|e| e.0));
    assert!(wiz.can_next());
    wiz.next();
    assert_eq!(wiz.page(), WizardPage::Paths);
    // Defaults already name saves/states dirs, so detection fills them only via "Detect".
    wiz.apply_detect(detected.clone());
    assert_eq!(wiz.saves_dir(), &detected.saves_dir);
    assert_eq!(wiz.states_dir(), &detected.states_dir);
    wiz.set_roms_root("/tmp/romhop-fake/roms".into());
    assert!(wiz.can_next());
    wiz.next();
    assert_eq!(wiz.page(), WizardPage::Finish);
    wiz.set_scan(true);
    let result = wiz.finish().expect("finish on last page");
    assert_eq!(result.settings.romm_url, "http://romm.test");
    assert!(result.scan);
    svc.settings.save(&result.settings).unwrap();
    svc.settings
        .save_connection(&result.settings, Some(&result.token))
        .unwrap();
    assert!(!should_auto_launch(&svc.settings.load(), svc.settings.has_token()));

    // 2. Library loads; selection survives platform switches and spans platforms.
    let roms = svc.library.list_roms().unwrap();
    let downloaded = svc.library.downloaded_ids(&roms);
    let mut gallery = GalleryVm::new();
    gallery.set_roms(roms, downloaded);
    gallery.set_filter(GalleryFilter {
        platform: Some("snes".into()),
        ..GalleryFilter::default()
    });
    assert!(gallery.visible().iter().all(|t| t.rom.platform_slug == "snes"));
    gallery.toggle(1);
    gallery.set_filter(GalleryFilter {
        platform: Some("gba".into()),
        ..GalleryFilter::default()
    });
    gallery.toggle(4);
    assert!(gallery.is_selected(1), "selection kept across platform switch");
    let selected: Vec<i64> = gallery.selected_roms().iter().map(|r| r.id).collect();
    assert_eq!(selected, vec![1, 4]);

    // 3. Download the selection; events drive the bar, the ribbon and the activity log.
    let (sink, rx) = channel();
    let mut bar = DownloadVm::new();
    bar.set_selected_ids(gallery.selected_roms().iter().map(|r| r.id).collect());
    assert!(bar.can_start());
    svc.downloads.enqueue(gallery.selected_roms(), &sink);
    svc.downloads.run_queue(&sink, &CancelToken::new());
    let mut activity = ActivityVm::new();
    let mut saw_running = false;
    for ev in rx.drain() {
        match ev {
            AppEvent::Download(e) => {
                if let DownloadEvent::ItemFinished { rom_id, .. } = &e {
                    gallery.mark_downloaded(*rom_id);
                }
                bar.apply(&e);
                saw_running |= bar.is_running();
            }
            AppEvent::Activity(a) => activity.push(a),
            _ => {}
        }
    }
    assert!(saw_running);
    assert!(!bar.is_running());
    let summary = bar.result().expect("summary after batch").text;
    assert!(summary.contains('2'), "{summary}");
    gallery.set_filter(GalleryFilter::default());
    let mut ribbons: Vec<i64> = gallery
        .visible()
        .iter()
        .filter(|t| t.downloaded)
        .map(|t| t.rom.id)
        .collect();
    ribbons.sort_unstable(); // gallery order is Name A-Z, not id order
    assert_eq!(ribbons, vec![1, 4]);
    let done = activity
        .history()
        .iter()
        .filter(|a| a.kind == ActivityKind::DownloadDone)
        .count();
    assert_eq!(done, 2);

    // 4. Sync toggle starts and stops the service; the indicator follows its events.
    let mut sync = SyncVm::new(false);
    assert_eq!(sync.class(), StatusClass::Off);
    sync.set_enabled(true);
    let cancel = CancelToken::new();
    let (svc2, sink2, cancel2) = (svc.sync.clone(), sink.clone(), cancel.clone());
    let worker = std::thread::spawn(move || svc2.run(&sink2, &cancel2));
    for ev in drain_until(&rx, |e| {
        matches!(e, AppEvent::Sync(SyncEvent::State(SyncState::Watching)))
    }) {
        if let AppEvent::Sync(e) = ev {
            sync.apply(&e);
        }
    }
    assert_eq!(sync.state(), SyncState::Watching);
    assert_eq!(sync.class(), StatusClass::Ok);
    sync.set_enabled(false);
    cancel.cancel();
    worker.join().unwrap();
    for ev in drain_until(&rx, |e| matches!(e, AppEvent::Sync(SyncEvent::Stopped { .. }))) {
        if let AppEvent::Sync(e) = ev {
            sync.apply(&e);
        }
    }
    assert_eq!(sync.state(), SyncState::Off);
    assert!(!sync.enabled());
}

// ---- rust-gui-p3: queue, remove, sort, busy, scan picker, lamp, tray (fakes + real view-models) ----

use romhop_ui_model::vm::busy::{self, BusyState};
use romhop_ui_model::vm::connection::lamp_class;
use romhop_ui_model::vm::gallery::SortOrder;
use romhop_ui_model::vm::remove::{ConfirmTier, RemoveVm};
use romhop_ui_model::vm::scan::ScanVm;
use romhop_ui_model::vm::tray::{TrayAction, action_events};
use romhop_ui_model::{ConnectionState, QueueEvent, Rom, UnmatchedGame};

fn rom(id: i64, name: &str) -> Rom {
    Rom {
        id,
        name: name.into(),
        platform_slug: "snes".into(),
        ..Rom::default()
    }
}

#[test]
fn queue_runs_to_the_update_barrier_and_reports_it() {
    let fakes = Fakes::new();
    let svc = fakes.services();
    let (tx, rx) = channel();
    svc.downloads.enqueue(vec![rom(1, "A"), rom(2, "B")], &tx);
    svc.downloads.enqueue_update(&tx);
    let snap = svc.downloads.queue_snapshot();
    assert_eq!((snap.pending, snap.update_queued), (2, true));
    let summary = svc.downloads.run_queue(&tx, &CancelToken::new());
    assert_eq!(summary.completed, 2);
    let events = rx.drain();
    assert!(
        events
            .iter()
            .any(|e| matches!(e, AppEvent::Queue(QueueEvent::UpdateBarrierReached)))
    );
    assert_eq!(svc.downloads.queue_snapshot().pending, 0);
}

#[test]
fn removing_a_game_needs_the_strong_confirm_only_when_it_is_gone_from_the_server() {
    let on_server = rom(1, "Here");
    let gone = Rom {
        missing_from_fs: true,
        ..rom(2, "Gone")
    };
    let vm = RemoveVm::new(vec![on_server.clone()]);
    assert_eq!(vm.tier(), ConfirmTier::Simple);
    assert!(vm.can_confirm());
    assert!(!vm.delete_saves(), "saves stay unless opted in");

    let mut vm = RemoveVm::new(vec![on_server.clone(), gone]);
    assert_eq!(vm.tier(), ConfirmTier::Strong);
    assert!(!vm.can_confirm());
    vm.set_understood(true);
    assert!(vm.can_confirm());

    let fakes = Fakes::new();
    let svc = fakes.services();
    let out = svc.library.remove_local(&[on_server], false).unwrap();
    assert_eq!(out.games_removed, 1);
    assert_eq!(*fakes.library.removed.lock().unwrap(), vec![(1, false)]);
}

#[test]
fn gallery_sorts_by_size_and_release_year() {
    let mut a = rom(1, "Alpha");
    a.fs_size_bytes = Some(10);
    a.release_year = Some(1995);
    let mut b = rom(2, "Bravo");
    b.fs_size_bytes = Some(900);
    b.release_year = Some(2001);
    let c = rom(3, "Charlie"); // sizes and year unknown: last
    let mut vm = GalleryVm::new();
    vm.set_roms(vec![a, b, c], []);
    let order = |vm: &GalleryVm| vm.visible().iter().map(|t| t.rom.id).collect::<Vec<_>>();
    assert_eq!(order(&vm), vec![1, 2, 3]);
    vm.set_sort(SortOrder::FileSize);
    assert_eq!(order(&vm), vec![2, 1, 3]);
    vm.set_sort(SortOrder::ReleaseYear);
    assert_eq!(order(&vm), vec![2, 1, 3]);
    vm.set_sort(SortOrder::NameDesc);
    assert_eq!(order(&vm), vec![3, 2, 1]);
}

#[test]
fn busy_state_never_shows_the_empty_state_while_working() {
    assert_eq!(busy::select(true, false, false, None), BusyState::Loaded);
    assert_eq!(busy::select(true, true, false, None), BusyState::Loading);
    assert_eq!(busy::select(true, true, true, None), BusyState::Scanning);
    assert_eq!(busy::select(false, false, false, None), BusyState::NotConfigured);
    assert_eq!(busy::label(&BusyState::Scanning), Some("Scan running…"));
    assert_eq!(busy::label(&BusyState::Loaded), None);
}

#[test]
fn scan_dialog_picker_feeds_the_upload_path() {
    let game = |n: &str| UnmatchedGame {
        game_name: n.into(),
        system: "snes".into(),
        platform_slug: "snes".into(),
    };
    let mut vm = ScanVm::new(romhop_ui_model::ScanSummary {
        matched: 1,
        unmatched: vec![game("Zed"), game("Abe")],
        collisions: 2,
    });
    assert!(vm.collisions_text().is_some());
    assert!(vm.unmatched_line(0).contains("snes"));
    vm.select_all();
    let picked = vm.selected_candidates();
    assert_eq!(
        picked.iter().map(|c| c.game_name.as_str()).collect::<Vec<_>>(),
        ["Abe", "Zed"]
    );
}

#[test]
fn lamp_and_tray_map_state_to_actions() {
    use romhop_ui_model::vm::sync::StatusClass;
    assert_eq!(lamp_class(&ConnectionState::Ok), StatusClass::Ok);
    assert_eq!(lamp_class(&ConnectionState::Error("x".into())), StatusClass::Error);
    let evs = action_events(TrayAction::ToggleSync, true);
    assert!(evs.iter().any(|e| matches!(e, AppEvent::SyncToggleRequested(false))));
}
