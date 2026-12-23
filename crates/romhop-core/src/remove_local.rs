//! Remove a downloaded game from the local library (TASK-074). Core owns the whole operation.
use std::collections::BTreeSet;
use std::ffi::OsStr;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use crate::Result;
use crate::config::{Settings, roms_root_configured};
use crate::fsutil::{base_name, safe_component};
use crate::library::{candidate_basenames, norm};
use crate::mapping_cache::{self, MappingCache};
use crate::model::{Overrides, Rom};
use crate::platform_map::{esde_system_for_slug, system_for_core};
use crate::sync::{is_state_file, is_watched_file};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RemoveOptions {
    /// Also delete the game's save files and savestates (matched via the mapping cache basenames). Default off.
    pub delete_saves: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RemoveReport {
    pub files_removed: usize,
    pub saves_removed: usize,
    /// Saves/states with a matching name that were left alone because they may belong to another game.
    pub saves_kept: BTreeSet<PathBuf>,
    /// One user-facing line per failure (permission denied, ...). Never panics, never aborts the rest.
    pub errors: Vec<String>,
}

/// Outcome of removing a batch of games.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RemoveSummary {
    pub games_removed: usize,
    pub files_removed: usize,
    pub saves_removed: usize,
    /// Matching saves/states left in place because they may belong to another game.
    pub saves_kept: usize,
    /// Ids of the roms removed without error.
    pub removed_ids: Vec<i64>,
    /// One user-facing line per failure; the rest of the batch still ran.
    pub errors: Vec<String>,
}

/// [`remove_local`] for every rom, against the mapping cache at `mapping_cache_path` (loaded and saved here).
/// `Err` only when the cache cannot be read or written; per-game failures are in [`RemoveSummary::errors`].
pub fn remove_games(
    settings: &Settings,
    mapping_cache_path: &Path,
    roms: &[Rom],
    opts: &RemoveOptions,
) -> Result<RemoveSummary> {
    let mut summary = RemoveSummary::default();
    let mut kept = BTreeSet::new();
    mapping_cache::update(mapping_cache_path, |cache| {
        for rom in roms {
            let report = remove_local(settings, cache, rom, opts);
            summary.files_removed += report.files_removed;
            summary.saves_removed += report.saves_removed;
            kept.extend(report.saves_kept);
            if report.errors.is_empty() {
                summary.games_removed += 1;
                summary.removed_ids.push(rom.id);
            }
            summary
                .errors
                .extend(report.errors.into_iter().map(|e| format!("{}: {e}", rom.name)));
        }
    })?;
    // A later game of the same batch may have deleted a file an earlier one kept.
    summary.saves_kept = kept.iter().filter(|p| p.exists()).count();
    Ok(summary)
}

/// Delete the local ROM file(s) / game folder (.m3u + noload.txt included) of `rom` under `settings.roms_root`
/// and drop its mapping-cache entry (the caller saves `cache`). A file that is already gone is not an error.
pub fn remove_local(settings: &Settings, cache: &mut MappingCache, rom: &Rom, opts: &RemoveOptions) -> RemoveReport {
    let mut report = RemoveReport::default();
    let cached = cache.entries.iter().find(|e| e.rom_id == rom.id).cloned();
    let mut names = candidate_basenames(&rom.fs_name_no_ext, &rom.file_names);
    names.extend(candidate_basenames(&rom.fs_name, std::slice::from_ref(&rom.fs_name)));
    if let Some(entry) = &cached {
        names.extend(entry.candidate_basenames.iter().cloned());
    }

    let system = cached
        .as_ref()
        .map(|e| e.system.clone())
        .unwrap_or_else(|| esde_system_for_slug(&rom.platform_slug, &settings.platform_overrides));

    if !roms_root_configured(settings) {
        report
            .errors
            .push("ROMs folder is not set; nothing was deleted.".to_string());
    } else if safe_component(&rom.fs_name_no_ext) {
        let game = &rom.fs_name_no_ext;
        if safe_component(&system) {
            remove_rom_files(&settings.roms_root.join(&system), game, rom, &mut report);
        } else {
            report.errors.push(format!("Unsafe system folder name '{system}'."));
        }
    } else {
        report.errors.push(format!(
            "Unsafe game name '{}'; nothing was deleted.",
            rom.fs_name_no_ext
        ));
    }

    if opts.delete_saves {
        let owner = SaveOwner {
            keys: names.iter().map(|n| norm(n)).collect(),
            system: &system,
            core_overrides: &settings.core_overrides,
            other_keys: cache
                .entries
                .iter()
                .filter(|e| e.rom_id != rom.id)
                .flat_map(|e| e.candidate_basenames.iter().map(|n| norm(n)))
                .collect(),
        };
        for dir in [&settings.saves_dir, &settings.states_dir] {
            remove_saves(dir, None, &owner, &mut report);
        }
    }

    // Drop the entry even after partial failure: the next scan re-seeds whatever is left on disk.
    cache.entries.retain(|e| e.rom_id != rom.id);
    report
}

fn remove_rom_files(system_dir: &Path, game: &str, rom: &Rom, report: &mut RemoveReport) {
    let game_dir = system_dir.join(game);
    if game_dir.is_dir() {
        let count = count_files(&game_dir);
        match fs::remove_dir_all(&game_dir) {
            Ok(()) => report.files_removed += count,
            Err(e) => report
                .errors
                .push(format!("Could not delete {}: {e}", game_dir.display())),
        }
    }
    let m3u = system_dir.join(format!("{game}.m3u"));
    remove_file(&m3u, &mut report.files_removed, &mut report.errors);
    let flat = base_name(&rom.fs_name);
    if safe_component(flat) {
        remove_file(&system_dir.join(flat), &mut report.files_removed, &mut report.errors);
    }
}

fn count_files(dir: &Path) -> usize {
    let Ok(rd) = fs::read_dir(dir) else { return 0 };
    rd.flatten()
        .map(|e| if e.path().is_dir() { count_files(&e.path()) } else { 1 })
        .sum()
}

/// Missing file = already done, not an error.
fn remove_file(path: &Path, counter: &mut usize, errors: &mut Vec<String>) {
    match fs::remove_file(path) {
        Ok(()) => *counter += 1,
        Err(e) if e.kind() == ErrorKind::NotFound => {}
        Err(e) => errors.push(format!("Could not delete {}: {e}", path.display())),
    }
}

/// What decides whether a save file belongs to the game being removed.
struct SaveOwner<'a> {
    keys: BTreeSet<String>,
    system: &'a str,
    core_overrides: &'a Overrides,
    /// Basenames of every other cached game.
    other_keys: BTreeSet<String>,
}

/// Save/state files in `dir` (also per-core subfolders) whose name matches a candidate basename.
/// `core` is the name of the subfolder being walked, `None` at the top level.
/// A known core folder decides by system; elsewhere a name shared with another game is kept.
fn remove_saves(dir: &Path, core: Option<&str>, owner: &SaveOwner, report: &mut RemoveReport) {
    let Ok(rd) = fs::read_dir(dir) else { return };
    let mut paths: Vec<PathBuf> = rd.flatten().map(|e| e.path()).collect();
    paths.sort();
    for path in paths {
        if path.is_dir() {
            let core = path.file_name().and_then(OsStr::to_str);
            remove_saves(&path, core, owner, report);
            continue;
        }
        let Some(name) = path.file_name().and_then(OsStr::to_str) else {
            continue;
        };
        if !is_watched_file(name) {
            continue;
        }
        let stem = save_stem(name);
        if !owner.keys.contains(&stem) {
            continue;
        }
        let ours = match core.and_then(|c| system_for_core(c, owner.core_overrides)) {
            Some(system) => system == owner.system,
            None => !owner.other_keys.contains(&stem),
        };
        if ours {
            remove_file(&path, &mut report.saves_removed, &mut report.errors);
        } else {
            report.saves_kept.insert(path);
        }
    }
}

/// Normalized game name a save/state file belongs to.
fn save_stem(name: &str) -> String {
    let stem = if is_state_file(name) {
        // `Game.state3` -> `Game`
        let trimmed = name.trim_end_matches(|c: char| c.is_ascii_digit());
        &trimmed[..trimmed.len() - ".state".len()]
    } else {
        Path::new(name).file_stem().and_then(OsStr::to_str).unwrap_or("")
    };
    norm(stem)
}
