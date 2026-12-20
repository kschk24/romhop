use clap::Parser;
use romhop_cli::cmd_upload::{UploadArgs, upload_with_client};
use romhop_cli::{Cli, Ctx};
use romhop_core::config::{self, default_settings};
use romhop_core::romm_client::RommClient;

fn ctx_in(dir: &std::path::Path) -> Ctx {
    Ctx {
        settings_path: dir.join("settings.ini"),
        mapping_cache_path: dir.join("mapping_cache.json"),
        platform_names_path: dir.join("platform_names.json"),
    }
}

fn run_args(args: &[&str], ctx: &Ctx) -> (i32, String, String) {
    let cli = Cli::try_parse_from(args).expect("parse");
    let mut out = Vec::new();
    let mut err = Vec::new();
    let code = romhop_cli::run(cli, ctx, &mut out, &mut err).expect("run");
    (
        code,
        String::from_utf8(out).unwrap(),
        String::from_utf8(err).unwrap(),
    )
}

/// Local fake RomM: `/api/roms?...` lists no roms, so every local game is unmatched.
fn fake_romm_without_roms() -> String {
    let server = tiny_http::Server::http("127.0.0.1:0").unwrap();
    let base = format!("http://{}", server.server_addr());
    std::thread::spawn(move || {
        for req in server.incoming_requests() {
            let url = req.url().to_string();
            let (body, status) = if url.starts_with("/api/roms?") {
                (
                    r#"{"items":[],"total":0,"limit":500,"offset":0}"#.to_string(),
                    200,
                )
            } else {
                (String::new(), 404)
            };
            let _ = req.respond(tiny_http::Response::from_string(body).with_status_code(status));
        }
    });
    base
}

#[test]
fn roms_root_unset_exits_1_with_hint() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = ctx_in(dir.path());
    let (code, out, err) = run_args(&["romhop", "upload"], &ctx);
    assert_eq!(code, 1);
    assert_eq!(out, "");
    assert_eq!(
        err,
        "ROMs folder not set. Run: romhop setup  (or: romhop config set roms_root <path>)\n"
    );
}

#[test]
fn missing_romm_url_exits_1_not_logged_in() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = ctx_in(dir.path());
    let mut settings = default_settings();
    settings.roms_root = dir.path().join("roms");
    std::fs::create_dir_all(&settings.roms_root).unwrap();
    settings.romm_url = String::new();
    config::save_settings(&settings, &ctx.settings_path).unwrap();

    let (code, out, err) = run_args(&["romhop", "upload", "-y"], &ctx);
    assert_eq!(code, 1);
    assert_eq!(out, "");
    assert_eq!(
        err,
        "Not logged in. Run: romhop login --url <url> --token <rmm_...>\n"
    );
}

#[test]
fn filters_that_match_no_unmatched_game_report_none_found() {
    let dir = tempfile::tempdir().unwrap();
    let base = fake_romm_without_roms();
    let ctx = ctx_in(dir.path());
    let mut settings = default_settings();
    settings.romm_url = base.clone();
    settings.roms_root = dir.path().join("roms");
    let snes = settings.roms_root.join("snes");
    std::fs::create_dir_all(&snes).unwrap();
    std::fs::write(snes.join("Alpha Game.sfc"), b"local").unwrap();
    let client = RommClient::new(&base, "token");

    let call = |args: UploadArgs| {
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let code = upload_with_client(args, &settings, &client, &ctx, &mut out, &mut err).unwrap();
        (
            code,
            String::from_utf8(out).unwrap(),
            String::from_utf8(err).unwrap(),
        )
    };
    let args = |name: &[&str], platform: &[&str]| UploadArgs {
        name: name.iter().map(|s| s.to_string()).collect(),
        platform: platform.iter().map(|s| s.to_string()).collect(),
        yes: true,
    };

    // The one local game is unmatched, but neither filter selects it.
    let (code, out, _) = call(args(&["zelda"], &[]));
    assert_eq!(code, 0);
    assert_eq!(out, "No unmatched local games found.\n");

    let (code, out, _) = call(args(&[], &["genesis"]));
    assert_eq!(code, 0);
    assert_eq!(out, "No unmatched local games found.\n");
}
