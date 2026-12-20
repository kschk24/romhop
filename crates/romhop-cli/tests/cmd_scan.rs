use clap::Parser;
use romhop_cli::cmd_scan::write_report;
use romhop_cli::{Cli, Ctx};
use romhop_core::config;
use romhop_core::local_index::{Collision, LocalGame, MatchResult};
use romhop_core::model::Rom;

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

#[test]
fn roms_root_unset_exits_1_with_hint() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = ctx_in(dir.path());
    let (code, out, err) = run_args(&["romhop", "scan"], &ctx);
    assert_eq!(code, 1);
    assert_eq!(out, "");
    assert_eq!(
        err,
        "ROMs folder not set. Run: romhop setup  (or: romhop config set roms_root <path>)\n"
    );
}

#[test]
fn upload_unmatched_flag_still_checks_setup() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = ctx_in(dir.path());
    let (code, _out, err) = run_args(&["romhop", "scan", "--upload-unmatched"], &ctx);
    assert_eq!(code, 1);
    assert_eq!(
        err,
        "ROMs folder not set. Run: romhop setup  (or: romhop config set roms_root <path>)\n"
    );
}

#[test]
fn missing_romm_url_exits_1_not_logged_in() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = ctx_in(dir.path());
    let mut settings = config::default_settings();
    settings.roms_root = dir.path().join("roms");
    settings.romm_url = String::new();
    config::save_settings(&settings, &ctx.settings_path).unwrap();

    let (code, out, err) = run_args(&["romhop", "scan", "-y"], &ctx);
    assert_eq!(code, 1);
    assert_eq!(out, "");
    assert_eq!(
        err,
        "Not logged in. Run: romhop login --url <url> --token <rmm_...>\n"
    );
}

#[test]
fn report_empty_result_prints_summary_only() {
    let mut out = Vec::new();
    write_report(&MatchResult::default(), &mut out).unwrap();
    assert_eq!(
        String::from_utf8(out).unwrap(),
        "0 matched, 0 unmatched, 0 basename collisions.\n"
    );
}

#[test]
fn report_lists_unmatched_and_collisions() {
    let rom = |id| Rom {
        id,
        fs_name_no_ext: "x".into(),
        ..Default::default()
    };
    let result = MatchResult {
        matched: vec![(
            LocalGame {
                system: "psx".into(),
                game_name: "Game".into(),
                file_names: vec![],
                match_key: "game".into(),
            },
            rom(1),
        )],
        unmatched: vec![LocalGame {
            system: "genesis".into(),
            game_name: "Sonic (USA).md".into(),
            file_names: vec!["Sonic (USA).md".into()],
            match_key: "sonic (usa).md".into(),
        }],
        collisions: vec![Collision {
            basename: "game".into(),
            rom_ids: vec![1, 2],
        }],
    };
    let mut out = Vec::new();
    write_report(&result, &mut out).unwrap();
    assert_eq!(
        String::from_utf8(out).unwrap(),
        "1 matched, 1 unmatched, 1 basename collisions.\n\
         Unmatched (no RomM rom found — rescan in RomM or rename):\n\
         \x20 genesis/Sonic (USA).md\n\
         Collisions (saves disambiguated by core at sync time):\n\
         \x20 game: roms [1, 2]\n"
    );
}
