//! `download_batch`: local skip, cancel, failures. A tiny server counts hits per rom id.
use std::sync::{Arc, Mutex};

use romhop_core::cancel::CancelToken;
use romhop_core::config::{Settings, default_settings};
use romhop_core::download::{
    BatchEvent, BatchOptions, GameOptions, GameOutcome, download_batch, download_game, fixed_limit,
};
use romhop_core::mapping_cache::MappingCache;
use romhop_core::romm_client::RommClient;
use romhop_core::{Error, Rom};

/// Serves `/api/roms/<id>/content/...`: id 99 -> 404, others a tiny payload. Returns (url, content hits).
fn serve() -> (String, Arc<Mutex<Vec<i64>>>) {
    let server = tiny_http::Server::http("127.0.0.1:0").unwrap();
    let url = format!("http://{}", server.server_addr().to_ip().unwrap());
    let hits = Arc::new(Mutex::new(Vec::new()));
    let h = hits.clone();
    std::thread::spawn(move || {
        for req in server.incoming_requests() {
            let id: i64 = req
                .url()
                .strip_prefix("/api/roms/")
                .and_then(|r| r.split('/').next())
                .and_then(|n| n.parse().ok())
                .unwrap_or(-1);
            h.lock().unwrap().push(id);
            let _ = if id == 99 {
                req.respond(tiny_http::Response::empty(404))
            } else {
                req.respond(tiny_http::Response::from_data(b"ROMDATA".to_vec()))
            };
        }
    });
    (url, hits)
}

fn rom(id: i64, name: &str) -> Rom {
    Rom {
        id,
        name: name.into(),
        platform_slug: "gb".into(),
        fs_name: format!("{name}.gb"),
        fs_name_no_ext: name.into(),
        ..Default::default()
    }
}

struct Env {
    _dir: tempfile::TempDir,
    settings: Settings,
    cache: MappingCache,
    client: RommClient,
    hits: Arc<Mutex<Vec<i64>>>,
}

fn env() -> Env {
    let dir = tempfile::tempdir().unwrap();
    let roms_root = dir.path().join("roms");
    std::fs::create_dir_all(&roms_root).unwrap();
    let settings = Settings {
        roms_root,
        ..default_settings()
    };
    let cache = MappingCache::load(&dir.path().join("cache.json")).unwrap();
    let (url, hits) = serve();
    Env {
        _dir: dir,
        settings,
        cache,
        client: RommClient::new(&url, "tok"),
        hits,
    }
}

fn opts(cancel: Option<&CancelToken>) -> BatchOptions<'_> {
    BatchOptions {
        rate_limit_kbps: fixed_limit(0),
        cancel,
        item_cancel: None,
    }
}

#[test]
fn already_local_game_is_mapped_and_not_downloaded() {
    let mut e = env();
    std::fs::create_dir_all(e.settings.roms_root.join("gb")).unwrap();
    std::fs::write(e.settings.roms_root.join("gb/Local.gb"), b"mine").unwrap();
    let roms = [rom(1, "Local"), rom(2, "Fresh")];
    let mut log = Vec::new();
    let sum = download_batch(&roms, &e.client, &e.settings, &mut e.cache, opts(None), &mut |ev| {
        log.push(match ev {
            BatchEvent::ItemStarted { rom, .. } => format!("start {}", rom.id),
            BatchEvent::AlreadyLocal { rom, path } => format!("local {} {}", rom.id, path.display()),
            BatchEvent::ItemFinished { rom, .. } => format!("done {}", rom.id),
            BatchEvent::Progress { .. } => "progress".into(),
            other => format!("{other:?}"),
        });
    })
    .unwrap();
    assert_eq!(
        (sum.downloaded, sum.skipped, sum.failed, sum.cancelled),
        (1, 1, 0, false)
    );
    assert!(log.contains(&format!(
        "local 1 {}",
        e.settings.roms_root.join("gb").join("Local.gb").display()
    )));
    assert_eq!(
        std::fs::read(e.settings.roms_root.join("gb/Local.gb")).unwrap(),
        b"mine"
    );
    assert_eq!(
        *e.hits.lock().unwrap(),
        vec![2],
        "content endpoint hit only for the fresh game"
    );
    // Cache saved with both games, so save sync works for the skipped one.
    let reloaded = MappingCache::load(&e.cache.path).unwrap();
    let ids: Vec<i64> = reloaded.entries().iter().map(|x| x.rom_id).collect();
    assert!(ids.contains(&1) && ids.contains(&2), "{ids:?}");
}

#[test]
fn failure_is_counted_and_batch_continues() {
    let mut e = env();
    let roms = [rom(99, "Gone"), rom(3, "Ok")];
    let mut failed = 0;
    let sum = download_batch(&roms, &e.client, &e.settings, &mut e.cache, opts(None), &mut |ev| {
        if let BatchEvent::ItemFailed { error, .. } = ev {
            assert!(matches!(error, Error::Http { status: 404, .. }));
            failed += 1;
        }
    })
    .unwrap();
    assert_eq!((sum.downloaded, sum.skipped, sum.failed), (1, 0, 1));
    assert_eq!(failed, 1);
}

#[test]
fn cancel_before_next_item_stops_batch() {
    let mut e = env();
    let cancel = CancelToken::new();
    let roms = [rom(1, "A"), rom(2, "B"), rom(3, "C")];
    let mut cancelled_events = 0;
    let sum = download_batch(
        &roms,
        &e.client,
        &e.settings,
        &mut e.cache,
        opts(Some(&cancel)),
        &mut |ev| match ev {
            BatchEvent::ItemFinished { .. } => cancel.cancel(),
            BatchEvent::Cancelled => cancelled_events += 1,
            _ => {}
        },
    )
    .unwrap();
    assert!(sum.cancelled);
    assert_eq!((sum.downloaded, sum.failed), (1, 0));
    assert_eq!(cancelled_events, 1);
    assert_eq!(*e.hits.lock().unwrap(), vec![1]);
}

#[test]
fn cancel_mid_item_reports_cancelled_not_failed() {
    let mut e = env();
    let cancel = CancelToken::new();
    let roms = [rom(1, "A"), rom(2, "B")];
    let sum = download_batch(
        &roms,
        &e.client,
        &e.settings,
        &mut e.cache,
        opts(Some(&cancel)),
        &mut |ev| {
            if matches!(ev, BatchEvent::ItemStarted { .. }) {
                cancel.cancel();
            }
        },
    )
    .unwrap();
    // Cancel fires after ItemStarted: the item's stream is dropped on the first chunk.
    assert!(sum.cancelled);
    assert_eq!((sum.downloaded, sum.failed), (0, 0));
}

#[test]
fn a_cancelled_game_is_passed_over_and_the_batch_goes_on() {
    let mut e = env();
    let cancelled = CancelToken::new();
    cancelled.cancel();
    let token = |id: i64| if id == 1 { cancelled.clone() } else { CancelToken::new() };
    let roms = [rom(1, "Skipped"), rom(2, "Kept")];
    let mut passed = Vec::new();
    let opts = BatchOptions {
        item_cancel: Some(&token),
        ..opts(None)
    };
    let sum = download_batch(&roms, &e.client, &e.settings, &mut e.cache, opts, &mut |ev| {
        if let BatchEvent::ItemCancelled { rom } = ev {
            passed.push(rom.id);
        }
    })
    .unwrap();
    assert_eq!((sum.downloaded, sum.cancelled), (1, false));
    assert_eq!(passed, [1]);
    assert!(e.settings.roms_root.join("gb/Kept.gb").exists());
    assert!(!e.settings.roms_root.join("gb/Skipped.gb").exists());
}

#[test]
fn one_game_is_downloaded_or_found_and_the_caller_saves_the_seed() {
    let mut e = env();
    std::fs::create_dir_all(e.settings.roms_root.join("gb")).unwrap();
    std::fs::write(e.settings.roms_root.join("gb/Local.gb"), b"mine").unwrap();
    let mut seen = Vec::new();
    let mut on_progress = |done: u64, total: Option<u64>| seen.push((done, total));
    let mut get = |r: &Rom, cache: &mut MappingCache| {
        download_game(
            r,
            &e.client,
            &e.settings,
            cache,
            GameOptions {
                rate_limit_kbps: fixed_limit(0),
                cancel: None,
                pause: None,
                on_progress: &mut on_progress,
                on_received: None,
            },
        )
        .unwrap()
    };

    let local = get(&rom(1, "Local"), &mut e.cache);
    assert_eq!(
        local,
        GameOutcome::AlreadyLocal(e.settings.roms_root.join("gb").join("Local.gb"))
    );
    assert!(!e.cache.path.exists(), "seeded in memory only");
    assert!(e.cache.entries().iter().any(|x| x.rom_id == 1));

    let fresh = get(&rom(2, "Fresh"), &mut e.cache);
    assert_eq!(
        fresh,
        GameOutcome::Downloaded(e.settings.roms_root.join("gb").join("Fresh.gb"))
    );
    assert_eq!(seen.last(), Some(&(7, Some(7))));
    assert_eq!(*e.hits.lock().unwrap(), vec![2]);
}
