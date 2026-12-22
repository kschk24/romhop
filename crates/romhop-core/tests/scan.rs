use std::fs;
use std::path::Path;
use std::thread;

use romhop_core::config::default_settings;
use romhop_core::mapping_cache::MappingCache;
use romhop_core::platform_names::PlatformNames;
use romhop_core::romm_client::RommClient;
use romhop_core::scan::run_scan;

const ROMS_JSON: &str = r#"{"items":[{"id":7,"name":"Sonic","platform_slug":"genesis",
"fs_name":"Sonic.md","fs_name_no_ext":"Sonic","files":[{"file_name":"Sonic.md"}]}],"total":1}"#;

/// Local in-process RomM fake: answers every request with `body`.
fn fake_romm(body: &'static str) -> String {
    let server = tiny_http::Server::http("127.0.0.1:0").unwrap();
    let base = format!("http://{}", server.server_addr());
    thread::spawn(move || {
        for req in server.incoming_requests() {
            let json: tiny_http::Header = "Content-Type: application/json".parse().unwrap();
            let _ = req.respond(tiny_http::Response::from_string(body).with_header(json));
        }
    });
    base
}

fn write(path: &Path, text: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

#[test]
fn seeds_cache_for_matched_games_and_reports_unmatched() {
    let dir = tempfile::tempdir().unwrap();
    let roms_root = dir.path().join("roms");
    write(&roms_root.join("genesis").join("Sonic.md"), "data");
    write(&roms_root.join("genesis").join("Unknown.md"), "data");

    let mut settings = default_settings();
    settings.roms_root = roms_root;

    let client = RommClient::new(&fake_romm(ROMS_JSON), "");
    let cache_path = dir.path().join("mapping.json");
    let names_path = dir.path().join("platform_names.json");
    let mut cache = MappingCache::load(&cache_path).unwrap();
    let mut names = PlatformNames::load(names_path.clone()).unwrap();

    let result = run_scan(&client, &mut cache, &mut names, &settings).unwrap();

    assert_eq!(result.matched.len(), 1);
    assert_eq!(result.matched[0].1.id, 7);
    assert_eq!(result.unmatched.len(), 1);
    assert_eq!(result.unmatched[0].game_name, "Unknown.md");

    // Cache saved to disk, one entry for the match, system from platform map.
    let reloaded = MappingCache::load(&cache_path).unwrap();
    let entries = reloaded.entries();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].rom_id, 7);
    assert_eq!(entries[0].system, "genesis");
    assert!(names_path.exists(), "platform names persisted");
}

#[test]
fn unreachable_romm_is_error_and_writes_no_cache() {
    let dir = tempfile::tempdir().unwrap();
    let mut settings = default_settings();
    settings.roms_root = dir.path().join("roms");

    // Port 1 refuses connections: list_roms fails before any cache write.
    let client = RommClient::new("http://127.0.0.1:1", "");
    let cache_path = dir.path().join("mapping.json");
    let mut cache = MappingCache::load(&cache_path).unwrap();
    let mut names = PlatformNames::load(dir.path().join("platform_names.json")).unwrap();

    assert!(run_scan(&client, &mut cache, &mut names, &settings).is_err());
    assert!(!cache_path.exists());
}

#[test]
fn preview_leaves_cache_untouched_until_apply() {
    use romhop_core::scan::{apply_scan, preview_scan};
    let dir = tempfile::tempdir().unwrap();
    let roms_root = dir.path().join("roms");
    write(&roms_root.join("genesis").join("Sonic.md"), "data");
    let mut settings = default_settings();
    settings.roms_root = roms_root;
    let client = RommClient::new(&fake_romm(ROMS_JSON), "");
    let cache_path = dir.path().join("mapping.json");
    let mut cache = MappingCache::load(&cache_path).unwrap();
    let mut names = PlatformNames::load(dir.path().join("n.json")).unwrap();

    let result = preview_scan(&client, &mut names, &settings).unwrap();
    assert_eq!(result.matched.len(), 1);
    assert!(!cache_path.exists());

    apply_scan(&mut cache, &settings, &result).unwrap();
    assert_eq!(MappingCache::load(&cache_path).unwrap().entries().len(), 1);
}

#[test]
fn unusable_roms_root_fails_before_any_request() {
    use romhop_core::config::RomsRootIssue;
    use romhop_core::error::Error;
    use romhop_core::scan::preview_scan;
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("not_a_dir");
    write(&file, "data");
    let mut settings = default_settings();
    settings.roms_root = file;

    // Port 1 refuses connections: a request would surface as a network error instead.
    let client = RommClient::new("http://127.0.0.1:1", "");
    let cache_path = dir.path().join("mapping.json");
    let mut cache = MappingCache::load(&cache_path).unwrap();
    let mut names = PlatformNames::load(dir.path().join("n.json")).unwrap();

    let not_a_dir = |e| matches!(e, Error::RomsRoot(RomsRootIssue::NotADirectory { .. }));
    assert!(not_a_dir(preview_scan(&client, &mut names, &settings).unwrap_err()));
    assert!(not_a_dir(
        run_scan(&client, &mut cache, &mut names, &settings).unwrap_err()
    ));
    assert!(!cache_path.exists());
}
