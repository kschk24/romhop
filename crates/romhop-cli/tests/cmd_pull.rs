use std::path::Path;
use std::time::{Duration, UNIX_EPOCH};

use romhop_cli::Ctx;
use romhop_cli::cmd_pull::{PullArgs, pull_entries, run};
use romhop_core::config::{Settings, default_settings};
use romhop_core::mapping_cache::{MappingCache, seed_entry};
use romhop_core::romm_client::RommClient;

/// Local fake RomM: `/api/saves?` answers `saves_json`, `/api/states?` an empty list, `/api/saves/<id>/content` serves
/// the given bytes (404 when the id is not listed). Everything else is 404.
fn fake_romm(
    saves_json: &'static str,
    contents: &'static [(&'static str, &'static str)],
) -> String {
    let server = tiny_http::Server::http("127.0.0.1:0").unwrap();
    let base = format!("http://{}", server.server_addr());
    std::thread::spawn(move || {
        for req in server.incoming_requests() {
            let url = req.url().to_string();
            let (body, status) = if url.starts_with("/api/saves?") {
                (saves_json.to_string(), 200)
            } else if url.starts_with("/api/states?") {
                ("[]".to_string(), 200)
            } else if let Some(id) = url
                .strip_prefix("/api/saves/")
                .and_then(|r| r.strip_suffix("/content"))
            {
                match contents.iter().find(|(k, _)| *k == id) {
                    Some((_, data)) => (data.to_string(), 200),
                    None => (String::new(), 404),
                }
            } else {
                (String::new(), 404)
            };
            let _ = req.respond(tiny_http::Response::from_string(body).with_status_code(status));
        }
    });
    base
}

/// Settings with saves/states under `root` and per-core sorting off.
fn setup(root: &Path, base: &str) -> (Settings, Ctx) {
    let mut settings = default_settings();
    settings.romm_url = base.to_string();
    settings.saves_dir = root.join("saves");
    settings.states_dir = root.join("states");
    settings.sort_saves_by_core = false;
    settings.sort_states_by_core = false;
    std::fs::create_dir_all(&settings.saves_dir).unwrap();
    let ctx = Ctx {
        settings_path: root.join("settings.ini"),
        mapping_cache_path: root.join("mapping_cache.json"),
        platform_names_path: root.join("platform_names.json"),
    };
    (settings, ctx)
}

/// Cache with one entry per `(rom_id, game_name)` on system `snes`.
fn seed_cache(ctx: &Ctx, games: &[(i64, &str)]) {
    let mut cache = MappingCache::load(&ctx.mapping_cache_path).unwrap();
    for (rom_id, game) in games {
        cache.add(seed_entry(*rom_id, "snes", game, &[format!("{game}.sfc")]));
    }
    cache.save().unwrap();
}

const ONE_SAVE: &str = r#"[{"id":7,"file_name":"Alpha Game.srm","emulator":null,"updated_at":"2026-01-01T00:00:00Z"}]"#;

/// Run `pull_entries` with `name` against the fake server; returns (exit code, stdout, stderr).
fn pull(
    name: &str,
    settings: &Settings,
    base: &str,
    ctx: &Ctx,
    remote: bool,
    ask: &mut dyn FnMut() -> bool,
) -> (i32, String, String) {
    let client = RommClient::new(base, "token");
    let args = PullArgs {
        name: Some(name.to_string()),
        all: false,
        remote,
    };
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = pull_entries(&args, settings, &client, ctx, &mut out, &mut err, ask).unwrap();
    (
        code,
        String::from_utf8(out).unwrap(),
        String::from_utf8(err).unwrap(),
    )
}

#[test]
fn writes_missing_save_and_reports_summary() {
    let dir = tempfile::tempdir().unwrap();
    let base = fake_romm(ONE_SAVE, &[("7", "SAVEDATA")]);
    let (settings, ctx) = setup(dir.path(), &base);
    seed_cache(&ctx, &[(1, "Alpha Game")]);

    let (code, out, _) = pull("Alpha", &settings, &base, &ctx, false, &mut || false);

    assert_eq!(code, 0);
    assert!(out.contains("Pulled Alpha Game.srm"), "{out}");
    assert!(
        out.ends_with("Pulled 1, skipped 0 (up to date), kept 0 local.\n"),
        "{out}"
    );
    assert_eq!(
        std::fs::read(settings.saves_dir.join("Alpha Game.srm")).unwrap(),
        b"SAVEDATA"
    );
}

#[test]
fn identical_local_file_is_skipped() {
    let dir = tempfile::tempdir().unwrap();
    let base = fake_romm(ONE_SAVE, &[("7", "SAVEDATA")]);
    let (settings, ctx) = setup(dir.path(), &base);
    seed_cache(&ctx, &[(1, "Alpha Game")]);
    std::fs::write(settings.saves_dir.join("Alpha Game.srm"), b"SAVEDATA").unwrap();

    let (code, out, _) = pull("Alpha", &settings, &base, &ctx, false, &mut || false);

    assert_eq!(code, 0);
    assert!(
        out.ends_with("Pulled 0, skipped 1 (up to date), kept 0 local.\n"),
        "{out}"
    );
}

#[test]
fn conflict_keeps_local_when_prompt_declines() {
    let dir = tempfile::tempdir().unwrap();
    let base = fake_romm(ONE_SAVE, &[("7", "REMOTE")]);
    let (settings, ctx) = setup(dir.path(), &base);
    seed_cache(&ctx, &[(1, "Alpha Game")]);
    let local = settings.saves_dir.join("Alpha Game.srm");
    std::fs::write(&local, b"LOCAL").unwrap();
    // 2023-11-14 22:13:20 UTC
    let mtime = UNIX_EPOCH + Duration::from_secs(1_700_000_000);
    std::fs::File::options()
        .write(true)
        .open(&local)
        .unwrap()
        .set_modified(mtime)
        .unwrap();

    let mut asked = 0;
    let (code, out, _) = pull("Alpha", &settings, &base, &ctx, false, &mut || {
        asked += 1;
        false
    });

    assert_eq!(code, 0);
    assert_eq!(asked, 1);
    // Printed in the machine's local zone (like Python); derive expectations the same way.
    let fmt = |t: chrono::DateTime<chrono::Local>| t.format("%Y-%m-%d %H:%M").to_string();
    let want_local = fmt(mtime.into());
    let want_remote = fmt(chrono::DateTime::parse_from_rfc3339("2026-01-01T00:00:00Z")
        .unwrap()
        .into());
    assert!(
        out.contains(&format!(
            "Alpha Game.srm: local {want_local} vs RomM {want_remote}"
        )),
        "{out}"
    );
    assert!(
        out.ends_with("Pulled 0, skipped 0 (up to date), kept 1 local.\n"),
        "{out}"
    );
    assert_eq!(std::fs::read(&local).unwrap(), b"LOCAL");
}

#[test]
fn remote_flag_takes_remote_without_prompting() {
    let dir = tempfile::tempdir().unwrap();
    let base = fake_romm(ONE_SAVE, &[("7", "REMOTE")]);
    let (settings, ctx) = setup(dir.path(), &base);
    seed_cache(&ctx, &[(1, "Alpha Game")]);
    let local = settings.saves_dir.join("Alpha Game.srm");
    std::fs::write(&local, b"LOCAL").unwrap();

    let (code, out, _) = pull("Alpha", &settings, &base, &ctx, true, &mut || {
        panic!("must not prompt with --remote")
    });

    assert_eq!(code, 0);
    assert!(
        out.ends_with("Pulled 1, skipped 0 (up to date), kept 0 local.\n"),
        "{out}"
    );
    assert_eq!(std::fs::read(&local).unwrap(), b"REMOTE");
}

#[test]
fn orphan_content_404_counts_as_missing_not_failed() {
    let dir = tempfile::tempdir().unwrap();
    // Listed on RomM but no `/content` blob served.
    let base = fake_romm(ONE_SAVE, &[]);
    let (settings, ctx) = setup(dir.path(), &base);
    seed_cache(&ctx, &[(1, "Alpha Game")]);

    let (code, out, err) = pull("Alpha", &settings, &base, &ctx, false, &mut || false);

    assert_eq!(code, 0);
    assert!(err.is_empty(), "{err}");
    assert!(
        out.ends_with(
            "Pulled 0, skipped 0 (up to date), kept 0 local. 1 missing on RomM (skipped).\n"
        ),
        "{out}"
    );
}

#[test]
fn unwritable_target_counts_failed_and_run_continues() {
    let dir = tempfile::tempdir().unwrap();
    let base = fake_romm(ONE_SAVE, &[("7", "SAVEDATA")]);
    let (settings, ctx) = setup(dir.path(), &base);
    seed_cache(&ctx, &[(1, "Alpha Game")]);
    // Saves dir is a plain file, so creating the target's parent fails.
    std::fs::remove_dir_all(&settings.saves_dir).unwrap();
    std::fs::write(&settings.saves_dir, b"not a dir").unwrap();

    let (code, out, err) = pull("Alpha", &settings, &base, &ctx, false, &mut || false);

    assert_eq!(code, 0);
    assert!(err.contains("Could not write "), "{err}");
    assert!(
        out.ends_with("Pulled 0, skipped 0 (up to date), kept 0 local. 1 failed.\n"),
        "{out}"
    );
}

#[test]
fn ambiguous_name_exits_2_and_lists_candidates() {
    let dir = tempfile::tempdir().unwrap();
    let base = "http://127.0.0.1:9";
    let (settings, ctx) = setup(dir.path(), base);
    seed_cache(&ctx, &[(1, "Alpha Game"), (2, "Alpha Quest")]);

    let (code, _, err) = pull("Alpha", &settings, base, &ctx, false, &mut || false);

    assert_eq!(code, 2);
    assert!(
        err.contains("2 cached games match 'Alpha'. Be more specific:"),
        "{err}"
    );
    assert!(
        err.contains("  Alpha Game") && err.contains("  Alpha Quest"),
        "{err}"
    );
}

#[test]
fn exact_name_wins_over_substring_matches() {
    let dir = tempfile::tempdir().unwrap();
    let base = fake_romm(ONE_SAVE, &[("7", "SAVEDATA")]);
    let (settings, ctx) = setup(dir.path(), &base);
    seed_cache(&ctx, &[(1, "Alpha Game"), (2, "Alpha Game 2")]);

    let (code, _, _) = pull("alpha game", &settings, &base, &ctx, false, &mut || false);

    assert_eq!(code, 0);
    assert!(settings.saves_dir.join("Alpha Game.srm").exists());
}

#[test]
fn unknown_name_exits_1() {
    let dir = tempfile::tempdir().unwrap();
    let base = "http://127.0.0.1:9";
    let (settings, ctx) = setup(dir.path(), base);
    seed_cache(&ctx, &[(1, "Alpha Game")]);

    let (code, _, err) = pull("Zeta", &settings, base, &ctx, false, &mut || false);

    assert_eq!(code, 1);
    assert!(err.contains("No cached game matching 'Zeta'."), "{err}");
}

#[test]
fn empty_cache_exits_1_and_points_at_scan() {
    let dir = tempfile::tempdir().unwrap();
    let base = "http://127.0.0.1:9";
    let (settings, ctx) = setup(dir.path(), base);

    let (code, _, err) = pull("Alpha", &settings, base, &ctx, false, &mut || false);

    assert_eq!(code, 1);
    assert!(err.contains("No cached games. Run: romhop scan"), "{err}");
}

#[test]
fn no_name_and_no_all_exits_2_before_touching_settings() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = Ctx {
        settings_path: dir.path().join("settings.ini"),
        mapping_cache_path: dir.path().join("mapping_cache.json"),
        platform_names_path: dir.path().join("platform_names.json"),
    };
    let args = PullArgs {
        name: None,
        all: false,
        remote: false,
    };
    let (mut out, mut err) = (Vec::new(), Vec::new());

    let code = run(args, &ctx, &mut out, &mut err).unwrap();

    assert_eq!(code, 2);
    assert_eq!(
        String::from_utf8(err).unwrap(),
        "Name a game or pass --all.\n"
    );
}
