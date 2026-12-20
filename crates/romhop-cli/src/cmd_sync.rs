//! `romhop sync` (port of cli.py `sync`): watch the saves/states dirs and push changes to RomM. Blocks until Ctrl-C.
use std::io::Write;
use std::path::Path;
use std::time::Duration;

use clap::Args;
use romhop_core::CancelToken;
use romhop_core::config::{self, Settings};
use romhop_core::mapping_cache::MappingCache;
use romhop_core::romm_client::RommClient;
use romhop_core::sync_watch::{self, SyncEvent, WatchOptions};
use romhop_core::token;

use crate::{Ctx, http_error};

#[derive(Args, Debug)]
pub struct SyncArgs {}

/// Port of cli.sync: needs login (`Not logged in...` exit 1), then watches until interrupted.
pub fn run(
    _args: SyncArgs,
    ctx: &Ctx,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> anyhow::Result<i32> {
    let settings = config::load_settings(&ctx.settings_path);
    let Some(client) = client_for(&settings) else {
        writeln!(
            err,
            "Not logged in. Run: romhop login --url <url> --token <rmm_...>"
        )?;
        return Ok(1);
    };
    watch_saves(&settings, &client, ctx, out, err)
}

fn client_for(settings: &Settings) -> Option<RommClient> {
    match token::get_token() {
        Some(t) if !settings.romm_url.is_empty() => Some(RommClient::new(&settings.romm_url, &t)),
        _ => None,
    }
}

/// Watch saves + states dirs and report events. Split from `run` so tests can pass a client pointed at a fake server.
/// Returns once no watchable dir exists (no banner-only hang); otherwise blocks until the process is interrupted.
pub fn watch_saves(
    settings: &Settings,
    client: &RommClient,
    ctx: &Ctx,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> anyhow::Result<i32> {
    let cache = MappingCache::load(&ctx.mapping_cache_path)?;
    writeln!(out, "Watching for save changes (Ctrl-C to stop)...")?;
    let dirs = [settings.saves_dir.clone(), settings.states_dir.clone()];
    let opts = WatchOptions {
        debounce: debounce_from(settings.sync_delay_seconds),
        core_overrides: settings.core_overrides.clone(),
        state_path: Some(ctx.mapping_cache_path.with_file_name("sync_seen.json")),
    };
    // Nothing cancels this token: Ctrl-C ends the process through the default SIGINT handler.
    let cancel = CancelToken::new();
    let mut on_event = |event: SyncEvent| report_event(&event, &mut *out, &mut *err);
    match sync_watch::watch_and_push(&dirs, &cache, client, &opts, &cancel, &mut on_event) {
        Ok(()) => Ok(0),
        Err(e) => {
            writeln!(
                err,
                "{}",
                http_error::describe(&e).unwrap_or_else(|| e.to_string())
            )?;
            Ok(1)
        }
    }
}

/// Settings seconds -> debounce window. Negative, NaN or infinite values fall back to no debounce.
pub fn debounce_from(seconds: f64) -> Duration {
    if seconds.is_finite() && seconds > 0.0 {
        Duration::from_secs_f64(seconds)
    } else {
        Duration::ZERO
    }
}

/// Print one watch event: `Synced <file>` to stdout; skips and failures to stderr. Write errors are ignored
/// so a closed pipe does not stop the watch.
pub fn report_event(event: &SyncEvent, out: &mut dyn Write, err: &mut dyn Write) {
    match event {
        SyncEvent::Pushed { file_name } => {
            let _ = writeln!(out, "Synced {file_name}");
        }
        SyncEvent::Ambiguous { path, candidates } => {
            let mut systems: Vec<&str> = candidates.iter().map(|c| c.system.as_str()).collect();
            systems.sort_unstable();
            let _ = writeln!(
                err,
                "Skipped {}: ambiguous across systems ({}). Set a core mapping: romhop config set-core '{}' <system>",
                file_name(path),
                systems.join(", "),
                core_dir(path),
            );
        }
        SyncEvent::Failed { path, message } => {
            let _ = writeln!(err, "Failed {}: {message}", file_name(path));
        }
    }
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// RetroArch core folder = parent dir name of the save file.
fn core_dir(path: &Path) -> String {
    path.parent()
        .and_then(|p| p.file_name())
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}
