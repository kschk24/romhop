use std::collections::{BTreeSet, HashMap};
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::thread;

use romhop_core::mapping_cache::{MappingCache, RomEntry};
use romhop_core::model::Overrides;
use romhop_core::romm_client::RommClient;
use romhop_core::sync::{is_state_file, is_watched_file, push_save_file};

fn entry(rom_id: i64, system: &str, names: &[&str]) -> RomEntry {
    RomEntry {
        rom_id,
        system: system.to_string(),
        game_name: format!("game {rom_id}"),
        candidate_basenames: names.iter().map(|s| s.to_string()).collect::<BTreeSet<_>>(),
    }
}

/// Cache with the given entries; never saved to disk.
fn cache_with(dir: &Path, entries: Vec<RomEntry>) -> MappingCache {
    let mut cache = MappingCache::load(&dir.join("cache.json")).unwrap();
    for e in entries {
        cache.add(e);
    }
    cache
}

/// Fake RomM that answers every request with 200 and reports `METHOD path` per request.
fn fake_romm(expected: usize) -> (String, mpsc::Receiver<String>) {
    let server = tiny_http::Server::http("127.0.0.1:0").unwrap();
    let base = format!("http://{}", server.server_addr().to_ip().unwrap());
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        for _ in 0..expected {
            let req = server.recv().unwrap();
            tx.send(format!("{} {}", req.method(), req.url())).unwrap();
            req.respond(tiny_http::Response::new(
                tiny_http::StatusCode(200),
                vec![],
                Cursor::new(Vec::new()),
                None,
                None,
            ))
            .unwrap();
        }
    });
    (base, rx)
}

fn write(dir: &Path, rel: &str, data: &[u8]) -> PathBuf {
    let path = dir.join(rel);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, data).unwrap();
    path
}

#[test]
fn state_and_watched_filters_follow_python_rules() {
    for state in ["Game.state", "Game.state1", "Game.state995", "Game.STATE12"] {
        assert!(is_state_file(state), "{state} is a savestate");
        assert!(is_watched_file(state), "{state} is watched");
    }
    for save in ["Game.srm", "Game.SAV"] {
        assert!(!is_state_file(save), "{save} is not a savestate");
        assert!(is_watched_file(save), "{save} is watched");
    }
    for other in [
        "Game.zip",
        "Game.state.bak",
        "state",
        "Game.statex1",
        ".srm",
        "Game",
    ] {
        assert!(!is_watched_file(other), "{other} is not watched");
    }
}

#[test]
fn unwatched_or_unknown_file_is_skipped_without_upload() {
    let dir = tempfile::tempdir().unwrap();
    let cache = cache_with(dir.path(), vec![entry(1, "psx", &["Game"])]);
    // Client points nowhere: any upload attempt would error instead of returning Ok(false).
    let client = RommClient::new("http://127.0.0.1:1", "tok");
    let mut seen = HashMap::new();

    let zip = write(dir.path(), "psx/Game.zip", b"x");
    assert!(!push_save_file(&zip, &cache, &client, &mut seen, &Overrides::new(), None).unwrap());

    let unknown = write(dir.path(), "psx/Other.srm", b"x");
    assert!(
        !push_save_file(
            &unknown,
            &cache,
            &client,
            &mut seen,
            &Overrides::new(),
            None
        )
        .unwrap()
    );

    let vanished = dir.path().join("psx/Game.srm");
    assert!(
        !push_save_file(
            &vanished,
            &cache,
            &client,
            &mut seen,
            &Overrides::new(),
            None
        )
        .unwrap()
    );
    assert!(seen.is_empty());
}

#[test]
fn ambiguous_basename_reports_candidates_and_skips() {
    let dir = tempfile::tempdir().unwrap();
    let cache = cache_with(
        dir.path(),
        vec![entry(1, "psx", &["Game"]), entry(2, "saturn", &["Game"])],
    );
    let client = RommClient::new("http://127.0.0.1:1", "tok");
    let mut seen = HashMap::new();
    // Core folder maps to neither system, so the collision cannot be resolved.
    let save = write(dir.path(), "mystery_core/Game.srm", b"x");

    let mut reported: Vec<(PathBuf, usize)> = Vec::new();
    let mut on_ambiguous = |p: &Path, c: &[RomEntry]| reported.push((p.to_path_buf(), c.len()));
    let uploaded = push_save_file(
        &save,
        &cache,
        &client,
        &mut seen,
        &Overrides::new(),
        Some(&mut on_ambiguous),
    )
    .unwrap();

    assert!(!uploaded);
    assert_eq!(reported, vec![(save, 2)]);
}

#[test]
fn core_folder_resolves_ambiguous_basename_to_one_system() {
    let dir = tempfile::tempdir().unwrap();
    let cache = cache_with(
        dir.path(),
        vec![entry(1, "psx", &["Game"]), entry(2, "saturn", &["Game"])],
    );
    let (base, rx) = fake_romm(1);
    let client = RommClient::new(&base, "tok");
    let mut seen = HashMap::new();
    let mut overrides = Overrides::new();
    overrides.insert("mednafen".to_string(), "saturn".to_string());
    let save = write(dir.path(), "mednafen/Game.srm", b"save-bytes");

    assert!(push_save_file(&save, &cache, &client, &mut seen, &overrides, None).unwrap());
    assert!(rx.recv().unwrap().starts_with("POST /api/saves?"));
}

#[test]
fn savestates_and_saves_route_by_extension_and_unchanged_content_is_skipped() {
    let dir = tempfile::tempdir().unwrap();
    let cache = cache_with(dir.path(), vec![entry(7, "gba", &["Zelda"])]);
    let (base, rx) = fake_romm(2);
    let client = RommClient::new(&base, "tok");
    let mut seen = HashMap::new();
    let no_overrides = Overrides::new();

    let save = write(dir.path(), "mgba/Zelda.srm", b"one");
    let state = write(dir.path(), "mgba/Zelda.state3", b"two");

    assert!(push_save_file(&save, &cache, &client, &mut seen, &no_overrides, None).unwrap());
    assert!(push_save_file(&state, &cache, &client, &mut seen, &no_overrides, None).unwrap());
    assert!(rx.recv().unwrap().starts_with("POST /api/saves?rom_id=7"));
    assert!(rx.recv().unwrap().starts_with("POST /api/states?rom_id=7"));

    // Same bytes again: no request, so the fake (already done) would not answer. Digest dedupe returns Ok(false).
    assert!(!push_save_file(&save, &cache, &client, &mut seen, &no_overrides, None).unwrap());
    assert_eq!(seen.len(), 2);
}
