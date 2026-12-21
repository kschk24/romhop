//! Remove a downloaded game from the local library (TASK-074). Core owns the whole operation.
use std::collections::BTreeSet;
use std::ffi::OsStr;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use crate::config::{Settings, roms_root_configured};
use crate::fsutil::base_name;
use crate::library::{candidate_basenames, norm};
use crate::mapping_cache::MappingCache;
use crate::model::Rom;
use crate::platform_map::esde_system_for_slug;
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
    /// One user-facing line per failure (permission denied, ...). Never panics, never aborts the rest.
    pub errors: Vec<String>,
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

    if !roms_root_configured(settings) {
        report
            .errors
            .push("ROMs folder is not set; nothing was deleted.".to_string());
    } else if let Some(game) = safe_component(&rom.fs_name_no_ext) {
        let system = cached
            .as_ref()
            .map(|e| e.system.clone())
            .unwrap_or_else(|| esde_system_for_slug(&rom.platform_slug, &settings.platform_overrides));
        match safe_component(&system) {
            Some(system) => remove_rom_files(&settings.roms_root.join(system), &game, rom, &mut report),
            None => report.errors.push(format!("Unsafe system folder name '{system}'.")),
        }
    } else {
        report.errors.push(format!(
            "Unsafe game name '{}'; nothing was deleted.",
            rom.fs_name_no_ext
        ));
    }

    if opts.delete_saves {
        let keys: BTreeSet<String> = names.iter().map(|n| norm(n)).collect();
        for dir in [&settings.saves_dir, &settings.states_dir] {
            remove_saves(dir, &keys, &mut report);
        }
    }

    // Drop the entry even after partial failure: the next scan re-seeds whatever is left on disk.
    cache.entries.retain(|e| e.rom_id != rom.id);
    report
}

/// A single path component (no separators, not `.`/`..`), else `None`.
fn safe_component(name: &str) -> Option<String> {
    let ok = !name.is_empty() && name != "." && name != ".." && !name.contains('/') && !name.contains('\\');
    ok.then(|| name.to_string())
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
    if safe_component(flat).is_some() {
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

/// Save/state files in `dir` (also per-core subfolders) whose name matches a candidate basename.
fn remove_saves(dir: &Path, keys: &BTreeSet<String>, report: &mut RemoveReport) {
    let Ok(rd) = fs::read_dir(dir) else { return };
    let mut paths: Vec<PathBuf> = rd.flatten().map(|e| e.path()).collect();
    paths.sort();
    for path in paths {
        if path.is_dir() {
            remove_saves(&path, keys, report);
            continue;
        }
        let Some(name) = path.file_name().and_then(OsStr::to_str) else {
            continue;
        };
        if is_watched_file(name) && save_matches(name, keys) {
            remove_file(&path, &mut report.saves_removed, &mut report.errors);
        }
    }
}

fn save_matches(name: &str, keys: &BTreeSet<String>) -> bool {
    let stem = if is_state_file(name) {
        // `Game.state3` -> `Game`
        let trimmed = name.trim_end_matches(|c: char| c.is_ascii_digit());
        &trimmed[..trimmed.len() - ".state".len()]
    } else {
        Path::new(name).file_stem().and_then(OsStr::to_str).unwrap_or("")
    };
    keys.contains(&norm(stem))
}
