use std::collections::BTreeSet;
use std::io::Cursor;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use romhop_core::CancelToken;
use romhop_core::mapping_cache::{MappingCache, RomEntry};
use romhop_core::romm_client::RommClient;
use romhop_core::sync_watch::{SyncEvent, WatchOptions, watch_and_push};

/// Cache with two roms sharing the basename `game`, on different systems: a save named `game` is ambiguous
/// unless its core maps to one of them. Such saves reach `on_ambiguous` without any upload.
fn ambiguous_cache(dir: &std::path::Path) -> MappingCache {
    let mut cache = MappingCache::load(&dir.join("cache.json")).unwrap();
    for (rom_id, system) in [(1, "snes"), (2, "gba")] {
        cache.add(RomEntry {
            rom_id,
            system: system.to_string(),
            game_name: "Game".to_string(),
            candidate_basenames: BTreeSet::from(["game".to_string()]),
        });
    }
    cache
}

fn opts() -> WatchOptions {
    WatchOptions {
        debounce: Duration::ZERO,
        core_overrides: Default::default(),
    }
}

fn client() -> RommClient {
    // Never contacted: every file in these tests is ambiguous or unmatched, so no upload happens.
    RommClient::new("http://127.0.0.1:1", "token")
}

#[test]
fn no_existing_dir_returns_at_once() {
    let dir = tempfile::tempdir().unwrap();
    let cache = ambiguous_cache(dir.path());
    let mut events = Vec::new();
    let result = watch_and_push(
        &[dir.path().join("missing")],
        &cache,
        &client(),
        &opts(),
        &CancelToken::new(),
        &mut |e| events.push(e),
    );
    assert!(result.is_ok());
    assert!(events.is_empty());
}

#[test]
fn existing_files_are_not_pushed_at_startup_only_new_ones_are() {
    let dir = tempfile::tempdir().unwrap();
    let saves = dir.path().join("saves");
    let core = saves.join("nonexistent_core_xyz");
    std::fs::create_dir_all(&core).unwrap();
    let first = core.join("game.srm");
    std::fs::write(&first, b"old").unwrap();
    let second = core.join("game.state1");
    let cache = ambiguous_cache(dir.path());
    let cancel = CancelToken::new();
    let mut ambiguous_paths: Vec<PathBuf> = Vec::new();
    let result = std::thread::scope(|s| {
        let stopper = cancel.clone();
        let target = second.clone();
        s.spawn(move || {
            // Let the watcher start and sit idle: the pre-existing `game.srm` must stay silent.
            std::thread::sleep(Duration::from_millis(800));
            std::fs::write(&target, b"new").unwrap();
            std::thread::sleep(Duration::from_millis(1200));
            stopper.cancel();
        });
        watch_and_push(
            std::slice::from_ref(&saves),
            &cache,
            &client(),
            &opts(),
            &cancel,
            &mut |event| {
                if let SyncEvent::Ambiguous { path, .. } = event {
                    ambiguous_paths.push(path);
                }
            },
        )
    });
    assert!(result.is_ok());
    // Several fs events per write are fine; the point is `game.srm` never shows up.
    ambiguous_paths.dedup();
    assert_eq!(ambiguous_paths, vec![second]);
}

/// Fake RomM: 200 for every request, records `METHOD path`. Stops when the returned flag is set.
fn counting_romm() -> (String, Arc<Mutex<Vec<String>>>) {
    let server = tiny_http::Server::http("127.0.0.1:0").unwrap();
    let base = format!("http://{}", server.server_addr().to_ip().unwrap());
    let log = Arc::new(Mutex::new(Vec::new()));
    let seen = log.clone();
    std::thread::spawn(move || {
        while let Ok(req) = server.recv() {
            seen.lock()
                .unwrap()
                .push(format!("{} {}", req.method(), req.url()));
            let _ = req.respond(tiny_http::Response::new(
                tiny_http::StatusCode(200),
                vec![],
                Cursor::new(Vec::new()),
                None,
                None,
            ));
        }
    });
    (base, log)
}

#[test]
fn no_startup_push_then_changed_file_pushed_once_and_same_content_skipped() {
    let dir = tempfile::tempdir().unwrap();
    let saves = dir.path().join("saves");
    let core = saves.join("some_core");
    std::fs::create_dir_all(&core).unwrap();
    let file = core.join("game.srm");
    std::fs::write(&file, b"old").unwrap();
    let mut cache = MappingCache::load(&dir.path().join("cache.json")).unwrap();
    cache.add(RomEntry {
        rom_id: 7,
        system: "snes".to_string(),
        game_name: "Game".to_string(),
        candidate_basenames: BTreeSet::from(["game".to_string()]),
    });
    let (base, log) = counting_romm();
    let client = RommClient::new(&base, "token");
    let cancel = CancelToken::new();
    let mut pushed = 0;
    let log_probe = log.clone();
    let result = std::thread::scope(|s| {
        let stopper = cancel.clone();
        let target = file.clone();
        s.spawn(move || {
            std::thread::sleep(Duration::from_millis(800));
            assert!(log_probe.lock().unwrap().is_empty(), "pushed at startup");
            std::fs::write(&target, b"new").unwrap();
            std::thread::sleep(Duration::from_millis(1200));
            // Same content again: digest matches, no second upload.
            std::fs::write(&target, b"new").unwrap();
            std::thread::sleep(Duration::from_millis(1200));
            stopper.cancel();
        });
        watch_and_push(
            std::slice::from_ref(&saves),
            &cache,
            &client,
            // Debounce merges create+write events, so the empty just-created file is not uploaded.
            &WatchOptions {
                debounce: Duration::from_millis(300),
                core_overrides: Default::default(),
            },
            &cancel,
            &mut |event| {
                if let SyncEvent::Pushed { .. } = event {
                    pushed += 1;
                }
            },
        )
    });
    assert!(result.is_ok());
    assert_eq!(pushed, 1);
    assert_eq!(log.lock().unwrap().len(), 1, "{:?}", log.lock().unwrap());
}

#[test]
fn cancel_stops_idle_watch() {
    let dir = tempfile::tempdir().unwrap();
    let saves = dir.path().join("saves");
    std::fs::create_dir_all(&saves).unwrap();
    let cache = ambiguous_cache(dir.path());
    let cancel = CancelToken::new();
    let stopper = cancel.clone();
    std::thread::scope(|s| {
        s.spawn(move || stopper.cancel());
        let result = watch_and_push(
            &[saves],
            &cache,
            &client(),
            &opts(),
            &cancel,
            &mut |_| {},
        );
        assert!(result.is_ok());
    });
}
