use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::time::Duration;

use romhop_cli::Ctx;
use romhop_cli::cmd_sync::{SyncArgs, debounce_from, report_event, run};
use romhop_core::config::{default_settings, save_settings};
use romhop_core::mapping_cache::RomEntry;
use romhop_core::sync_watch::SyncEvent;

fn ctx_in(root: &Path) -> Ctx {
    Ctx {
        settings_path: root.join("settings.ini"),
        mapping_cache_path: root.join("mapping_cache.json"),
        platform_names_path: root.join("platform_names.json"),
    }
}

fn entry(system: &str) -> RomEntry {
    RomEntry {
        rom_id: 1,
        system: system.to_string(),
        game_name: "Game".to_string(),
        candidate_basenames: BTreeSet::new(),
    }
}

#[test]
fn not_logged_in_without_romm_url_exits_1() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = ctx_in(dir.path());
    let mut settings = default_settings();
    settings.romm_url = String::new();
    save_settings(&settings, &ctx.settings_path).unwrap();
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = run(SyncArgs {}, &ctx, &mut out, &mut err).unwrap();
    assert_eq!(code, 1);
    assert!(
        String::from_utf8(err)
            .unwrap()
            .starts_with("Not logged in. Run: romhop login")
    );
}

#[test]
fn debounce_converts_seconds_and_clamps_bad_values() {
    assert_eq!(debounce_from(8.0), Duration::from_secs(8));
    assert_eq!(debounce_from(0.5), Duration::from_millis(500));
    assert_eq!(debounce_from(-1.0), Duration::ZERO);
    assert_eq!(debounce_from(f64::NAN), Duration::ZERO);
    assert_eq!(debounce_from(f64::INFINITY), Duration::ZERO);
}

#[test]
fn pushed_event_prints_synced_to_stdout() {
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let event = SyncEvent::Pushed {
        file_name: "Game.srm".to_string(),
    };
    report_event(&event, &mut out, &mut err);
    assert_eq!(String::from_utf8(out).unwrap(), "Synced Game.srm\n");
    assert!(err.is_empty());
}

#[test]
fn ambiguous_event_lists_sorted_systems_and_core_hint() {
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let event = SyncEvent::Ambiguous {
        path: PathBuf::from("saves/snes9x/Game.srm"),
        candidates: vec![entry("snes"), entry("gba")],
    };
    report_event(&event, &mut out, &mut err);
    assert!(out.is_empty());
    assert_eq!(
        String::from_utf8(err).unwrap(),
        "Skipped Game.srm: ambiguous across systems (gba, snes). Set a core mapping: romhop config set-core 'snes9x' <system>\n"
    );
}

#[test]
fn failed_event_prints_file_and_message_to_stderr() {
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let event = SyncEvent::Failed {
        path: PathBuf::from("saves/snes9x/Game.srm"),
        message: "HTTP 500".to_string(),
    };
    report_event(&event, &mut out, &mut err);
    assert!(out.is_empty());
    assert_eq!(
        String::from_utf8(err).unwrap(),
        "Failed Game.srm: HTTP 500\n"
    );
}

fn offline_client() -> romhop_core::romm_client::RommClient {
    romhop_core::romm_client::RommClient::new("http://127.0.0.1:1", "tok")
}

#[test]
fn cancelled_watch_aborts_with_exit_1() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = ctx_in(dir.path());
    let mut settings = default_settings();
    settings.saves_dir = dir.path().to_path_buf();
    settings.states_dir = dir.path().to_path_buf();
    let cancel = romhop_core::CancelToken::new();
    cancel.cancel();
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = romhop_cli::cmd_sync::watch_saves_with(
        &settings,
        &offline_client(),
        &ctx,
        &cancel,
        &mut out,
        &mut err,
    )
    .unwrap();
    assert_eq!(code, 1);
    assert_eq!(String::from_utf8(err).unwrap(), "Aborted!\n");
    assert!(
        !ctx.mapping_cache_path.exists(),
        "no cache write on interrupt"
    );
}

/// Python `watch_and_push` logs and returns when no dir exists: banner printed, exit 0, no error.
#[test]
fn startup_with_missing_dirs_exits_0_after_banner() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = ctx_in(dir.path());
    let mut settings = default_settings();
    settings.saves_dir = dir.path().join("nope-saves");
    settings.states_dir = dir.path().join("nope-states");
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = romhop_cli::cmd_sync::watch_saves_with(
        &settings,
        &offline_client(),
        &ctx,
        &romhop_core::CancelToken::new(),
        &mut out,
        &mut err,
    )
    .unwrap();
    assert_eq!(code, 0);
    assert_eq!(
        String::from_utf8(out).unwrap(),
        "Watching for save changes (Ctrl-C to stop)...\n"
    );
    assert!(err.is_empty());
}

#[test]
fn startup_with_empty_dir_settings_exits_0() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = ctx_in(dir.path());
    let mut settings = default_settings();
    settings.saves_dir = PathBuf::new();
    settings.states_dir = PathBuf::new();
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = romhop_cli::cmd_sync::watch_saves_with(
        &settings,
        &offline_client(),
        &ctx,
        &romhop_core::CancelToken::new(),
        &mut out,
        &mut err,
    )
    .unwrap();
    assert_eq!(code, 0);
    assert!(err.is_empty());
}
