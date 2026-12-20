//! End-to-end: CLI config round trip, then fake RomM -> download -> scan seeds identical cache entries.
//! No network, no real keyring: the token is passed straight to the core client.
use std::thread;

use romhop_cli::{Cli, Ctx, run};
use romhop_core::config::{load_settings, save_settings};
use romhop_core::download::{DownloadOptions, download_rom};
use romhop_core::local_index::{index_local_library, match_to_roms};
use romhop_core::mapping_cache::MappingCache;
use romhop_core::platform_names::PlatformNames;
use romhop_core::romm_client::RommClient;
use romhop_core::scan::run_scan;

fn fake_romm(rom_bytes: &'static [u8]) -> String {
    let server = tiny_http::Server::http("127.0.0.1:0").unwrap();
    let base = format!("http://{}", server.server_addr().to_ip().unwrap());
    thread::spawn(move || {
        for req in server.incoming_requests() {
            let url = req.url().to_string();
            if url.starts_with("/api/roms/1/content/") {
                let _ = req.respond(tiny_http::Response::from_data(rom_bytes.to_vec()));
            } else if url.starts_with("/api/roms") {
                let body = r#"{"items":[{"id":1,"name":"Tetris","platform_slug":"gb","platform_name":"Game Boy","fs_name":"Tetris (World).gb","fs_name_no_ext":"Tetris (World)","files":[{"file_name":"Tetris (World).gb"}],"has_multiple_files":false}],"total":1,"limit":100,"offset":0}"#;
                let _ = req.respond(tiny_http::Response::from_string(body));
            } else {
                let _ = req.respond(tiny_http::Response::empty(404));
            }
        }
    });
    base
}

fn parse(args: &[&str]) -> Cli {
    use clap::Parser as _;
    Cli::parse_from(std::iter::once("romhop").chain(args.iter().copied()))
}

#[test]
fn cli_config_set_then_show() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = Ctx {
        settings_path: dir.path().join("settings.ini"),
        mapping_cache_path: dir.path().join("mapping_cache.json"),
        platform_names_path: dir.path().join("platform_names.json"),
    };
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = run(
        parse(&["config", "set", "romm_url", "http://x"]),
        &ctx,
        &mut out,
        &mut err,
    )
    .unwrap();
    assert_eq!(code, 0);
    let (mut out, mut err) = (Vec::new(), Vec::new());
    run(parse(&["config", "show"]), &ctx, &mut out, &mut err).unwrap();
    assert!(
        String::from_utf8(out)
            .unwrap()
            .contains("romm_url = http://x")
    );
    let (mut out, mut err) = (Vec::new(), Vec::new());
    assert_eq!(
        run(
            parse(&["config", "set", "nope", "1"]),
            &ctx,
            &mut out,
            &mut err
        )
        .unwrap(),
        2
    );
}

#[test]
fn download_then_scan_seed_identical_entries() {
    let base = fake_romm(b"GBROMDATA");
    let dir = tempfile::tempdir().unwrap();
    let roms_root = dir.path().join("roms");
    let client = RommClient::new(&base, "tok");
    let roms = client.list_roms(None).unwrap();
    assert_eq!(roms.len(), 1);

    let mut cache = MappingCache::load(&dir.path().join("cache1.json")).unwrap();
    let overrides = Default::default();
    let path = download_rom(
        &roms[0],
        &client,
        DownloadOptions {
            roms_root: &roms_root,
            cache: &mut cache,
            overrides: &overrides,
            is_multi_file: None,
            on_progress: None,
            cancel: None,
            rate_limit_kbps: romhop_core::download::fixed_limit(0),
        },
    )
    .unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), b"GBROMDATA");
    let downloaded = cache.entries();

    // The scan on the same tree must produce the same cache entry as the download did.
    let local = index_local_library(&roms_root, &overrides, None);
    assert_eq!(match_to_roms(&local, &roms, &overrides).matched.len(), 1);
    let settings_path = dir.path().join("settings.ini");
    let mut settings = load_settings(&settings_path);
    settings.roms_root = roms_root.clone();
    save_settings(&settings, &settings_path).unwrap();
    let mut scan_cache = MappingCache::load(&dir.path().join("cache2.json")).unwrap();
    let mut names = PlatformNames::load(dir.path().join("names.json")).unwrap();
    let result = run_scan(&client, &mut scan_cache, &mut names, &settings).unwrap();
    assert!(result.unmatched.is_empty());
    assert_eq!(scan_cache.entries(), downloaded);
    assert_eq!(names.name_for("gb"), "Game Boy");
}
