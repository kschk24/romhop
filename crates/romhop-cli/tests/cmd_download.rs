use std::path::{Path, PathBuf};

use romhop_cli::Ctx;
use romhop_cli::cmd_download::{check_roms_root, download_names};
use romhop_core::config::{Settings, default_settings};
use romhop_core::mapping_cache::MappingCache;
use romhop_core::romm_client::RommClient;

const ROMS: &str = r#"{"items":[
  {"id":1,"name":"Alpha Game","platform_slug":"snes","fs_name":"Alpha Game.sfc","fs_name_no_ext":"Alpha Game","has_multiple_files":false,"files":[]},
  {"id":2,"name":"Beta Game","platform_slug":"snes","fs_name":"Beta Game.sfc","fs_name_no_ext":"Beta Game","has_multiple_files":false,"files":[]}
 ],"total":2,"limit":500,"offset":0}"#;

/// Local fake RomM: `/api/roms?...` lists both roms, content of rom 1 is served, everything else is 404.
fn fake_romm() -> String {
    let server = tiny_http::Server::http("127.0.0.1:0").unwrap();
    let base = format!("http://{}", server.server_addr());
    std::thread::spawn(move || {
        for req in server.incoming_requests() {
            let url = req.url().to_string();
            let (body, status) = if url.starts_with("/api/roms?") {
                (ROMS.to_string(), 200)
            } else if url.starts_with("/api/roms/1/content/") {
                ("ROMDATA".to_string(), 200)
            } else {
                (String::new(), 404)
            };
            let _ = req.respond(tiny_http::Response::from_string(body).with_status_code(status));
        }
    });
    base
}

fn setup(root: &Path, base: &str) -> (Settings, Ctx) {
    let mut settings = default_settings();
    settings.romm_url = base.to_string();
    settings.roms_root = root.join("roms");
    std::fs::create_dir_all(&settings.roms_root).unwrap();
    let ctx = Ctx {
        settings_path: root.join("settings.ini"),
        mapping_cache_path: root.join("mapping_cache.json"),
        platform_names_path: root.join("platform_names.json"),
    };
    (settings, ctx)
}

fn call(
    names: &[&str],
    settings: &Settings,
    client: &RommClient,
    ctx: &Ctx,
) -> (i32, String, String) {
    let names: Vec<String> = names.iter().map(|s| s.to_string()).collect();
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = download_names(&names, settings, client, ctx, &mut out, &mut err).unwrap();
    (
        code,
        String::from_utf8(out).unwrap(),
        String::from_utf8(err).unwrap(),
    )
}

#[test]
fn downloads_rom_and_records_cache_entry() {
    let dir = tempfile::tempdir().unwrap();
    let base = fake_romm();
    let (settings, ctx) = setup(dir.path(), &base);
    let client = RommClient::new(&base, "token");

    let (code, out, _) = call(&["Alpha"], &settings, &client, &ctx);

    assert_eq!(code, 0);
    assert!(out.contains("Downloaded Alpha Game ->"), "{out}");
    let written: PathBuf = settings.roms_root.join("snes").join("Alpha Game.sfc");
    assert_eq!(std::fs::read(&written).unwrap(), b"ROMDATA");
    let cache = MappingCache::load(&ctx.mapping_cache_path).unwrap();
    assert!(
        cache
            .entries()
            .iter()
            .any(|e| e.rom_id == 1 && e.system == "snes")
    );
}

#[test]
fn already_local_rom_is_mapped_not_downloaded() {
    let dir = tempfile::tempdir().unwrap();
    let base = fake_romm();
    let (settings, ctx) = setup(dir.path(), &base);
    let client = RommClient::new(&base, "token");
    let existing = settings.roms_root.join("snes").join("Alpha Game.sfc");
    std::fs::create_dir_all(existing.parent().unwrap()).unwrap();
    std::fs::write(&existing, b"local").unwrap();

    let (code, out, _) = call(&["Alpha"], &settings, &client, &ctx);

    assert_eq!(code, 0);
    assert!(out.contains("Already local: Alpha Game"), "{out}");
    assert_eq!(std::fs::read(&existing).unwrap(), b"local");
}

#[test]
fn batch_continues_past_failure_and_exits_1() {
    let dir = tempfile::tempdir().unwrap();
    let base = fake_romm();
    let (settings, ctx) = setup(dir.path(), &base);
    let client = RommClient::new(&base, "token");

    // Beta has no content on the fake server (404): reported, Alpha still downloads.
    let (code, out, err) = call(&["Beta", "Alpha"], &settings, &client, &ctx);

    assert_eq!(code, 1);
    assert!(err.contains("try a rescan in RomM"), "{err}");
    assert!(
        out.contains("Downloaded 1, skipped 0 (already local), failed 1."),
        "{out}"
    );
    assert!(
        settings
            .roms_root
            .join("snes")
            .join("Alpha Game.sfc")
            .exists()
    );
}

#[test]
fn no_match_exits_1() {
    let dir = tempfile::tempdir().unwrap();
    let base = fake_romm();
    let (settings, ctx) = setup(dir.path(), &base);
    let client = RommClient::new(&base, "token");

    let (code, _, err) = call(&["Nope"], &settings, &client, &ctx);

    assert_eq!(code, 1);
    assert!(err.contains("No game matching 'Nope'."), "{err}");
}

#[test]
fn ambiguous_term_exits_2_with_candidates() {
    let dir = tempfile::tempdir().unwrap();
    let base = fake_romm();
    let (settings, ctx) = setup(dir.path(), &base);
    let client = RommClient::new(&base, "token");

    let (code, _, err) = call(&["Game"], &settings, &client, &ctx);

    assert_eq!(code, 2);
    assert!(err.contains("2 games match 'Game'"), "{err}");
    assert!(err.contains("Alpha Game"), "{err}");
}

#[test]
fn unset_roms_root_exits_1() {
    let mut settings = default_settings();
    settings.roms_root = PathBuf::new();
    let mut err = Vec::new();

    let code = check_roms_root(&settings, &mut err).unwrap();

    assert_eq!(code, Some(1));
    assert!(
        String::from_utf8(err)
            .unwrap()
            .contains("ROMs folder not set")
    );
}
