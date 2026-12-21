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

/// `(game, RomM platform id, RomM platform slug)`.
pub type Candidate = (LocalGame, i64, String);

/// Interactive game picker seam. Gets the candidates and whether to group them by system (standalone `upload`; `scan`
/// lists them flat). Returns `Ok(None)` when no interactive picker is possible (no terminal: take every candidate), else
/// the chosen indexes into the slice (empty = nothing selected).
pub type PickFn<'a> = &'a dyn Fn(&[Candidate], bool) -> anyhow::Result<Option<Vec<usize>>>;

/// Interactive prompts of the upload flow, injectable so tests need no terminal or stdin.
pub struct Prompts<'a> {
    pub pick: PickFn<'a>,
    /// The final "Proceed?" confirm (default yes); writes its question to the given stream.
    pub proceed: &'a dyn Fn(&mut dyn Write) -> std::io::Result<bool>,
}

fn terminal_proceed(out: &mut dyn Write) -> std::io::Result<bool> {
    confirm("Proceed?", true, out)
}

impl Prompts<'static> {
    /// `inquire` checkbox picker on a terminal, stdin confirm.
    pub fn terminal() -> Self {
        Prompts {
            pick: &pick_on_terminal,
            proceed: &terminal_proceed,
        }
    }
}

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
    upload_with_prompts(args, settings, client, ctx, &Prompts::terminal(), out, err)
}

/// `upload_with_client` with injectable prompts (tests).
pub fn upload_with_prompts(
    args: UploadArgs,
    settings: &Settings,
    client: &RommClient,
    ctx: &Ctx,
    prompts: &Prompts<'_>,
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
    upload_unmatched_with(
        &unmatched, settings, client, ctx, &session, args.yes, 1, true, prompts, out, err,
    )
}

/// Upload step shared by `upload` and `scan --upload-unmatched`: discover RomM platforms, offer to create missing ones,
/// pick games, confirm, then run the batch. `platform_error_code` is the exit code when RomM's platform list cannot be
/// read (`upload` exits 1, `scan` only reports it and exits 0, as Python does).
/// Flat (ungrouped) picker on the terminal, as `scan` does.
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
    upload_unmatched_with(
        games,
        settings,
        client,
        ctx,
        session,
        yes,
        platform_error_code,
        false,
        &Prompts::terminal(),
        out,
        err,
    )
}

#[allow(clippy::too_many_arguments)]
fn upload_unmatched_with(
    games: &[LocalGame],
    settings: &Settings,
    client: &RommClient,
    ctx: &Ctx,
    session: &UploadSession,
    yes: bool,
    platform_error_code: i32,
    grouped: bool,
    prompts: &Prompts<'_>,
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

    let mut candidates: Vec<Candidate> = cats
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

    // `--yes` takes every candidate; otherwise the picker decides (no terminal: every candidate, as Python).
    let selected = if yes {
        candidates
    } else {
        match (prompts.pick)(&candidates, grouped)? {
            None => candidates,
            Some(mut idx) => {
                idx.sort_unstable();
                idx.dedup();
                let mut all: Vec<Option<Candidate>> = candidates.into_iter().map(Some).collect();
                idx.into_iter()
                    .filter_map(|i| all.get_mut(i).and_then(Option::take))
                    .collect()
            }
        }
    };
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
    if !yes && !(prompts.proceed)(out)? {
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

/// Terminal picker: `inquire::MultiSelect` checkbox, nothing pre-checked (as Python `"enabled": False`). Standalone
/// `upload` (grouped) sorts by system then lower-cased name, like Python; `scan` keeps discovery order. inquire has no
/// group separators, so every label is `system/game` (Python's grouped picker shows the bare name under a header).
/// Esc cancels the prompt and counts as an empty selection.
fn pick_on_terminal(candidates: &[Candidate], grouped: bool) -> anyhow::Result<Option<Vec<usize>>> {
    use inquire::InquireError;
    if !std::io::stdin().is_terminal() {
        return Ok(None);
    }
    let mut order: Vec<usize> = (0..candidates.len()).collect();
    if grouped {
        order.sort_by_key(|&i| {
            let g = &candidates[i].0;
            (g.system.clone(), g.game_name.to_lowercase())
        });
    }
    let labels: Vec<String> = order
        .iter()
        .map(|&i| format!("{}/{}", candidates[i].0.system, candidates[i].0.game_name))
        .collect();
    let message = if grouped {
        "Select games to upload:"
    } else {
        "Select games to upload (space to toggle, enter to confirm):"
    };
    let prompt = inquire::MultiSelect::new(message, labels)
        .with_help_message("[space] toggle  [\u{2192}] all  [\u{2190}] none  [enter] confirm")
        .with_page_size(15);
    match prompt.raw_prompt() {
        Ok(chosen) => Ok(Some(chosen.into_iter().map(|o| order[o.index]).collect())),
        Err(InquireError::OperationCanceled | InquireError::OperationInterrupted) => {
            Ok(Some(Vec::new()))
        }
        Err(e) => Err(e.into()),
    }
}
