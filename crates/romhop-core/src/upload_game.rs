use crate::model::counted;
use std::collections::BTreeSet;
use std::path::Path;
use std::time::Duration;

use crate::cancel::CancelToken;
use crate::error::{Error, Result};
use crate::local_index::LocalGame;
use crate::mapping_cache::{self, MappingCache, seed_entry};
use crate::romm_client::RommClient;
use crate::romm_upload::UploadRomOptions;
use crate::upload_discover::{game_file_path, is_real_rom_file};
use crate::upload_session::UploadSession;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UploadResult {
    pub game_name: String,
    pub system: String,
    pub uploaded_files: Vec<String>,
    /// Files RomM already had (`Error::AlreadyExists`) - skipped, not errors.
    pub skipped_files: Vec<String>,
    /// `/complete` went unanswered and the scan did not turn the file up (`Error::Unconfirmed`).
    pub unconfirmed_files: Vec<String>,
    pub seeded: bool,
    /// Always false for now: the list endpoint does not expose `is_identified`.
    pub pending_metadata: bool,
    /// Scan connect/timeout failed (or `scan_timeout` is zero); nothing was cached, `romhop scan` seeds it later.
    pub fallback: bool,
}

/// User-visible activity line (Python `ActivityEvent`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UploadEvent {
    pub is_error: bool,
    pub message: String,
    /// RomM still has to scan the files: the frontend appends how to link them afterwards.
    pub needs_scan: bool,
}

#[allow(clippy::type_complexity)] // callback fields, see pull::PullOptions
pub struct UploadOptions<'a> {
    /// Zero = skip the scan and use the fallback path.
    pub scan_timeout: Duration,
    pub chunk_size: u64,
    pub cancel: Option<&'a CancelToken>,
    /// `(file_name, bytes_sent_for_whole_game, total_bytes_of_game)`.
    pub progress: Option<&'a mut dyn FnMut(&str, u64, u64)>,
    pub on_event: Option<&'a mut dyn FnMut(UploadEvent)>,
    /// Batch only: `(index_1_based, total, game_name)`.
    pub on_item_started: Option<&'a mut dyn FnMut(usize, usize, &str)>,
    /// Batch only: `(game_name, message)`.
    pub on_item_error: Option<&'a mut dyn FnMut(&str, &str)>,
}

impl Default for UploadOptions<'_> {
    fn default() -> Self {
        UploadOptions {
            scan_timeout: Duration::from_secs(120),
            chunk_size: crate::romm_upload::UPLOAD_CHUNK_SIZE,
            cancel: None,
            progress: None,
            on_event: None,
            on_item_started: None,
            on_item_error: None,
        }
    }
}

/// Upload every real rom file (`upload_discover::is_real_rom_file`, path via `game_file_path`), then quick-scan, then
/// `find_roms_by_fs_names`, then seed the cache file (`mapping_cache::update`; `cache` is replaced by the result) so saves
/// sync at once. Without a scan there
/// is no rom id, so nothing is cached. `Err(Error::Cancelled)` when `cancel` fires.
/// A file whose `/complete` went unanswered counts as uploaded only if the post-scan lookup lists it.
/// Messages: `Uploaded <g> (<n> file(s))`, `, <k> already existed`, `Already in RomM: ...`, `Upload unconfirmed: ...`,
/// `... - run a Scan in RomM to finish importing` (with `needs_scan`), `Upload skipped: <g> - no real rom files found`.
#[allow(clippy::too_many_arguments)]
pub fn upload_game(
    game: &LocalGame,
    client: &RommClient,
    platform_id: i64,
    platform_slug: &str,
    roms_root: &Path,
    cache: &mut MappingCache,
    session: &UploadSession,
    opts: &mut UploadOptions<'_>,
) -> Result<UploadResult> {
    let mut result = UploadResult {
        game_name: game.game_name.clone(),
        system: game.system.clone(),
        ..Default::default()
    };

    let real_files: Vec<&String> = game.file_names.iter().filter(|f| is_real_rom_file(f)).collect();
    if real_files.is_empty() {
        emit(
            opts,
            true,
            format!("Upload skipped: {} \u{2014} no real rom files found", game.game_name),
        );
        return Ok(result);
    }

    // Resolve every path once and sum sizes so progress is a determinate "sent / total" over the whole game.
    let paths: Vec<_> = real_files.iter().map(|f| game_file_path(game, roms_root, f)).collect();
    let total_bytes: u64 = paths
        .iter()
        .filter_map(|p| std::fs::metadata(p).ok())
        .map(|m| m.len())
        .sum();
    let mut game_sent: u64 = 0;

    // 1. Upload files.
    for (fname, fpath) in real_files.iter().zip(&paths) {
        if opts.cancel.is_some_and(CancelToken::is_cancelled) {
            return Err(Error::Cancelled);
        }
        if !fpath.exists() {
            continue;
        }
        let mut on_chunk = |n: u64| {
            game_sent += n;
            if let Some(cb) = opts.progress.as_mut() {
                cb(fname, game_sent, total_bytes);
            }
        };
        let mut on_start = |uid: &str| {
            let _ = session.add_upload(uid, platform_id, "");
        };
        let mut on_end = |uid: &str| {
            let _ = session.remove_upload(uid);
        };
        let mut up = UploadRomOptions {
            cancel: opts.cancel,
            chunk_size: opts.chunk_size,
            progress: Some(&mut on_chunk),
            on_session_start: Some(&mut on_start),
            on_session_end: Some(&mut on_end),
        };
        match client.upload_rom(platform_id, fpath, fname, &mut up) {
            Ok(()) => result.uploaded_files.push((*fname).clone()),
            Err(Error::AlreadyExists(_)) => result.skipped_files.push((*fname).clone()),
            Err(Error::Unconfirmed(_)) => result.unconfirmed_files.push((*fname).clone()),
            Err(e) => return Err(e),
        }
    }

    if result.uploaded_files.is_empty() && result.unconfirmed_files.is_empty() {
        // Everything already existed: report as skipped, not as an error.
        emit(
            opts,
            false,
            format!(
                "Already in RomM: {} ({})",
                game.game_name,
                counted(result.skipped_files.len(), "file")
            ),
        );
        return Ok(result);
    }

    // 2. Trigger scan.
    let mut scan_ok = false;
    if opts.scan_timeout > Duration::ZERO {
        match client.trigger_scan(platform_id, opts.scan_timeout) {
            Ok(_) => scan_ok = true,
            Err(_) => result.fallback = true,
        }
    } else {
        result.fallback = true;
    }

    // 3. Find the materialized roms.
    let mut found_roms = Vec::new();
    if scan_ok {
        let fs_names: BTreeSet<String> = result
            .uploaded_files
            .iter()
            .chain(&result.unconfirmed_files)
            .cloned()
            .collect();
        if let Ok(roms) = client.find_roms_by_fs_names(platform_slug, &fs_names, None) {
            found_roms = roms;
        }
    }

    // An unanswered `/complete` whose file RomM now lists did succeed.
    let (confirmed, unconfirmed): (Vec<_>, Vec<_>) = std::mem::take(&mut result.unconfirmed_files)
        .into_iter()
        .partition(|f| found_roms.iter().any(|r| &r.fs_name == f));
    result.uploaded_files.extend(confirmed);
    result.unconfirmed_files = unconfirmed;

    // 4. Seed the mapping cache.
    if !found_roms.is_empty() {
        // Onto the file as it is now: `cache` was read before the upload, and others write meanwhile.
        *cache = mapping_cache::update(&cache.path, |c| {
            for rom in &found_roms {
                c.add(seed_entry(rom.id, &game.system, &rom.fs_name_no_ext, &game.file_names));
            }
        })?;
        result.seeded = true;
    }

    // 5. Activity line.
    if !result.unconfirmed_files.is_empty() {
        emit(
            opts,
            true,
            format!(
                "Upload unconfirmed: {} \u{2014} RomM did not confirm {}; check RomM before uploading again",
                game.game_name,
                result.unconfirmed_files.join(", ")
            ),
        );
        if result.uploaded_files.is_empty() {
            return Ok(result);
        }
    }
    let (n_up, n_sk) = (result.uploaded_files.len(), result.skipped_files.len());
    let uploaded = counted(n_up, "file");
    let msg = if result.fallback {
        format!(
            "Uploaded {} ({uploaded}) \u{2014} run a Scan in RomM to finish importing",
            game.game_name
        )
    } else {
        let mut m = format!("Uploaded {} ({uploaded})", game.game_name);
        if n_sk > 0 {
            m.push_str(&format!(", {n_sk} already existed"));
        }
        m
    };
    if let Some(on_event) = opts.on_event.as_mut() {
        on_event(UploadEvent {
            is_error: false,
            message: msg,
            needs_scan: result.fallback,
        });
    }
    Ok(result)
}

/// `jobs` = `(game, platform_id, platform_slug)`. `session.set_in_progress()` first, bracket every upload id with
/// `add_upload`/`remove_upload` (via `UploadRomOptions` hooks), `session.clear()` unless cancelled. A per-game error goes to
/// `on_item_error` + an error `UploadEvent`; the batch continues. Returns `Ok(true)` when not cancelled.
pub fn run_upload_batch(
    jobs: &[(LocalGame, i64, String)],
    client: &RommClient,
    roms_root: &Path,
    cache: &mut MappingCache,
    session: &UploadSession,
    opts: &mut UploadOptions<'_>,
) -> Result<bool> {
    session.set_in_progress()?;
    let n = jobs.len();
    let mut cancelled = false;

    for (i, (game, platform_id, platform_slug)) in jobs.iter().enumerate() {
        if opts.cancel.is_some_and(CancelToken::is_cancelled) {
            cancelled = true;
            break;
        }
        if let Some(cb) = opts.on_item_started.as_mut() {
            cb(i + 1, n, &game.game_name);
        }
        match upload_game(
            game,
            client,
            *platform_id,
            platform_slug,
            roms_root,
            cache,
            session,
            opts,
        ) {
            Ok(_) => {}
            Err(Error::Cancelled) => {
                cancelled = true;
                break;
            }
            Err(e) => {
                let msg = e.to_string();
                if let Some(cb) = opts.on_item_error.as_mut() {
                    cb(&game.game_name, &msg);
                }
                emit(opts, true, msg);
            }
        }
    }

    // A cancelled batch keeps the dirty flag so the next start can reap leftover uploads.
    if !cancelled {
        session.clear()?;
    }
    Ok(!cancelled)
}

fn emit(opts: &mut UploadOptions<'_>, is_error: bool, message: String) {
    if let Some(cb) = opts.on_event.as_mut() {
        cb(UploadEvent {
            is_error,
            message,
            needs_scan: false,
        });
    }
}
