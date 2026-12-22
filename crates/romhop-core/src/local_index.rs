use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};

use crate::fsutil::base_name;
use crate::library::{candidate_basenames, norm};
use crate::model::{Overrides, Rom};
use crate::platform_map::esde_system_for_slug;

#[derive(Debug, Clone, PartialEq)]
pub struct LocalGame {
    /// `<system>` dir name on disk
    pub system: String,
    /// flat: filename incl ext; subfolder/m3u: the bare name
    pub game_name: String,
    /// flat: [the one file]; subfolder: the disc files inside
    pub file_names: Vec<String>,
    /// `library::norm()` of the value matched against the rom
    pub match_key: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Collision {
    pub basename: String,
    pub rom_ids: Vec<i64>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct MatchResult {
    pub matched: Vec<(LocalGame, Rom)>,
    pub unmatched: Vec<LocalGame>,
    pub collisions: Vec<Collision>,
}

/// Lowercased extension incl. dot, as Python `Path.suffix.lower()` ("" when none).
fn suffix_lower(name: &str) -> String {
    match name.rfind('.') {
        Some(i) if i > 0 && i + 1 < name.len() => name[i..].to_lowercase(),
        _ => String::new(),
    }
}

/// Python `Path.stem`.
fn stem(name: &str) -> &str {
    match name.rfind('.') {
        Some(i) if i > 0 && i + 1 < name.len() => &name[..i],
        _ => name,
    }
}

fn read_lossy(path: &Path) -> Option<String> {
    std::fs::read(path)
        .ok()
        .map(|b| String::from_utf8_lossy(&b).into_owned())
}

/// Bare filenames referenced by `FILE "..."` lines of a .cue sheet.
fn parse_cue(path: &Path) -> Vec<String> {
    let Some(text) = read_lossy(path) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for line in text.lines() {
        let line = line.trim_start();
        let Some(head) = line.get(..4) else { continue };
        if !head.eq_ignore_ascii_case("file") {
            continue;
        }
        let rest = &line[4..];
        let trimmed = rest.trim_start();
        if trimmed.len() == rest.len() {
            continue; // `\s+` needs at least one whitespace
        }
        let Some(quoted) = trimmed.strip_prefix('"') else {
            continue;
        };
        if let Some(end) = quoted.find('"')
            && end > 0
        {
            out.push(base_name(&quoted[..end]).to_string());
        }
    }
    out
}

/// Non-blank, non-comment lines of an .m3u playlist.
fn parse_m3u(path: &Path) -> Vec<String> {
    let Some(text) = read_lossy(path) else {
        return Vec::new();
    };
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(String::from)
        .collect()
}

fn warn_missing(from: &Path, reference: &str) {
    eprintln!(
        "local_index: {} references missing file {:?}",
        from.display(),
        reference
    );
}

/// Resume files of `download::download_rom`, the staging folder of `library::GameWriter` and its half-written
/// playlist; never part of a game.
fn is_partial_download(name: &str) -> bool {
    [".part", ".part.json", ".part.json.tmp", ".m3u.tmp"]
        .iter()
        .any(|s| name.ends_with(s))
}

fn sorted_entries(dir: &Path, want_dir: bool) -> Vec<(String, PathBuf)> {
    let mut v: Vec<(String, PathBuf)> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| {
            let p = e.path();
            if want_dir { p.is_dir() } else { p.is_file() }
        })
        .filter_map(|e| Some((e.file_name().into_string().ok()?, e.path())))
        .filter(|(n, _)| !is_partial_download(n))
        .collect();
    v.sort();
    v
}

/// Walk the ES-DE tree, one LocalGame per game (flat file, or `<game>/` subfolder with optional `.m3u`/`.cue` parsing).
///
/// `overrides` is accepted for call-site parity with `match_to_roms`; the local system is just the
/// dir name, so overrides apply on the rom side. `system` limits the walk to `roms_root/<system>`.
pub fn index_local_library(roms_root: &Path, _overrides: &Overrides, system: Option<&str>) -> Vec<LocalGame> {
    let mut games = Vec::new();
    if !roms_root.is_dir() {
        return games;
    }
    let system_dirs: Vec<(String, PathBuf)> = match system {
        Some(s) => {
            let one = roms_root.join(s);
            if one.is_dir() {
                vec![(s.to_string(), one)]
            } else {
                vec![]
            }
        }
        None => sorted_entries(roms_root, true),
    };
    for (system, system_dir) in system_dirs {
        let mut subfolder_names: BTreeSet<String> = BTreeSet::new();
        // Multi-disc games: each subfolder is one game.
        for (sub_name, sub_path) in sorted_entries(&system_dir, true) {
            let file_names: Vec<String> = sorted_entries(&sub_path, false)
                .into_iter()
                .map(|(n, _)| n)
                .filter(|n| suffix_lower(n) != ".txt")
                .collect();
            games.push(LocalGame {
                system: system.clone(),
                match_key: norm(&sub_name),
                game_name: sub_name.clone(),
                file_names,
            });
            subfolder_names.insert(sub_name);
        }
        // Flat files: coalesce .cue+.bin and .m3u+.cue+.bin into single games.
        let flat_files: BTreeMap<String, PathBuf> = sorted_entries(&system_dir, false)
            .into_iter()
            .filter(|(n, _)| suffix_lower(n) != ".txt")
            .collect();
        let mut suppressed: BTreeSet<String> = BTreeSet::new();

        // Pass 1: .m3u files, paired with a subfolder (suppress) or an orphan descriptor.
        for (fname, fpath) in &flat_files {
            if suffix_lower(fname) != ".m3u" {
                continue;
            }
            if subfolder_names.contains(stem(fname)) {
                suppressed.insert(fname.clone());
                continue;
            }
            let mut out: BTreeSet<String> = BTreeSet::new();
            for disc_ref in parse_m3u(fpath) {
                let disc_name = base_name(&disc_ref).to_string();
                let Some(disc_path) = flat_files.get(&disc_name) else {
                    warn_missing(fpath, &disc_ref);
                    continue;
                };
                suppressed.insert(disc_name.clone());
                if suffix_lower(&disc_name) == ".cue" {
                    out.insert(disc_name);
                    for track_ref in parse_cue(disc_path) {
                        let track_name = base_name(&track_ref).to_string();
                        if !flat_files.contains_key(&track_name) {
                            warn_missing(disc_path, &track_ref);
                            continue;
                        }
                        suppressed.insert(track_name.clone());
                        out.insert(track_name);
                    }
                } else {
                    out.insert(disc_name);
                }
            }
            suppressed.insert(fname.clone());
            games.push(LocalGame {
                system: system.clone(),
                game_name: stem(fname).to_string(),
                file_names: out.into_iter().collect(),
                match_key: norm(stem(fname)),
            });
        }

        // Pass 2: remaining .cue files (single-disc flat layout: .cue + .bin tracks).
        for (fname, fpath) in &flat_files {
            if suffix_lower(fname) != ".cue" || suppressed.contains(fname) {
                continue;
            }
            let mut out: BTreeSet<String> = BTreeSet::from([fname.clone()]);
            suppressed.insert(fname.clone());
            for track_ref in parse_cue(fpath) {
                let track_name = base_name(&track_ref).to_string();
                if !flat_files.contains_key(&track_name) {
                    warn_missing(fpath, &track_ref);
                    continue;
                }
                suppressed.insert(track_name.clone());
                out.insert(track_name);
            }
            games.push(LocalGame {
                system: system.clone(),
                game_name: stem(fname).to_string(),
                file_names: out.into_iter().collect(),
                match_key: norm(stem(fname)),
            });
        }

        // Pass 3: everything else (cartridges, .chd, ...).
        for fname in flat_files.keys() {
            if suppressed.contains(fname) {
                continue;
            }
            games.push(LocalGame {
                system: system.clone(),
                game_name: fname.clone(),
                file_names: vec![fname.clone()],
                match_key: norm(fname),
            });
        }
    }
    games
}

/// Exact, normalized, platform-scoped pairing; a game matches only if exactly one rom sits at (system, key).
pub fn match_to_roms(local_games: &[LocalGame], roms: &[Rom], overrides: &Overrides) -> MatchResult {
    let mut by_key: HashMap<(String, String), Vec<&Rom>> = HashMap::new();
    for rom in roms {
        let system = esde_system_for_slug(&rom.platform_slug, overrides);
        for value in [&rom.fs_name, &rom.fs_name_no_ext] {
            let at = by_key.entry((system.clone(), norm(value))).or_default();
            if !at.contains(&rom) {
                at.push(rom);
            }
        }
    }

    let mut result = MatchResult::default();
    for local in local_games {
        let key = (local.system.clone(), local.match_key.clone());
        match by_key.get(&key).map(Vec::as_slice) {
            Some([rom]) => result.matched.push((local.clone(), (*rom).clone())),
            _ => result.unmatched.push(local.clone()),
        }
    }

    // Collisions: a save basename shared by 2+ matched roms.
    let mut basename_to_roms: BTreeMap<String, BTreeSet<i64>> = BTreeMap::new();
    for (local, rom) in &result.matched {
        for b in candidate_basenames(&rom.fs_name_no_ext, &local.file_names) {
            basename_to_roms.entry(norm(&b)).or_default().insert(rom.id);
        }
    }
    for (basename, ids) in basename_to_roms {
        if ids.len() > 1 {
            result.collisions.push(Collision {
                basename,
                rom_ids: ids.into_iter().collect(),
            });
        }
    }
    result
}

/// Ids of roms already present in the local tree.
pub fn downloaded_rom_ids(roms: &[Rom], roms_root: &Path, overrides: &Overrides) -> BTreeSet<i64> {
    let mut by_system: HashMap<String, BTreeSet<String>> = HashMap::new();
    for game in index_local_library(roms_root, overrides, None) {
        by_system.entry(game.system).or_default().insert(game.match_key);
    }
    let mut ids = BTreeSet::new();
    for rom in roms {
        let system = esde_system_for_slug(&rom.platform_slug, overrides);
        if let Some(keys) = by_system.get(&system)
            && (keys.contains(&norm(&rom.fs_name)) || keys.contains(&norm(&rom.fs_name_no_ext)))
        {
            ids.insert(rom.id);
        }
    }
    ids
}
