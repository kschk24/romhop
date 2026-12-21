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
    svc.settings.set_token(&result.token).unwrap();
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
    bar.set_selection(gallery.selection_count());
    assert!(bar.can_start());
    svc.downloads
        .download(gallery.selected_roms(), &sink, &CancelToken::new());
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
    assert!(
        bar.status_label().contains("2"),
        "summary after batch: {}",
        bar.status_label()
    );
    gallery.set_filter(GalleryFilter::default());
    let ribbons: Vec<i64> = gallery
        .visible()
        .iter()
        .filter(|t| t.downloaded)
        .map(|t| t.rom.id)
        .collect();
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
