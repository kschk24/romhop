//! Real `DownloadService` queue (TASK-072.26) against a local tiny_http RomM. Temp dirs only.
use std::sync::Arc;
use std::thread;

use romhop_core::{CancelToken, Rom, library_cache};
use romhop_ui_model::real::{MemoryTokens, RealPaths, services_with};
use romhop_ui_model::{AppEvent, AppServices, DownloadEvent, QueueEvent, channel};

fn item(id: i64) -> String {
    format!(
        r#"{{"id":{id},"name":"Game {id}","platform_slug":"gb","platform_name":"Game Boy","fs_name":"Game {id}.gb","fs_name_no_ext":"Game {id}","files":[{{"file_name":"Game {id}.gb"}}],"has_multiple_files":false}}"#
    )
}

/// Roms 1 and 2 exist; 3 does not.
fn fake_romm() -> String {
    let server = tiny_http::Server::http("127.0.0.1:0").unwrap();
    let base = format!("http://{}", server.server_addr().to_ip().unwrap());
    thread::spawn(move || {
        for req in server.incoming_requests() {
            let url = req.url().to_string();
            if url.contains("/content/") {
                let _ = req.respond(tiny_http::Response::from_data(b"GBROMDATA".to_vec()));
            } else if url.starts_with("/api/roms") {
                let body = format!(r#"{{"items":[{},{}],"total":2}}"#, item(1), item(2));
                let _ = req.respond(tiny_http::Response::from_string(body));
            } else {
                let _ = req.respond(tiny_http::Response::empty(404));
            }
        }
    });
    base
}

fn rom(id: i64) -> Rom {
    Rom {
        id,
        name: format!("Game {id}"),
        platform_slug: "gb".into(),
        fs_name: format!("Game {id}.gb"),
        fs_name_no_ext: format!("Game {id}"),
        file_names: vec![format!("Game {id}.gb")],
        ..Rom::default()
    }
}

struct Env {
    dir: tempfile::TempDir,
    paths: RealPaths,
    svc: AppServices,
}

fn env(base: &str) -> Env {
    let dir = tempfile::tempdir().unwrap();
    let paths = RealPaths {
        settings_path: dir.path().join("config/settings.ini"),
        mapping_cache_path: dir.path().join("data/mapping_cache.json"),
        platform_names_path: dir.path().join("data/platform_names.json"),
        cache_dir: dir.path().join("cache"),
        log_dir: Default::default(),
    };
    let svc = services_with(paths.clone(), Arc::new(MemoryTokens::new(Some("good"))));
    let mut s = svc.settings.load();
    s.romm_url = base.into();
    s.roms_root = dir.path().join("roms");
    std::fs::create_dir_all(&s.roms_root).unwrap();
    svc.settings.save(&s).unwrap();
    Env { dir, paths, svc }
}

/// The same files behind new services, as after quitting the app.
fn restart(e: Env) -> Env {
    let svc = services_with(e.paths.clone(), Arc::new(MemoryTokens::new(Some("good"))));
    Env { svc, ..e }
}

fn queue_events(events: &[AppEvent]) -> Vec<QueueEvent> {
    events
        .iter()
        .filter_map(|e| match e {
            AppEvent::Queue(q) => Some(q.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn enqueue_persists_dedups_and_clear_empties() {
    let e = env("http://127.0.0.1:1");
    let (sink, rx) = channel();
    e.svc.downloads.enqueue(vec![rom(1), rom(2)], &sink);
    e.svc.downloads.enqueue(vec![rom(2)], &sink); // already queued
    e.svc.downloads.enqueue_update(&sink);
    e.svc.downloads.enqueue_update(&sink); // one barrier only
    let snap = e.svc.downloads.queue_snapshot();
    assert_eq!((snap.pending, snap.update_queued), (2, true));
    assert!(e.dir.path().join("data/download_queue.json").exists());
    assert_eq!(
        queue_events(&rx.drain()).last(),
        Some(&QueueEvent::Changed {
            pending: 2,
            update_queued: true
        })
    );

    // A second service on the same paths (= restart) sees the same queue.
    let again = services_with(e.paths.clone(), Arc::new(MemoryTokens::new(Some("good"))));
    assert_eq!(again.downloads.queue_snapshot(), snap);

    e.svc.downloads.clear_queue(&sink);
    assert_eq!(e.svc.downloads.queue_snapshot().pending, 0);
    assert!(!e.svc.downloads.queue_snapshot().update_queued);
}

#[test]
fn run_stops_at_barrier_keeps_later_items_and_restart_resumes_them() {
    let base = fake_romm();
    let e = env(&base);
    let (sink, rx) = channel();
    e.svc.downloads.enqueue(vec![rom(1)], &sink);
    e.svc.downloads.enqueue_update(&sink);
    e.svc.downloads.enqueue(vec![rom(2)], &sink);
    rx.drain();

    let sum = e.svc.downloads.run_queue(&sink, &CancelToken::new());
    assert_eq!((sum.completed, sum.failed), (1, 0));
    let q = queue_events(&rx.drain());
    // Queued this run: no "restored" toast. Barrier reached last.
    assert!(!q.iter().any(|ev| matches!(ev, QueueEvent::Restored { .. })));
    assert_eq!(q.last(), Some(&QueueEvent::UpdateBarrierReached));
    let snap = e.svc.downloads.queue_snapshot();
    assert_eq!((snap.pending, snap.update_queued), (1, false));
    assert!(e.dir.path().join("roms/gb/Game 1.gb").exists());
    assert!(!e.dir.path().join("roms/gb/Game 2.gb").exists());

    // Restart: queue inherited from disk, auto-resume reports it and finishes the rest.
    let again = services_with(e.paths.clone(), Arc::new(MemoryTokens::new(Some("good"))));
    let (sink2, rx2) = channel();
    let sum = again.downloads.run_queue(&sink2, &CancelToken::new());
    assert_eq!(sum.completed, 1);
    let events = rx2.drain();
    assert_eq!(queue_events(&events).first(), Some(&QueueEvent::Restored { count: 1 }));
    assert!(
        events
            .iter()
            .any(|ev| matches!(ev, AppEvent::Download(DownloadEvent::ItemFinished { rom_id: 2, .. })))
    );
    assert_eq!(again.downloads.queue_snapshot().pending, 0);
}

#[test]
fn failed_and_missing_items_leave_the_queue_and_connection_errors_keep_it() {
    let base = fake_romm();
    let e = env(&base);
    let (sink, rx) = channel();
    e.svc.downloads.enqueue(vec![rom(3), rom(1)], &sink); // 3 is not on the server
    // Only a queue from an earlier run is checked against the server's list.
    let e = restart(e);
    let sum = e.svc.downloads.run_queue(&sink, &CancelToken::new());
    assert_eq!((sum.completed, sum.failed), (1, 1));
    assert_eq!(e.svc.downloads.queue_snapshot().pending, 0);
    assert!(
        rx.drain()
            .iter()
            .any(|ev| matches!(ev, AppEvent::Download(DownloadEvent::ItemFailed { rom_id: 3, .. })))
    );

    // Server unreachable: nothing is dropped.
    let down = env("http://127.0.0.1:1");
    down.svc.downloads.enqueue(vec![rom(1)], &sink);
    let down = restart(down);
    let sum = down.svc.downloads.run_queue(&sink, &CancelToken::new());
    assert_eq!((sum.completed, sum.failed), (0, 0));
    assert_eq!(down.svc.downloads.queue_snapshot().pending, 1);

    // Cancelled before the run: nothing is dropped either.
    let cancel = CancelToken::new();
    cancel.cancel();
    let sum = down.svc.downloads.run_queue(&sink, &cancel);
    assert!(sum.cancelled);
    assert_eq!(down.svc.downloads.queue_snapshot().pending, 1);
}

#[test]
fn games_just_enqueued_download_without_listing_the_server() {
    // No list endpoint here: only downloads are served.
    let server = tiny_http::Server::http("127.0.0.1:0").unwrap();
    let base = format!("http://{}", server.server_addr().to_ip().unwrap());
    thread::spawn(move || {
        for req in server.incoming_requests() {
            let _ = if req.url().contains("/content/") {
                req.respond(tiny_http::Response::from_data(b"GBROMDATA".to_vec()))
            } else {
                req.respond(tiny_http::Response::empty(500))
            };
        }
    });
    let e = env(&base);
    let (sink, _rx) = channel();
    e.svc.downloads.enqueue(vec![rom(1)], &sink);
    let sum = e.svc.downloads.run_queue(&sink, &CancelToken::new());
    assert_eq!(sum.completed, 1);
    assert_eq!(e.svc.downloads.queue_snapshot().pending, 0);
}

#[test]
fn cancelling_the_running_game_moves_on_to_the_next_entry_and_then_the_update() {
    // The content of game 1 is held back until it has been cancelled.
    let server = tiny_http::Server::http("127.0.0.1:0").unwrap();
    let base = format!("http://{}", server.server_addr().to_ip().unwrap());
    let (asked, when_asked) = std::sync::mpsc::channel();
    let (go, when_go) = std::sync::mpsc::channel::<()>();
    thread::spawn(move || {
        for req in server.incoming_requests() {
            if req.url().starts_with("/api/roms/1/content/") {
                asked.send(()).unwrap();
                when_go.recv().unwrap();
            }
            let _ = req.respond(tiny_http::Response::from_data(b"GBROMDATA".to_vec()));
        }
    });
    let e = env(&base);
    let (sink, rx) = channel();
    e.svc.downloads.enqueue(vec![rom(1), rom(2)], &sink);
    e.svc.downloads.enqueue_update(&sink);
    let (svc, run_sink) = (e.svc.downloads.clone(), sink.clone());
    let run = thread::spawn(move || svc.run_queue(&run_sink, &CancelToken::new()));
    when_asked.recv().unwrap();
    e.svc.downloads.cancel_item(Some(1), &sink);
    go.send(()).unwrap();

    let sum = run.join().unwrap();
    assert_eq!((sum.completed, sum.cancelled), (1, false));
    assert!(!e.dir.path().join("roms/gb/Game 1.gb").exists());
    assert!(e.dir.path().join("roms/gb/Game 2.gb").exists());
    assert_eq!(
        queue_events(&rx.drain()).last(),
        Some(&QueueEvent::UpdateBarrierReached)
    );
}

#[test]
fn cancelling_the_only_game_reads_as_cancelled_and_the_update_starts() {
    let e = env("http://127.0.0.1:1");
    let (sink, rx) = channel();
    e.svc.downloads.enqueue(vec![rom(1)], &sink);
    e.svc.downloads.enqueue_update(&sink);
    // Without a game id yet ("Starting download…") the front of the queue is meant.
    e.svc.downloads.cancel_item(None, &sink);
    let snap = e.svc.downloads.queue_snapshot();
    assert_eq!((snap.pending, snap.update_queued), (0, true));
    e.svc.downloads.run_queue(&sink, &CancelToken::new());
    assert_eq!(
        queue_events(&rx.drain()).last(),
        Some(&QueueEvent::UpdateBarrierReached)
    );
}

/// Answers the ping and downloads, but fails the full library listing.
fn romm_without_listing() -> String {
    let server = tiny_http::Server::http("127.0.0.1:0").unwrap();
    let base = format!("http://{}", server.server_addr().to_ip().unwrap());
    thread::spawn(move || {
        for req in server.incoming_requests() {
            let url = req.url().to_string();
            if url.contains("/content/") {
                let _ = req.respond(tiny_http::Response::from_data(b"GBROMDATA".to_vec()));
            } else if url.contains("limit=1&") {
                let _ = req.respond(tiny_http::Response::from_string("{}"));
            } else {
                let _ = req.respond(tiny_http::Response::empty(500));
            }
        }
    });
    base
}

/// Queue game 1, keep a library list from the last launch, and quit.
fn queued_with_library_cache(base: &str) -> Env {
    let e = env(base);
    let (sink, _rx) = channel();
    e.svc.downloads.enqueue(vec![rom(1)], &sink);
    library_cache::save(&e.paths.cache_dir.join("library.json"), base, &[rom(1)]).unwrap();
    restart(e)
}

#[test]
fn a_restored_queue_starts_from_the_cached_library_without_listing_the_server() {
    let e = queued_with_library_cache(&romm_without_listing());
    let (sink, _rx) = channel();
    let sum = e.svc.downloads.run_queue(&sink, &CancelToken::new());
    assert_eq!((sum.completed, sum.failed), (1, 0));
    assert!(e.dir.path().join("roms/gb/Game 1.gb").exists());
}

#[test]
fn a_cached_library_does_not_empty_the_queue_while_the_server_is_offline() {
    let e = queued_with_library_cache("http://127.0.0.1:1");
    let (sink, _rx) = channel();
    e.svc.downloads.run_queue(&sink, &CancelToken::new());
    assert_eq!(e.svc.downloads.queue_snapshot().pending, 1);
}
