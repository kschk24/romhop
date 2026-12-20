use std::collections::BTreeSet;
use std::path::PathBuf;
use std::time::Duration;

use romhop_core::CancelToken;
use romhop_core::mapping_cache::{MappingCache, RomEntry};
use romhop_core::romm_client::RommClient;
use romhop_core::sync::Seen;
use romhop_core::sync_watch::{SyncEvent, WatchOptions, load_seen, save_seen, watch_and_push};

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

fn opts(state_path: Option<PathBuf>) -> WatchOptions {
    WatchOptions {
        debounce: Duration::ZERO,
        core_overrides: Default::default(),
        state_path,
    }
}

fn client() -> RommClient {
    // Never contacted: every file in these tests is ambiguous or unmatched, so no upload happens.
    RommClient::new("http://127.0.0.1:1", "token")
}

#[test]
fn load_seen_missing_or_corrupt_is_empty() {
    let dir = tempfile::tempdir().unwrap();
    assert!(load_seen(&dir.path().join("absent.json")).is_empty());
    let corrupt = dir.path().join("corrupt.json");
    std::fs::write(&corrupt, "{ not json").unwrap();
    assert!(load_seen(&corrupt).is_empty());
}

#[test]
fn seen_digests_round_trip_through_disk() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("sync_seen.json");
    let mut seen = Seen::new();
    seen.insert(
        "/saves/Pokémon.srm".to_string(),
        "d41d8cd98f00b204e9800998ecf8427e".to_string(),
    );
    seen.insert(
        "/saves/b.state1".to_string(),
        "00000000000000000000000000000000".to_string(),
    );
    save_seen(&path, &seen).unwrap();
    assert_eq!(load_seen(&path), seen);
    // Non-ASCII is escaped like Python's json.dumps, so the file stays readable on any locale.
    assert!(std::fs::read_to_string(&path).unwrap().is_ascii());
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
        &opts(None),
        &CancelToken::new(),
        &mut |e| events.push(e),
    );
    assert!(result.is_ok());
    assert!(events.is_empty());
}

#[test]
fn reconcile_reports_file_changed_while_not_watching_and_watch_sees_new_file() {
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
    let mut created = false;
    let result = watch_and_push(
        std::slice::from_ref(&saves),
        &cache,
        &client(),
        &opts(Some(dir.path().join("sync_seen.json"))),
        &cancel,
        &mut |event| {
            if let SyncEvent::Ambiguous { path, candidates } = event {
                assert_eq!(candidates.len(), 2);
                ambiguous_paths.push(path.clone());
                if !created {
                    // First hit comes from the reconcile pass. Create a new file: the watch loop must report it too.
                    created = true;
                    std::fs::write(&second, b"new").unwrap();
                } else {
                    cancel.cancel();
                }
            }
        },
    );
    assert!(result.is_ok());
    assert_eq!(ambiguous_paths, vec![first, second]);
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
            &opts(None),
            &cancel,
            &mut |_| {},
        );
        assert!(result.is_ok());
    });
}
