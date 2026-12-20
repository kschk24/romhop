//! End-to-end for sync/pull/upload against one in-process fake RomM:
//! a save pushed by `sync` comes back through `pull` on a fresh machine, a savestate is routed by extension,
//! and `upload_game` uploads in chunks, survives an unreachable Socket.IO scan and seeds a fallback cache entry.
//! No network beyond loopback, no keyring: the token goes straight into the core client.
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use romhop_core::config::default_settings;
use romhop_core::local_index::LocalGame;
use romhop_core::mapping_cache::{MappingCache, seed_entry};
use romhop_core::pull::{PullOptions, pull_games};
use romhop_core::romm_client::RommClient;
use romhop_core::sync::{Seen, push_save_file};
use romhop_core::upload_game::{UploadOptions, upload_game};
use romhop_core::upload_session::UploadSession;

#[derive(Default)]
struct Store {
    /// path-kind ("saves"/"states") -> (file_name, bytes), in upload order
    files: BTreeMap<&'static str, Vec<(String, Vec<u8>)>>,
    /// upload id -> chunks received
    chunks: BTreeMap<String, usize>,
    completed: Vec<String>,
}

fn fake_romm() -> (String, Arc<Mutex<Store>>) {
    let server = tiny_http::Server::http("127.0.0.1:0").unwrap();
    let base = format!("http://{}", server.server_addr().to_ip().unwrap());
    let store = Arc::new(Mutex::new(Store::default()));
    let shared = store.clone();
    thread::spawn(move || {
        for mut req in server.incoming_requests() {
            let url = req.url().to_string();
            let method = req.method().to_string();
            let mut body = Vec::new();
            // GET (incl. the websocket Upgrade) has no body; reading would block forever.
            if method != "GET" {
                req.as_reader().read_to_end(&mut body).unwrap();
            }
            let mut st = shared.lock().unwrap();
            let json = |s: &str| tiny_http::Response::from_string(s.to_string());
            let _ = match (method.as_str(), url.as_str()) {
                ("POST", u) if u.starts_with("/api/saves") || u.starts_with("/api/states") => {
                    let kind = if u.starts_with("/api/saves") {
                        "saves"
                    } else {
                        "states"
                    };
                    // multipart: the file name is in the part header, the payload after the blank line.
                    let text = String::from_utf8_lossy(&body).to_string();
                    let name = text
                        .split("filename=\"")
                        .nth(1)
                        .and_then(|s| s.split('"').next())
                        .unwrap()
                        .to_string();
                    let start = text.find("\r\n\r\n").unwrap() + 4;
                    let end = text.rfind("\r\n--").unwrap();
                    st.files
                        .entry(kind)
                        .or_default()
                        .push((name, text.as_bytes()[start..end].to_vec()));
                    req.respond(json("{}"))
                }
                ("GET", u) if u.starts_with("/api/saves/") || u.starts_with("/api/states/") => {
                    let kind = if u.starts_with("/api/saves/") {
                        "saves"
                    } else {
                        "states"
                    };
                    let (_, data) = st.files[kind][0].clone();
                    req.respond(tiny_http::Response::from_data(data))
                }
                ("GET", u) if u.starts_with("/api/saves") || u.starts_with("/api/states") => {
                    let kind = if u.starts_with("/api/saves") {
                        "saves"
                    } else {
                        "states"
                    };
                    // RomM lists states under /api/saves too for legacy uploads; keep it simple: one row per stored file.
                    let rows: Vec<String> = st.files.get(kind).into_iter().flatten().enumerate()
                        .map(|(i, (n, _))| format!(r#"{{"id":{},"file_name":"{n}","emulator":"mgba","updated_at":"2026-01-01T00:00:00Z"}}"#, i + 1))
                        .collect();
                    req.respond(json(&format!("[{}]", rows.join(","))))
                }
                ("POST", "/api/roms/upload/start") => req.respond(json(r#"{"upload_id":"u1"}"#)),
                ("PUT", "/api/roms/upload/u1") => {
                    *st.chunks.entry("u1".into()).or_default() += 1;
                    req.respond(tiny_http::Response::empty(200))
                }
                ("POST", "/api/roms/upload/u1/complete") => {
                    st.completed.push("u1".into());
                    req.respond(tiny_http::Response::empty(201))
                }
                _ => req.respond(tiny_http::Response::empty(404)),
            };
        }
    });
    (base, store)
}

#[test]
fn sync_push_then_pull_on_fresh_machine_routes_save_and_state() {
    let (base, store) = fake_romm();
    let client = RommClient::new(&base, "tok");
    let dir = tempfile::tempdir().unwrap();

    // Machine A: cache knows the rom, RetroArch wrote a save and a savestate under the core folder.
    let mut cache = MappingCache::load(&dir.path().join("cache.json")).unwrap();
    cache.add(seed_entry(
        7,
        "gb",
        "Tetris (World)",
        &["Tetris (World).gb".to_string()],
    ));
    let a_saves = dir.path().join("a/saves/mgba");
    std::fs::create_dir_all(&a_saves).unwrap();
    std::fs::write(a_saves.join("Tetris (World).srm"), b"SAVE").unwrap();
    std::fs::write(a_saves.join("Tetris (World).state1"), b"STATE").unwrap();
    let mut seen = Seen::new();
    let overrides = Default::default();
    for name in ["Tetris (World).srm", "Tetris (World).state1"] {
        assert!(
            push_save_file(
                &a_saves.join(name),
                &cache,
                &client,
                &mut seen,
                &overrides,
                None
            )
            .unwrap()
        );
    }
    // Second push of unchanged content is a no-op.
    assert!(
        !push_save_file(
            &a_saves.join("Tetris (World).srm"),
            &cache,
            &client,
            &mut seen,
            &overrides,
            None
        )
        .unwrap()
    );
    {
        let st = store.lock().unwrap();
        assert_eq!(
            st.files["saves"],
            vec![("Tetris (World).srm".to_string(), b"SAVE".to_vec())]
        );
        assert_eq!(
            st.files["states"],
            vec![("Tetris (World).state1".to_string(), b"STATE".to_vec())]
        );
    }

    // Machine B: empty dirs, core-sorted layout; pull writes both, the state lands in states_dir.
    let mut settings = default_settings();
    settings.saves_dir = dir.path().join("b/saves");
    settings.states_dir = dir.path().join("b/states");
    settings.sort_saves_by_core = true;
    settings.sort_states_by_core = true;
    let mut opts = PullOptions {
        take_remote: true,
        ..Default::default()
    };
    let summary = pull_games(&client, &cache.entries(), &settings, &mut opts).unwrap();
    assert_eq!(summary.written, 2);
    assert_eq!(
        std::fs::read(settings.saves_dir.join("mgba/Tetris (World).srm")).unwrap(),
        b"SAVE"
    );
    assert_eq!(
        std::fs::read(settings.states_dir.join("mgba/Tetris (World).state1")).unwrap(),
        b"STATE"
    );

    // Pulling again changes nothing.
    let again = pull_games(
        &client,
        &cache.entries(),
        &settings,
        &mut PullOptions::default(),
    )
    .unwrap();
    assert_eq!((again.written, again.skipped), (0, 2));
}

#[test]
fn upload_game_chunks_and_falls_back_when_scan_socket_is_down() {
    let (base, store) = fake_romm();
    let client = RommClient::new(&base, "tok");
    let dir = tempfile::tempdir().unwrap();
    let roms_root = dir.path().join("roms");
    std::fs::create_dir_all(roms_root.join("gb")).unwrap();
    std::fs::write(roms_root.join("gb/Tetris (World).gb"), vec![1u8; 2500]).unwrap();
    let game = LocalGame {
        system: "gb".into(),
        game_name: "Tetris (World).gb".into(),
        file_names: vec!["Tetris (World).gb".into()],
        match_key: "tetris (world).gb".into(),
    };
    let mut cache = MappingCache::load(&dir.path().join("cache.json")).unwrap();
    let session = UploadSession::new(&dir.path().join("upload_session.json"));
    let mut opts = UploadOptions {
        chunk_size: 1000,
        scan_timeout: Duration::from_secs(2),
        ..Default::default()
    };
    let result = upload_game(
        &game, &client, 3, "gb", &roms_root, &mut cache, &session, &mut opts,
    )
    .unwrap();

    assert_eq!(result.uploaded_files, vec!["Tetris (World).gb".to_string()]);
    assert!(result.fallback && result.seeded);
    {
        let st = store.lock().unwrap();
        assert_eq!(st.chunks["u1"], 3, "2500 bytes at 1000/chunk = 3 chunks");
        assert_eq!(st.completed, vec!["u1".to_string()]);
    }
    // Fallback entry (rom_id 0) lets saves for this game sync before RomM finished importing it.
    assert_eq!(cache.entries().len(), 1);
    assert_eq!(cache.entries()[0].rom_id, 0);
}
