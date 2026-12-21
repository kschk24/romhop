use clap::Parser;
use romhop_cli::cmd_upload::{
    Candidate, PickFn, Prompts, UploadArgs, upload_with_client, upload_with_prompts,
};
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

/// Fake RomM with one `snes` platform that logs every upload start (by file name header).
fn fake_romm_with_platform() -> (String, std::sync::Arc<std::sync::Mutex<Vec<String>>>) {
    let server = tiny_http::Server::http("127.0.0.1:0").unwrap();
    let base = format!("http://{}", server.server_addr());
    let started = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let log = started.clone();
    std::thread::spawn(move || {
        for mut req in server.incoming_requests() {
            let mut sink = Vec::new();
            let _ = req.as_reader().read_to_end(&mut sink);
            let url = req.url().to_string();
            let (body, status) = if url.starts_with("/api/roms?") {
                (
                    r#"{"items":[],"total":0,"limit":500,"offset":0}"#.to_string(),
                    200,
                )
            } else if url == "/api/platforms" {
                (
                    r#"[{"id":5,"slug":"snes","fs_slug":"snes"}]"#.to_string(),
                    200,
                )
            } else if url == "/api/roms/upload/start" {
                if let Some(h) = req
                    .headers()
                    .iter()
                    .find(|h| h.field.equiv("x-upload-filename"))
                {
                    log.lock().unwrap().push(h.value.to_string());
                }
                (r#"{"upload_id":"u1"}"#.to_string(), 200)
            } else if url.starts_with("/api/roms/upload/") {
                (String::new(), 201)
            } else {
                (String::new(), 404)
            };
            let _ = req.respond(tiny_http::Response::from_string(body).with_status_code(status));
        }
    });
    (base, started)
}

/// Runs `upload` against the fake with two unmatched snes games and the given injected picker.
fn upload_with_picker(pick: PickFn<'_>, yes: bool) -> (i32, String, Vec<String>) {
    let dir = tempfile::tempdir().unwrap();
    let (base, started) = fake_romm_with_platform();
    let ctx = ctx_in(dir.path());
    let mut settings = default_settings();
    settings.romm_url = base.clone();
    settings.roms_root = dir.path().join("roms");
    settings.scan_timeout_seconds = 0;
    let snes = settings.roms_root.join("snes");
    std::fs::create_dir_all(&snes).unwrap();
    std::fs::write(snes.join("Alpha.sfc"), b"a").unwrap();
    std::fs::write(snes.join("Beta.sfc"), b"b").unwrap();
    let client = RommClient::new(&base, "token");
    let proceed = |_: &mut dyn std::io::Write| Ok(true);
    let prompts = Prompts {
        pick,
        proceed: &proceed,
    };
    let args = UploadArgs {
        name: vec![],
        platform: vec![],
        yes,
    };
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code =
        upload_with_prompts(args, &settings, &client, &ctx, &prompts, &mut out, &mut err).unwrap();
    let mut names = started.lock().unwrap().clone();
    names.sort();
    (code, String::from_utf8(out).unwrap(), names)
}

#[test]
fn picker_selection_limits_which_games_upload() {
    // Pick only "Beta" (found by label, independent of discovery order).
    let pick = |c: &[Candidate], grouped: bool| {
        assert!(grouped, "standalone upload groups by system");
        let i = c
            .iter()
            .position(|(g, _, _)| g.game_name == "Beta.sfc")
            .unwrap();
        Ok(Some(vec![i]))
    };
    let (code, out, names) = upload_with_picker(&pick, false);
    assert_eq!(code, 0, "{out}");
    assert!(
        out.contains("Will upload 1 game(s):\n  snes/Beta.sfc  (1 file(s))\n"),
        "{out}"
    );
    assert_eq!(names, vec!["Beta.sfc".to_string()]);
}

#[test]
fn empty_selection_uploads_nothing_and_exits_0() {
    let pick = |_: &[Candidate], _: bool| Ok(Some(Vec::new()));
    let (code, out, names) = upload_with_picker(&pick, false);
    assert_eq!(code, 0);
    assert!(out.ends_with("No games selected.\n"), "{out}");
    assert!(names.is_empty());
}

#[test]
fn non_interactive_picker_and_yes_take_every_game() {
    // `None` = no terminal: all candidates, like Python.
    let none = |_: &[Candidate], _: bool| Ok(None);
    let (code, _, names) = upload_with_picker(&none, false);
    assert_eq!(code, 0);
    assert_eq!(names, vec!["Alpha.sfc".to_string(), "Beta.sfc".to_string()]);
    // `--yes` never consults the picker.
    let boom = |_: &[Candidate], _: bool| -> anyhow::Result<Option<Vec<usize>>> {
        panic!("picker must not run with --yes")
    };
    let (code, _, names) = upload_with_picker(&boom, true);
    assert_eq!(code, 0);
    assert_eq!(names.len(), 2);
}
