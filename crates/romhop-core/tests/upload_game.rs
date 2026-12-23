#![allow(clippy::drop_non_drop)] // drop(opts) ends the callback borrows before asserting
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use romhop_core::Rom;
use romhop_core::cancel::CancelToken;
use romhop_core::config::default_settings;
use romhop_core::error::Error;
use romhop_core::local_index::LocalGame;
use romhop_core::local_index::{index_local_library, match_to_roms};
use romhop_core::mapping_cache::{MappingCache, seed_entry, update_entry};
use romhop_core::romm_client::RommClient;
use romhop_core::scan::apply_scan;
use romhop_core::upload_game::{UploadEvent, UploadOptions, run_upload_batch, upload_game};
use romhop_core::upload_session::UploadSession;

/// Fake RomM: `exists` lists file names whose /start answers "already exists"; `fail` names answer 500 at /start.
fn fake(exists: &[&str], fail: &[&str]) -> (RommClient, Arc<Mutex<Vec<String>>>) {
    let server = tiny_http::Server::http("127.0.0.1:0").unwrap();
    let port = server.server_addr().to_ip().unwrap().port();
    let log = Arc::new(Mutex::new(Vec::new()));
    let seen = log.clone();
    let exists: Vec<String> = exists.iter().map(|s| s.to_string()).collect();
    let fail: Vec<String> = fail.iter().map(|s| s.to_string()).collect();
    std::thread::spawn(move || {
        for mut req in server.incoming_requests() {
            let mut sink = Vec::new();
            req.as_reader().read_to_end(&mut sink).unwrap();
            let name = req
                .headers()
                .iter()
                .find(|h| h.field.equiv("x-upload-filename"))
                .map(|h| h.value.to_string());
            let path = req.url().to_string();
            seen.lock().unwrap().push(format!("{} {}", req.method(), path));
            let (status, body) = match name {
                Some(n) if exists.contains(&n) => (400, r#"{"detail":"already exists"}"#.to_string()),
                Some(n) if fail.contains(&n) => (500, "boom".to_string()),
                _ if path == "/api/roms/upload/start" => (200, r#"{"upload_id":"u1"}"#.to_string()),
                _ => (201, String::new()),
            };
            let _ = req.respond(tiny_http::Response::from_string(body).with_status_code(status));
        }
    });
    (RommClient::new(&format!("http://127.0.0.1:{port}"), "tok"), log)
}

fn game(system: &str, name: &str, files: &[&str]) -> LocalGame {
    LocalGame {
        system: system.into(),
        game_name: name.into(),
        file_names: files.iter().map(|s| s.to_string()).collect(),
        match_key: name.to_lowercase(),
    }
}

fn write(root: &Path, rel: &str, bytes: &[u8]) {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, bytes).unwrap();
}

fn session_json(s: &UploadSession) -> Option<serde_json::Value> {
    std::fs::read_to_string(&s.path)
        .ok()
        .map(|t| serde_json::from_str(&t).unwrap())
}

struct Env {
    dir: tempfile::TempDir,
    cache: MappingCache,
    session: UploadSession,
}

fn env() -> Env {
    let dir = tempfile::tempdir().unwrap();
    let cache = MappingCache::load(&dir.path().join("cache.json")).unwrap();
    let session = UploadSession::new(&dir.path().join("upload_session.json"));
    Env { dir, cache, session }
}

fn no_scan<'a>() -> UploadOptions<'a> {
    UploadOptions {
        scan_timeout: Duration::ZERO,
        chunk_size: 4,
        ..Default::default()
    }
}

#[test]
fn uploads_real_files_with_cumulative_progress_and_seeds_nothing_without_a_scan() {
    let (client, log) = fake(&[], &[]);
    let mut e = env();
    let root = e.dir.path().join("roms");
    // flat file, subfolder-disc file, and ES-DE artifacts that MUST NOT be uploaded.
    write(&root, "psx/Game/disc1.bin", b"12345678");
    write(&root, "psx/Game/Game.m3u", b"disc1.bin");
    write(&root, "psx/Game/noload.txt", b"");
    let g = game("psx", "Game", &["disc1.bin", "Game.m3u", "noload.txt"]);

    let (mut calls, mut events) = (Vec::new(), Vec::new());
    let mut pf = |f: &str, sent: u64, total: u64| calls.push((f.to_string(), sent, total));
    let mut ev = |x: UploadEvent| events.push(x);
    let mut opts = no_scan();
    opts.progress = Some(&mut pf);
    opts.on_event = Some(&mut ev);
    let r = upload_game(&g, &client, 3, "psx", &root, &mut e.cache, &e.session, &mut opts).unwrap();
    drop(opts);

    assert_eq!(r.uploaded_files, vec!["disc1.bin".to_string()]);
    assert!(r.fallback && !r.seeded && !r.pending_metadata);
    assert_eq!(calls, vec![("disc1.bin".into(), 4, 8), ("disc1.bin".into(), 8, 8)]);
    assert_eq!(
        log.lock()
            .unwrap()
            .iter()
            .filter(|l| l.starts_with("POST /api/roms/upload/start"))
            .count(),
        1
    );
    assert_eq!(
        events,
        vec![UploadEvent {
            is_error: false,
            message: "Uploaded Game (1 file(s)) \u{2014} run a Scan in RomM to finish importing".into(),
            needs_scan: true,
        }]
    );
    // No rom id yet, so no cache entry; upload id bracketed away again.
    assert!(e.cache.entries().is_empty());
    let s = session_json(&e.session).unwrap();
    assert_eq!(s["active_uploads"], serde_json::json!([]));
}

#[test]
fn no_real_files_and_already_existing_files_are_skipped_not_errors() {
    let (client, log) = fake(&["a.sfc"], &[]);
    let mut e = env();
    let root = e.dir.path().join("roms");
    write(&root, "snes/a.sfc", b"x");

    let mut events = Vec::new();
    let mut ev = |x: UploadEvent| events.push(x);
    let mut opts = no_scan();
    opts.on_event = Some(&mut ev);
    let r = upload_game(
        &game("snes", "g", &["g.m3u"]),
        &client,
        1,
        "snes",
        &root,
        &mut e.cache,
        &e.session,
        &mut opts,
    )
    .unwrap();
    assert!(r.uploaded_files.is_empty() && !r.seeded);
    let r = upload_game(
        &game("snes", "a.sfc", &["a.sfc"]),
        &client,
        1,
        "snes",
        &root,
        &mut e.cache,
        &e.session,
        &mut opts,
    )
    .unwrap();
    drop(opts);
    assert_eq!(
        (r.skipped_files, r.uploaded_files, r.seeded),
        (vec!["a.sfc".to_string()], vec![], false)
    );
    assert_eq!(
        events,
        vec![
            UploadEvent {
                is_error: true,
                message: "Upload skipped: g \u{2014} no real rom files found".into(),
                needs_scan: false,
            },
            UploadEvent {
                is_error: false,
                message: "Already in RomM: a.sfc (1 file(s))".into(),
                needs_scan: false,
            },
        ]
    );
    // No scan and no cache write when nothing was uploaded.
    assert!(!log.lock().unwrap().iter().any(|l| l.contains("complete")));
    assert!(!e.cache.path.exists());
}

#[test]
fn cancel_before_upload_errors_and_batch_keeps_dirty_session() {
    let (client, _) = fake(&[], &[]);
    let mut e = env();
    let root = e.dir.path().join("roms");
    write(&root, "snes/a.sfc", b"x");
    let token = CancelToken::new();
    token.cancel();
    let g = game("snes", "a.sfc", &["a.sfc"]);

    let mut opts = no_scan();
    opts.cancel = Some(&token);
    assert!(matches!(
        upload_game(&g, &client, 1, "snes", &root, &mut e.cache, &e.session, &mut opts),
        Err(Error::Cancelled)
    ));

    let jobs = vec![(g, 1, "snes".to_string())];
    assert!(!run_upload_batch(&jobs, &client, &root, &mut e.cache, &e.session, &mut opts).unwrap());
    // Cancelled: the file stays (in_progress) so the next start can reap leftovers.
    assert_eq!(session_json(&e.session).unwrap()["in_progress"], true);
}

#[test]
fn batch_continues_after_item_error_and_clears_session_on_clean_finish() {
    let (client, _) = fake(&[], &["bad.sfc"]);
    let mut e = env();
    let root = e.dir.path().join("roms");
    write(&root, "snes/bad.sfc", b"x");
    write(&root, "snes/ok.sfc", b"y");
    let jobs = vec![
        (game("snes", "bad.sfc", &["bad.sfc"]), 1, "snes".to_string()),
        (game("snes", "ok.sfc", &["ok.sfc"]), 1, "snes".to_string()),
    ];

    let (mut started, mut errors, mut events) = (Vec::new(), Vec::new(), Vec::new());
    let mut st = |i: usize, n: usize, name: &str| started.push((i, n, name.to_string()));
    let mut er = |name: &str, msg: &str| errors.push((name.to_string(), msg.to_string()));
    let mut ev = |x: UploadEvent| events.push(x);
    let mut opts = no_scan();
    opts.on_item_started = Some(&mut st);
    opts.on_item_error = Some(&mut er);
    opts.on_event = Some(&mut ev);
    assert!(run_upload_batch(&jobs, &client, &root, &mut e.cache, &e.session, &mut opts).unwrap());
    drop(opts);

    assert_eq!(
        started,
        vec![(1, 2, "bad.sfc".to_string()), (2, 2, "ok.sfc".to_string())]
    );
    assert_eq!(errors.len(), 1);
    assert_eq!(errors[0].0, "bad.sfc");
    assert!(errors[0].1.contains("500"));
    assert!(events[0].is_error && events[0].message == errors[0].1);
    assert!(events[1].message.starts_with("Uploaded ok.sfc"));
    assert!(
        session_json(&e.session).is_none(),
        "session file removed on clean finish"
    );
}

/// Fake RomM that serves both the upload REST calls and the Socket.IO scan on one port (tiny_http upgrades
/// `/ws/socket.io/` to a websocket). Answers the quick scan with `scan:done`, then lists one rom.
fn fake_with_scan() -> RommClient {
    fake_with_scan_answering(201, true).0
}

/// `complete` = status of `/complete`; `listed` = whether the rom shows up in `/api/roms` after the scan.
fn fake_with_scan_answering(complete: u16, listed: bool) -> (RommClient, Arc<Mutex<Vec<String>>>) {
    let log = Arc::new(Mutex::new(Vec::new()));
    let seen = log.clone();
    let server = tiny_http::Server::http("127.0.0.1:0").unwrap();
    let port = server.server_addr().to_ip().unwrap().port();
    std::thread::spawn(move || {
        for mut req in server.incoming_requests() {
            let path = req.url().to_string();
            seen.lock().unwrap().push(path.clone());
            if path.starts_with("/ws/socket.io/") {
                let key = req
                    .headers()
                    .iter()
                    .find(|h| h.field.equiv("sec-websocket-key"))
                    .unwrap()
                    .value
                    .to_string();
                let accept = tungstenite::handshake::derive_accept_key(key.as_bytes());
                let resp = tiny_http::Response::empty(101)
                    .with_header(tiny_http::Header::from_bytes(&b"Sec-WebSocket-Accept"[..], accept).unwrap())
                    .with_header(tiny_http::Header::from_bytes(&b"Upgrade"[..], &b"websocket"[..]).unwrap())
                    .with_header(tiny_http::Header::from_bytes(&b"Connection"[..], &b"Upgrade"[..]).unwrap());
                let stream = req.upgrade("websocket", resp);
                std::thread::spawn(move || {
                    let mut ws =
                        tungstenite::WebSocket::from_raw_socket(stream, tungstenite::protocol::Role::Server, None);
                    ws.send(tungstenite::Message::text(
                        r#"0{"sid":"x","pingInterval":25000,"pingTimeout":20000}"#,
                    ))
                    .unwrap();
                    while let Ok(m) = ws.read() {
                        let Ok(t) = m.into_text() else { break };
                        match t.as_str() {
                            "40" => ws.send(tungstenite::Message::text(r#"40{"sid":"y"}"#)).unwrap(),
                            t if t.starts_with("42[\"scan\"") => ws
                                .send(tungstenite::Message::text(r#"42["scan:done",{"new_roms":1}]"#))
                                .unwrap(),
                            "41" => break,
                            _ => {}
                        }
                    }
                });
                continue;
            }
            let mut sink = Vec::new();
            req.as_reader().read_to_end(&mut sink).unwrap();
            let (status, body) = if path == "/api/roms/upload/start" {
                (200, r#"{"upload_id":"u1"}"#.to_string())
            } else if path.ends_with("/complete") {
                (complete, String::new())
            } else if path.starts_with("/api/roms?") && !listed {
                (200, r#"{"items":[],"total":0}"#.to_string())
            } else if path.starts_with("/api/roms?") {
                (
                    200,
                    r#"{"items":[{"id":42,"name":"Game","platform_slug":"gb","fs_name":"Game.gb","fs_name_no_ext":"Game","files":[]}],"total":1}"#.to_string(),
                )
            } else {
                (201, String::new())
            };
            let _ = req.respond(tiny_http::Response::from_string(body).with_status_code(status));
        }
    });
    (RommClient::new(&format!("http://127.0.0.1:{port}"), "tok"), log)
}

fn upload_one(client: &RommClient, e: &mut Env) -> (romhop_core::upload_game::UploadResult, Vec<UploadEvent>) {
    let root = e.dir.path().join("roms");
    write(&root, "gb/Game.gb", b"1234");
    let g = game("gb", "Game", &["Game.gb"]);
    let mut events = Vec::new();
    let mut ev = |x: UploadEvent| events.push(x);
    let mut opts = UploadOptions {
        scan_timeout: Duration::from_secs(5),
        on_event: Some(&mut ev),
        ..Default::default()
    };
    let r = upload_game(&g, client, 3, "gb", &root, &mut e.cache, &e.session, &mut opts).unwrap();
    drop(opts);
    (r, events)
}

#[test]
fn unknown_complete_result_that_romm_lists_is_a_success() {
    let (client, log) = fake_with_scan_answering(504, true);
    let mut e = env();
    let (r, events) = upload_one(&client, &mut e);

    assert_eq!(r.uploaded_files, vec!["Game.gb".to_string()]);
    assert!(r.unconfirmed_files.is_empty() && r.seeded);
    assert!(!events.iter().any(|x| x.is_error));
    assert!(!log.lock().unwrap().iter().any(|p| p.ends_with("/cancel")));
}

#[test]
fn unknown_complete_result_that_romm_does_not_list_is_unconfirmed() {
    let (client, log) = fake_with_scan_answering(504, false);
    let mut e = env();
    let (r, events) = upload_one(&client, &mut e);

    assert!(r.uploaded_files.is_empty() && !r.seeded);
    assert_eq!(r.unconfirmed_files, vec!["Game.gb".to_string()]);
    assert_eq!(
        events,
        vec![UploadEvent {
            is_error: true,
            message:
                "Upload unconfirmed: Game \u{2014} RomM did not confirm Game.gb; check RomM before uploading again"
                    .into(),
            needs_scan: false,
        }]
    );
    assert!(!log.lock().unwrap().iter().any(|p| p.ends_with("/cancel")));
    // Left out of the journal, so the next start does not cancel it either.
    assert_eq!(
        session_json(&e.session).unwrap()["active_uploads"],
        serde_json::json!([])
    );
}

#[test]
fn scan_success_seeds_cache_with_real_rom_id_and_no_fallback() {
    let client = fake_with_scan();
    let mut e = env();
    let root = e.dir.path().join("roms");
    write(&root, "gb/Game.gb", b"1234");
    let g = game("gb", "Game", &["Game.gb"]);
    let mut events = Vec::new();
    let mut ev = |x: UploadEvent| events.push(x);
    let mut opts = UploadOptions {
        scan_timeout: Duration::from_secs(5),
        on_event: Some(&mut ev),
        ..Default::default()
    };
    let r = upload_game(&g, &client, 3, "gb", &root, &mut e.cache, &e.session, &mut opts).unwrap();
    drop(opts);

    assert_eq!(r.uploaded_files, vec!["Game.gb".to_string()]);
    assert!(r.seeded && !r.fallback);
    let reloaded = MappingCache::load(&e.cache.path).unwrap();
    assert_eq!(reloaded.find_by_basename("Game", Some("gb")).unwrap().rom_id, 42);
    assert_eq!(
        events,
        vec![UploadEvent {
            is_error: false,
            message: "Uploaded Game (1 file(s))".into(),
            needs_scan: false,
        }]
    );
}

#[test]
fn batch_keeps_entries_others_wrote_while_it_ran() {
    let client = fake_with_scan();
    let mut e = env();
    let root = e.dir.path().join("roms");
    write(&root, "gb/Game.gb", b"1234");
    let jobs = vec![(game("gb", "Game", &["Game.gb"]), 3, "gb".to_string())];
    let path = e.cache.path.clone();
    // A download finishes after the batch has loaded its cache.
    let mut download = |_: usize, _: usize, _: &str| {
        update_entry(&path, seed_entry(7, "snes", "Other", &[])).unwrap();
    };
    let mut opts = UploadOptions {
        scan_timeout: Duration::from_secs(5),
        on_item_started: Some(&mut download),
        ..Default::default()
    };
    assert!(run_upload_batch(&jobs, &client, &root, &mut e.cache, &e.session, &mut opts).unwrap());
    drop(opts);

    let reloaded = MappingCache::load(&e.cache.path).unwrap();
    assert_eq!(reloaded.find_by_basename("Other", Some("snes")).unwrap().rom_id, 7);
    assert_eq!(reloaded.find_by_basename("Game", Some("gb")).unwrap().rom_id, 42);
}

#[test]
fn scan_after_a_failed_upload_scan_makes_saves_resolvable() {
    let (client, _log) = fake(&[], &[]);
    let mut e = env();
    let root = e.dir.path().join("roms");
    write(&root, "gb/Tetris.gb", b"12345678");
    let g = game("gb", "Tetris.gb", &["Tetris.gb"]);
    upload_game(&g, &client, 3, "gb", &root, &mut e.cache, &e.session, &mut no_scan()).unwrap();

    // What `romhop scan` does once RomM has imported the file.
    let settings = default_settings();
    let locals = index_local_library(&root, &settings.platform_overrides, None);
    let roms = [Rom {
        id: 42,
        platform_slug: "gb".into(),
        fs_name: "Tetris.gb".into(),
        fs_name_no_ext: "Tetris".into(),
        ..Default::default()
    }];
    let matched = match_to_roms(&locals, &roms, &settings.platform_overrides);
    apply_scan(&mut e.cache, &settings, &matched).unwrap();

    assert_eq!(e.cache.find_by_basename("Tetris", Some("gb")).unwrap().rom_id, 42);
}
