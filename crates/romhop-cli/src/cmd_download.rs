use std::collections::BTreeSet;
use std::io::Write;

use clap::Args;
use romhop_core::config::{self, Settings};
use romhop_core::download::{DownloadOptions, download_rom, fixed_limit};
use romhop_core::error::Error;
use romhop_core::library::norm;
use romhop_core::local_index::index_local_library;
use romhop_core::mapping_cache::{MappingCache, seed_entry};
use romhop_core::model::Rom;
use romhop_core::platform_map::esde_system_for_slug;
use romhop_core::platform_names::{PlatformNames, display_name};
use romhop_core::romm_client::RommClient;
use romhop_core::token;

use crate::{Ctx, http_error};

#[derive(Args, Debug)]
pub struct DownloadArgs {
    /// Game name(s) (substring match); several = batch.
    #[arg(required = true)]
    pub name: Vec<String>,
}

/// Port of cli.download: roms_root checks (exit 1), login check (`Not logged in...` exit 1), resolve each term via
/// `list_roms(Some(term))` (exact > substring, dedupe by id), then `download_rom` each with progress to `out`.
pub fn run(
    args: DownloadArgs,
    ctx: &Ctx,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> anyhow::Result<i32> {
    let settings = config::load_settings(&ctx.settings_path);
    if let Some(code) = check_roms_root(&settings, err)? {
        return Ok(code);
    }
    let token = match token::get_token() {
        Some(t) if !settings.romm_url.is_empty() => t,
        _ => {
            writeln!(
                err,
                "Not logged in. Run: romhop login --url <url> --token <rmm_...>"
            )?;
            return Ok(1);
        }
    };
    let client = RommClient::new(&settings.romm_url, &token);
    download_names(&args.name, &settings, &client, ctx, out, err)
}

/// roms_root must be set and usable. Returns `Some(1)` after printing the problem.
pub fn check_roms_root(settings: &Settings, err: &mut dyn Write) -> anyhow::Result<Option<i32>> {
    if !config::roms_root_configured(settings) {
        writeln!(
            err,
            "ROMs folder not set. Run: romhop setup  (or: romhop config set roms_root <path>)"
        )?;
        return Ok(Some(1));
    }
    if let Some(problem) = config::roms_root_problem(&settings.roms_root) {
        writeln!(err, "{problem}")?;
        return Ok(Some(1));
    }
    Ok(None)
}

/// Resolve the terms to a deduped batch of roms and download each one. Split from `run` so tests can pass a client
/// pointed at a local fake server.
pub fn download_names(
    names: &[String],
    settings: &Settings,
    client: &RommClient,
    ctx: &Ctx,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> anyhow::Result<i32> {
    let mut platform_names = PlatformNames::load(ctx.platform_names_path.clone())?;
    let mut batch: Vec<Rom> = Vec::new();
    let mut seen_ids: BTreeSet<i64> = BTreeSet::new();
    for term in names {
        let roms = match client.list_roms(Some(term)) {
            Ok(roms) => roms,
            Err(e) => {
                writeln!(err, "{}", list_error_message(&e))?;
                return Ok(1);
            }
        };
        platform_names.update_from_roms(&roms);
        platform_names.save()?;
        let term_lower = term.to_lowercase();
        let matches: Vec<Rom> = roms
            .iter()
            .filter(|r| r.name.to_lowercase().contains(&term_lower))
            .cloned()
            .collect();
        if matches.is_empty() {
            writeln!(err, "No game matching '{term}'.")?;
            return Ok(1);
        }
        let picked = match select_match(term, &matches, &platform_names, err)? {
            Ok(picked) => picked,
            Err(code) => return Ok(code),
        };
        for rom in picked {
            if seen_ids.insert(rom.id) {
                batch.push(rom);
            }
        }
    }

    let mut cache = MappingCache::load(&ctx.mapping_cache_path)?;
    let rate_limit_kbps = fixed_limit(settings.download_rate_limit_kbps.max(0) as u64);
    let (mut n_downloaded, mut n_skipped, mut n_failed) = (0u32, 0u32, 0u32);

    for rom in &batch {
        let system = esde_system_for_slug(&rom.platform_slug, &settings.platform_overrides);
        let locals = index_local_library(
            &settings.roms_root,
            &settings.platform_overrides,
            Some(&system),
        );
        let target_keys = [norm(&rom.fs_name), norm(&rom.fs_name_no_ext)];
        if let Some(local) = locals.iter().find(|g| target_keys.contains(&g.match_key)) {
            cache.add(seed_entry(
                rom.id,
                &system,
                &rom.fs_name_no_ext,
                &local.file_names,
            ));
            writeln!(
                out,
                "Already local: {} — mapped for save sync (no download).",
                rom.name
            )?;
            n_skipped += 1;
            continue;
        }

        let name = rom.name.clone();
        let mut progress = |done: u64, total: Option<u64>| {
            let total = total.map_or_else(|| "?".to_string(), |t| t.to_string());
            let _ = write!(out, "\r{name}: {done} / {total} bytes");
        };
        let on_progress: Option<&mut dyn FnMut(u64, Option<u64>)> = Some(&mut progress);
        let result = download_rom(
            rom,
            client,
            DownloadOptions {
                roms_root: &settings.roms_root,
                cache: &mut cache,
                overrides: &settings.platform_overrides,
                is_multi_file: None,
                on_progress,
                cancel: None,
                rate_limit_kbps: rate_limit_kbps.clone(),
            },
        );
        match result {
            Ok(written) => {
                writeln!(out, "\rDownloaded {} -> {}", rom.name, written.display())?;
                n_downloaded += 1;
            }
            Err(e) => {
                writeln!(err, "{}", download_error_message(&rom.name, &e))?;
                n_failed += 1;
            }
        }
    }

    cache.save()?;
    if batch.len() > 1 || n_failed > 0 {
        writeln!(
            out,
            "Downloaded {n_downloaded}, skipped {n_skipped} (already local), failed {n_failed}."
        )?;
    }
    Ok(if n_failed > 0 { 1 } else { 0 })
}

/// Pick one rom for a term: single match, or unique exact name. Ambiguous -> prints candidates, `Err(2)`.
/// (No interactive picker yet; the Python tty/InquirerPy path is not ported.)
fn select_match(
    term: &str,
    matches: &[Rom],
    names: &PlatformNames,
    err: &mut dyn Write,
) -> anyhow::Result<Result<Vec<Rom>, i32>> {
    if matches.len() == 1 {
        return Ok(Ok(matches.to_vec()));
    }
    let term_lower = term.to_lowercase();
    let exact: Vec<Rom> = matches
        .iter()
        .filter(|r| r.name.to_lowercase() == term_lower)
        .cloned()
        .collect();
    if exact.len() == 1 {
        return Ok(Ok(exact));
    }
    writeln!(
        err,
        "{} games match '{term}'. Be more specific (or use the exact name):",
        matches.len()
    )?;
    for r in matches {
        writeln!(err, "  {} - {}", r.name, display_name(r, Some(names)))?;
    }
    Ok(Err(2))
}

/// Friendly text for a failed `list_roms` call.
fn list_error_message(e: &Error) -> String {
    http_error::describe(e).unwrap_or_else(|| format!("Could not reach RomM: {e}"))
}

/// Per-rom failure text. A 404 on the content endpoint means RomM has no file to serve.
fn download_error_message(rom_name: &str, e: &Error) -> String {
    match e {
        Error::Http { status: 404, .. } => {
            format!("Failed {rom_name}: RomM has no downloadable files — try a rescan in RomM.")
        }
        Error::Http { status, .. } => format!(
            "Failed {rom_name}: HTTP {}.",
            Error::http_status_line(*status)
        ),
        other => format!("Failed {rom_name}: {other}"),
    }
}
