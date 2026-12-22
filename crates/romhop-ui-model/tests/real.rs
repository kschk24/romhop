//! Real (core-backed) services against a local tiny_http RomM. Temp dirs only; the token store is in memory.
use std::sync::Arc;
use std::thread;

use romhop_core::{CancelToken, Rom};
use romhop_ui_model::real::{MemoryTokens, RealPaths, TokenStore, services_with};
use romhop_ui_model::services::{DownloadService, DownloadSummary};
use romhop_ui_model::{AppEvent, AppServices, DownloadEvent, EventSink, channel};

const ROM_BYTES: &[u8] = b"GBROMDATA";

fn item(id: i64) -> String {
    format!(
        r#"{{"id":{id},"name":"Game {id}","platform_slug":"gb","platform_name":"Game Boy","fs_name":"Game {id}.gb","fs_name_no_ext":"Game {id}","files":[{{"file_name":"Game {id}.gb"}}],"has_multiple_files":false,"url_cover":"/cover/{id}"}}"#
    )
}

/// 150 roms (two pages). Token "good" is accepted, anything else gets 401.
fn fake_romm() -> String {
    let server = tiny_http::Server::http("127.0.0.1:0").unwrap();
    let base = format!("http://{}", server.server_addr().to_ip().unwrap());
    thread::spawn(move || {
        for req in server.incoming_requests() {
            let url = req.url().to_string();
            let authed = req
                .headers()
                .iter()
                .any(|h| h.field.equiv("Authorization") && h.value.as_str() == "Bearer good");
            if !authed {
                let _ = req.respond(tiny_http::Response::empty(401));
            } else if url.starts_with("/api/roms/1/content/") {
                let _ = req.respond(tiny_http::Response::from_data(ROM_BYTES.to_vec()));
            } else if url.starts_with("/api/roms/1") && !url.contains('?') {
                let body = r#"{"summary":"Sum","first_release_date_string":"1989-07-31","genres":[{"name":"Puzzle"},"Casual"],"fs_size_bytes":9}"#;
                let _ = req.respond(tiny_http::Response::from_string(body));
            } else if url.starts_with("/api/roms") {
                let offset: usize = url
                    .split("offset=")
                    .nth(1)
                    .and_then(|s| s.split('&').next())
                    .and_then(|s| s.parse().ok())
                    .unwrap_or(0);
                let items: Vec<String> = (offset..150.min(offset + 100)).map(|i| item(i as i64 + 1)).collect();
                let body = format!(r#"{{"items":[{}],"total":150}}"#, items.join(","));
                let _ = req.respond(tiny_http::Response::from_string(body));
            } else if url.starts_with("/api/platforms") {
                let _ = req.respond(tiny_http::Response::from_string("[]"));
            } else if url.starts_with("/cover/") {
                let _ = req.respond(tiny_http::Response::from_data(b"IMG".to_vec()));
            } else {
                let _ = req.respond(tiny_http::Response::empty(404));
            }
        }
    });
    base
}

struct Env {
    dir: tempfile::TempDir,
    paths: RealPaths,
    svc: AppServices,
}

fn env(token: Option<&str>) -> Env {
    let dir = tempfile::tempdir().unwrap();
    let paths = RealPaths {
        settings_path: dir.path().join("config/settings.ini"),
        mapping_cache_path: dir.path().join("data/mapping_cache.json"),
        platform_names_path: dir.path().join("data/platform_names.json"),
        cache_dir: dir.path().join("cache"),
        log_dir: Default::default(),
    };
    let svc = services_with(paths.clone(), Arc::new(MemoryTokens::new(token)));
    Env { dir, paths, svc }
}

fn configure(e: &Env, url: &str) {
    let mut s = e.svc.settings.load();
    s.romm_url = url.into();
    s.roms_root = e.dir.path().join("roms");
    s.saves_dir = e.dir.path().join("saves");
    s.states_dir = e.dir.path().join("states");
    std::fs::create_dir_all(&s.roms_root).unwrap();
    e.svc.settings.save(&s).unwrap();
}

#[test]
fn settings_roundtrip_keeps_token_out_of_the_ini() {
    let e = env(None);
    assert!(!e.svc.settings.has_token());
    configure(&e, "http://romm.example");
    let loaded_for_token = e.svc.settings.load();
    e.svc
        .settings
        .save_connection(&loaded_for_token, Some("secret-token"))
        .unwrap();
    assert!(e.svc.settings.has_token());
    let loaded = e.svc.settings.load();
    assert_eq!(loaded.romm_url, "http://romm.example");
    let ini = std::fs::read_to_string(&e.paths.settings_path).unwrap();
    assert!(ini.contains("http://romm.example"));
    assert!(!ini.contains("secret-token"));
}

/// A keyring that refuses every write.
struct BrokenTokens;

impl TokenStore for BrokenTokens {
    fn get(&self) -> Option<String> {
        None
    }
    fn set(&self, _token: &str) -> Result<(), romhop_core::Error> {
        Err(romhop_core::Error::Keyring("locked".into()))
    }
}

#[test]
fn failing_token_store_leaves_the_ini_untouched() {
    let e = env(None);
    configure(&e, "http://old.example");
    let before = std::fs::read_to_string(&e.paths.settings_path).unwrap();
    let svc = services_with(e.paths.clone(), Arc::new(BrokenTokens));
    let mut s = svc.settings.load();
    s.romm_url = "http://new.example".into();
    let err = svc.settings.save_connection(&s, Some("rmm_x")).unwrap_err();
    assert!(err.0.contains("locked"), "{err}");
    assert_eq!(std::fs::read_to_string(&e.paths.settings_path).unwrap(), before);
    // Blank token: nothing to store, the URL is saved.
    svc.settings.save_connection(&s, None).unwrap();
    assert_eq!(svc.settings.load().romm_url, "http://new.example");
}

#[test]
fn test_connection_ok_401_and_refused() {
    let base = fake_romm();
    let e = env(Some("good"));
    e.svc.settings.test_connection(&base, "good").unwrap();
    // Empty token = stored one.
    e.svc.settings.test_connection(&base, "").unwrap();
    let err = e.svc.settings.test_connection(&base, "bad").unwrap_err();
    assert!(err.0.contains("rejected the token"), "{err}");
    // Closed port: nothing listens there.
    let closed = {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        format!("http://{}", l.local_addr().unwrap())
    };
    let err = e.svc.settings.test_connection(&closed, "good").unwrap_err();
    assert!(err.0.contains("Could not reach 127.0.0.1"), "{err}");
}

#[test]
fn library_lists_all_pages_and_caches_covers_and_names() {
    let base = fake_romm();
    let e = env(Some("good"));
    configure(&e, &base);
    let roms = e.svc.library.list_roms().unwrap();
    assert_eq!(roms.len(), 150);
    assert_eq!(e.svc.library.platform_name("gb"), "Game Boy");
    assert_eq!(e.svc.library.platform_name("zzz"), "zzz");

    let rom = &roms[0];
    assert_eq!(e.svc.library.cover_bytes(rom).unwrap().unwrap(), b"IMG");
    assert!(e.paths.cache_dir.join("covers/1.img").exists());
    let no_cover = Rom {
        url_cover: None,
        ..rom.clone()
    };
    assert_eq!(e.svc.library.cover_bytes(&no_cover).unwrap(), None);

    let d = e.svc.library.rom_detail(rom).unwrap();
    assert_eq!(d.summary.as_deref(), Some("Sum"));
    assert_eq!(d.release_year, Some(1989));
    assert_eq!(d.genres, ["Puzzle", "Casual"]);
    assert_eq!(d.size_bytes, Some(9));
    assert_eq!(d.romm_url, format!("{base}/rom/1"));
    assert_eq!(d.local_dir, None);
}

#[test]
fn library_without_token_says_so() {
    let e = env(None);
    configure(&e, "http://127.0.0.1:1");
    let err = e.svc.library.list_roms().unwrap_err();
    assert!(err.0.contains("No API token"), "{err}");
}

#[test]
fn download_emits_batch_events_writes_file_and_marks_downloaded() {
    let base = fake_romm();
    let e = env(Some("good"));
    configure(&e, &base);
    let roms = e.svc.library.list_roms().unwrap();
    let (sink, rx) = channel();
    let sum = fetch(&*e.svc.downloads, vec![roms[0].clone()], &sink, &CancelToken::new());
    assert_eq!((sum.completed, sum.failed, sum.cancelled), (1, 0, false));

    let events = rx.drain();
    assert!(matches!(
        events.iter().find(|ev| matches!(ev, AppEvent::Download(_))),
        Some(AppEvent::Download(DownloadEvent::BatchStarted { total: 1 }))
    ));
    assert!(matches!(
        events.last(),
        Some(AppEvent::Download(DownloadEvent::BatchFinished {
            completed: 1,
            skipped: 0,
            failed: 0,
            cancelled: false
        }))
    ));
    let path = events
        .iter()
        .find_map(|ev| match ev {
            AppEvent::Download(DownloadEvent::ItemFinished { path, .. }) => Some(path.clone()),
            _ => None,
        })
        .expect("ItemFinished");
    assert_eq!(std::fs::read(&path).unwrap(), ROM_BYTES);
    assert!(
        events
            .iter()
            .any(|ev| matches!(ev, AppEvent::Download(DownloadEvent::Progress { .. })))
    );

    assert!(e.svc.library.downloaded_ids(&roms).contains(&1));
    let d = e.svc.library.rom_detail(&roms[0]).unwrap();
    assert_eq!(d.local_dir.as_deref(), path.parent());
}

#[test]
fn download_skips_already_local_game_and_maps_it() {
    let base = fake_romm();
    let e = env(Some("good"));
    configure(&e, &base);
    let roms = e.svc.library.list_roms().unwrap();
    // Game 1 is already in the ES-DE layout with different content than the server would send.
    let local = e.dir.path().join("roms/gb/Game 1.gb");
    std::fs::create_dir_all(local.parent().unwrap()).unwrap();
    std::fs::write(&local, b"MY OWN COPY").unwrap();

    let (sink, rx) = channel();
    let sum = fetch(
        &*e.svc.downloads,
        vec![roms[0].clone(), roms[1].clone()],
        &sink,
        &CancelToken::new(),
    );
    assert_eq!(
        (sum.completed, sum.skipped, sum.failed, sum.cancelled),
        (1, 1, 0, false)
    );
    assert_eq!(
        std::fs::read(&local).unwrap(),
        b"MY OWN COPY",
        "must not be overwritten"
    );

    let events = rx.drain();
    assert!(events.iter().any(|ev| matches!(
        ev,
        AppEvent::Download(DownloadEvent::ItemFinished { rom_id: 1, path }) if *path == local
    )));
    assert!(matches!(
        events.last(),
        Some(AppEvent::Download(DownloadEvent::BatchFinished {
            completed: 1,
            skipped: 1,
            failed: 0,
            cancelled: false
        }))
    ));
    assert!(e.svc.library.downloaded_ids(&roms).contains(&1), "mapped for save sync");
}

#[test]
fn a_cancelled_run_starts_no_batch() {
    let base = fake_romm();
    let e = env(Some("good"));
    configure(&e, &base);
    let roms = e.svc.library.list_roms().unwrap();
    let cancel = CancelToken::new();
    cancel.cancel();
    let (sink, rx) = channel();
    let sum = fetch(&*e.svc.downloads, roms[..2].to_vec(), &sink, &cancel);
    assert!(sum.cancelled);
    assert_eq!(sum.completed, 0);
    // Cancelled before anything ran: the games stay queued and no batch starts.
    assert_eq!(e.svc.downloads.queue_snapshot().pending, 2);
    assert!(!rx.drain().iter().any(|ev| matches!(ev, AppEvent::Download(_))));
}

#[test]
fn download_without_roms_root_fails_each_item_but_finishes_batch() {
    let base = fake_romm();
    let e = env(Some("good"));
    let mut s = e.svc.settings.load();
    s.romm_url = base;
    e.svc.settings.save(&s).unwrap();
    let rom = Rom {
        id: 1,
        name: "G".into(),
        platform_slug: "gb".into(),
        fs_name: "G.gb".into(),
        ..Rom::default()
    };
    let (sink, rx) = channel();
    let sum = fetch(&*e.svc.downloads, vec![rom], &sink, &CancelToken::new());
    assert_eq!(sum.failed, 1);
    let events = rx.drain();
    assert!(
        events
            .iter()
            .any(|ev| matches!(ev, AppEvent::Download(DownloadEvent::ItemFailed { .. })))
    );
    assert!(matches!(
        events.last(),
        Some(AppEvent::Download(DownloadEvent::BatchFinished { failed: 1, .. }))
    ));
}

#[test]
fn scan_summarises_matches_and_unmatched() {
    let base = fake_romm();
    let e = env(Some("good"));
    configure(&e, &base);
    let root = e.svc.settings.load().roms_root;
    std::fs::create_dir_all(root.join("gb")).unwrap();
    std::fs::write(root.join("gb/Game 1.gb"), b"x").unwrap();
    std::fs::write(root.join("gb/Homebrew.gb"), b"x").unwrap();
    let s = e.svc.scan.scan().unwrap();
    assert_eq!(s.matched, 1);
    assert_eq!(s.unmatched.len(), 1);
    assert_eq!(s.unmatched[0].game_name, "Homebrew.gb");
    assert!(e.paths.mapping_cache_path.exists());
}

#[test]
fn upload_candidates_lists_unmatched_games() {
    let base = fake_romm();
    let e = env(Some("good"));
    configure(&e, &base);
    let root = e.svc.settings.load().roms_root;
    std::fs::create_dir_all(root.join("gb")).unwrap();
    std::fs::write(root.join("gb/Homebrew.gb"), b"x").unwrap();
    // Own thread + timeout: a deadlock must fail the test, not hang the suite.
    let (tx, done) = std::sync::mpsc::channel();
    let svc = e.svc.clone();
    thread::spawn(move || tx.send(svc.upload.candidates()));
    let found = done
        .recv_timeout(std::time::Duration::from_secs(20))
        .expect("candidates() did not return")
        .unwrap();
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].game_name, "Homebrew.gb");
    assert_eq!(found[0].platform_slug, "gb");
    assert_eq!(found[0].platform_name, "Game Boy");
}

#[test]
fn update_check_is_none_and_install_errors() {
    let e = env(None);
    assert_eq!(e.svc.update.check(true).unwrap(), None);
    assert!(e.svc.update.restart().unwrap_err().0.contains("not implemented"));
}

#[test]
fn upload_without_interrupted_session_is_clean() {
    let e = env(None);
    assert_eq!(e.svc.upload.interrupted_session(), None);
    std::fs::create_dir_all(e.paths.mapping_cache_path.parent().unwrap()).unwrap();
    std::fs::write(
        e.paths.mapping_cache_path.with_file_name("upload_session.json"),
        r#"{"in_progress":true,"active_uploads":[]}"#,
    )
    .unwrap();
    assert!(e.svc.upload.interrupted_session().unwrap().contains("interrupted"));
    // Recovery cleared it.
    assert_eq!(e.svc.upload.interrupted_session(), None);
}

#[test]
fn sync_without_dirs_stops_with_error_and_runs_until_cancel_with_dirs() {
    use romhop_ui_model::{SyncEvent, SyncState};
    let base = fake_romm();
    let e = env(Some("good"));
    configure(&e, &base);
    let (sink, rx) = channel();
    e.svc.sync.run(&sink, &CancelToken::new());
    assert!(
        rx.drain()
            .iter()
            .any(|ev| matches!(ev, AppEvent::Sync(SyncEvent::Stopped { error: Some(_) })))
    );

    let s = e.svc.settings.load();
    std::fs::create_dir_all(&s.saves_dir).unwrap();
    let cancel = CancelToken::new();
    let svc = e.svc.clone();
    let (sink, rx) = channel();
    let c2 = cancel.clone();
    let h = thread::spawn(move || svc.sync.run(&sink, &c2));
    thread::sleep(std::time::Duration::from_millis(500));
    cancel.cancel();
    h.join().unwrap();
    let evs = rx.drain();
    assert!(
        evs.iter()
            .any(|ev| matches!(ev, AppEvent::Sync(SyncEvent::State(SyncState::Watching))))
    );
    assert!(matches!(
        evs.last(),
        Some(AppEvent::Sync(SyncEvent::Stopped { error: None }))
    ));
}

/// Queue `roms` and run the queue, as the footer does.
fn fetch(svc: &dyn DownloadService, roms: Vec<Rom>, sink: &EventSink, cancel: &CancelToken) -> DownloadSummary {
    svc.enqueue(roms, sink);
    svc.run_queue(sink, cancel)
}
