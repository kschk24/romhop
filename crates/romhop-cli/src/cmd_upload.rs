//! `romhop upload` (port of cli.py `upload`), plus the upload step shared with `scan --upload-unmatched`.
use std::cell::RefCell;
use std::io::{IsTerminal, Write};
use std::time::Duration;

use clap::Args;
use romhop_core::config::{self, Settings};
use romhop_core::local_index::{LocalGame, index_local_library, match_to_roms};
use romhop_core::mapping_cache::MappingCache;
use romhop_core::romm_client::RommClient;
use romhop_core::upload_discover::discover_uploadable;
use romhop_core::upload_game::{UploadEvent, UploadOptions, run_upload_batch};
use romhop_core::upload_session::UploadSession;

use crate::Ctx;
use crate::cmd_download::check_roms_root;
use crate::cmd_scan::{client_for, confirm, report_error};

#[derive(Args, Debug)]
pub struct UploadArgs {
    /// Game name(s) (substring match against local unmatched games).
    pub name: Vec<String>,
    /// Filter to ES-DE system dir (repeatable, case-insensitive exact match).
    #[arg(short = 'p', long = "platform")]
    pub platform: Vec<String>,
    /// Non-interactive: upload all resolvable.
    #[arg(short = 'y', long = "yes")]
    pub yes: bool,
}

/// `upload_session.json` next to the mapping cache (Python keeps both in the user data dir).
pub(crate) fn session_for(ctx: &Ctx) -> UploadSession {
    UploadSession::new(&ctx.mapping_cache_path.with_file_name("upload_session.json"))
}

pub fn run(
    args: UploadArgs,
    ctx: &Ctx,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> anyhow::Result<i32> {
    let settings = config::load_settings(&ctx.settings_path);
    if let Some(code) = check_roms_root(&settings, err)? {
        return Ok(code);
    }
    let Some(client) = client_for(&settings) else {
        writeln!(
            err,
            "Not logged in. Run: romhop login --url <url> --token <rmm_...>"
        )?;
        return Ok(1);
    };
    upload_with_client(args, &settings, &client, ctx, out, err)
}

/// Body of `upload` once the settings and client are known. Split from `run` so tests can pass a client pointed at a
/// local fake server.
pub fn upload_with_client(
    args: UploadArgs,
    settings: &Settings,
    client: &RommClient,
    ctx: &Ctx,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> anyhow::Result<i32> {
    let session = session_for(ctx);
    let info = match session.recover(client) {
        Ok(info) => info,
        Err(e) => return report_error(e, err),
    };
    if info.was_dirty {
        writeln!(
            out,
            "Note: previous upload was interrupted — re-run scan or upload to continue."
        )?;
    }
    let roms = match client.list_roms(None) {
        Ok(roms) => roms,
        Err(e) => return report_error(e, err),
    };

    // Discovery only: match to find unmatched games. Matched games are not seeded here.
    let locals = index_local_library(&settings.roms_root, &settings.platform_overrides, None);
    let mut unmatched = match_to_roms(&locals, &roms, &settings.platform_overrides).unmatched;

    // Name filter: case-insensitive substring of game_name, any term matches.
    if !args.name.is_empty() {
        let terms: Vec<String> = args.name.iter().map(|t| t.to_lowercase()).collect();
        unmatched.retain(|g| {
            let name = g.game_name.to_lowercase();
            terms.iter().any(|t| name.contains(t))
        });
    }
    // Platform filter: exact case-insensitive match on the ES-DE system dir.
    if !args.platform.is_empty() {
        let systems: Vec<String> = args.platform.iter().map(|p| p.to_lowercase()).collect();
        unmatched.retain(|g| systems.contains(&g.system.to_lowercase()));
    }

    if unmatched.is_empty() {
        writeln!(out, "No unmatched local games found.")?;
        return Ok(0);
    }
    upload_unmatched(
        &unmatched, settings, client, ctx, &session, args.yes, 1, out, err,
    )
}

/// Upload step shared by `upload` and `scan --upload-unmatched`: discover RomM platforms, offer to create missing ones,
/// pick games, confirm, then run the batch. `platform_error_code` is the exit code when RomM's platform list cannot be
/// read (`upload` exits 1, `scan` only reports it and exits 0, as Python does).
#[allow(clippy::too_many_arguments)]
pub(crate) fn upload_unmatched(
    games: &[LocalGame],
    settings: &Settings,
    client: &RommClient,
    ctx: &Ctx,
    session: &UploadSession,
    yes: bool,
    platform_error_code: i32,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> anyhow::Result<i32> {
    let platforms = match client.list_platforms() {
        Ok(platforms) => platforms,
        Err(e) => {
            writeln!(err, "Could not fetch RomM platforms: {e}")?;
            return Ok(platform_error_code);
        }
    };

    let cats = discover_uploadable(games, &platforms, &settings.platform_overrides);
    if !cats.unresolvable.is_empty() {
        writeln!(out, "Cannot upload (no RomM slug derivable):")?;
        for game in &cats.unresolvable {
            writeln!(out, "  {}/{}", game.system, game.game_name)?;
        }
    }

    // (game, RomM platform id, RomM platform slug)
    let mut candidates: Vec<(LocalGame, i64, String)> = cats
        .resolvable
        .into_iter()
        .map(|(game, platform)| {
            let id = platform["id"].as_i64().unwrap_or_default();
            let slug = platform_slug(&platform, &game.system);
            (game, id, slug)
        })
        .collect();

    if !cats.missing_platform.is_empty() {
        writeln!(out, "Platforms missing in RomM:")?;
        for (game, slug) in &cats.missing_platform {
            writeln!(
                out,
                "  {}/{}  → would create '{slug}'",
                game.system, game.game_name
            )?;
        }
        if yes
            || confirm(
                "Create missing platforms and include those games?",
                false,
                out,
            )?
        {
            for (game, slug) in cats.missing_platform {
                match client.create_platform(&slug) {
                    Ok(created) => {
                        let id = created["id"].as_i64().unwrap_or_default();
                        let created_slug = platform_slug(&created, &slug);
                        writeln!(out, "Created platform '{slug}' (id {id})")?;
                        candidates.push((game, id, created_slug));
                    }
                    Err(e) => writeln!(err, "  Failed to create '{slug}': {e}")?,
                }
            }
        }
    }

    if candidates.is_empty() {
        writeln!(out, "No games to upload.")?;
        return Ok(0);
    }

    // Interactive picker: without a terminal or with --yes, take every candidate. On a terminal this falls back to
    // one all-or-nothing confirm (the Python InquirerPy checkbox has no Rust port yet).
    let take_all = yes
        || !std::io::stdin().is_terminal()
        || confirm(
            &format!("Upload all {} resolvable games?", candidates.len()),
            false,
            out,
        )?;
    let selected = if take_all { candidates } else { Vec::new() };
    if selected.is_empty() {
        writeln!(out, "No games selected.")?;
        return Ok(0);
    }

    writeln!(out, "Will upload {} game(s):", selected.len())?;
    for (game, _, _) in &selected {
        writeln!(
            out,
            "  {}/{}  ({} file(s))",
            game.system,
            game.game_name,
            game.file_names.len()
        )?;
    }
    if !yes && !confirm("Proceed?", true, out)? {
        writeln!(out, "Aborted.")?;
        return Ok(0);
    }

    let mut cache = MappingCache::load(&ctx.mapping_cache_path)?;
    // Both callbacks and the batch write to the terminal, so the streams sit behind RefCells.
    let out_cell = RefCell::new(out);
    let err_cell = RefCell::new(err);
    let mut on_started = |_i: usize, _n: usize, name: &str| {
        let _ = writeln!(out_cell.borrow_mut(), "Uploading {name}…");
    };
    let mut on_event = |event: UploadEvent| {
        let _ = writeln!(out_cell.borrow_mut(), "  {}", event.message);
    };
    let mut on_error = |_name: &str, msg: &str| {
        let _ = writeln!(err_cell.borrow_mut(), "  Failed: {msg}");
    };
    let mut opts = UploadOptions {
        scan_timeout: Duration::from_secs(settings.scan_timeout_seconds.max(0) as u64),
        chunk_size: settings.upload_chunk_size_mb.max(1) as u64 * (1 << 20),
        on_event: Some(&mut on_event),
        on_item_started: Some(&mut on_started),
        on_item_error: Some(&mut on_error),
        ..Default::default()
    };
    let batch = run_upload_batch(
        &selected,
        client,
        &settings.roms_root,
        &mut cache,
        session,
        &mut opts,
    );
    #[allow(clippy::drop_non_drop)] // ends the callback borrows held by `opts`
    drop(opts);
    match batch {
        Ok(_) => Ok(0),
        Err(e) => report_error(e, &mut *err_cell.borrow_mut()),
    }
}

/// RomM platform slug: `slug`, else `fs_slug`, else the ES-DE system dir (Python `p.get("slug") or p.get("fs_slug", ...)`).
fn platform_slug(platform: &serde_json::Value, system: &str) -> String {
    platform
        .get("slug")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .or_else(|| platform.get("fs_slug").and_then(|v| v.as_str()))
        .unwrap_or(system)
        .to_string()
}
