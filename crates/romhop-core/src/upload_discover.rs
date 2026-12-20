//! Port of `upload.discover_uploadable` and the file helpers of `upload.py`.
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::local_index::LocalGame;
use crate::model::Overrides;
use crate::platform_resolve::{invert_to_slugs, resolve_platform};

#[derive(Debug, Clone, Default)]
pub struct UploadCandidates {
    /// (game, RomM platform JSON object) - platform exists on RomM.
    pub resolvable: Vec<(LocalGame, Value)>,
    /// (game, candidate slug) - platform derivable but not created on RomM yet.
    pub missing_platform: Vec<(LocalGame, String)>,
    /// No slug derivable.
    pub unresolvable: Vec<LocalGame>,
}

/// Bucket each game with `platform_resolve::resolve_platform` / `invert_to_slugs` (first slug for `missing_platform`). Order preserved.
pub fn discover_uploadable(
    local_games: &[LocalGame],
    romm_platforms: &[Value],
    overrides: &Overrides,
) -> UploadCandidates {
    let mut out = UploadCandidates::default();
    for game in local_games {
        if let Some(platform) = resolve_platform(&game.system, romm_platforms, overrides) {
            out.resolvable.push((game.clone(), platform));
            continue;
        }
        match invert_to_slugs(&game.system, overrides).into_iter().next() {
            Some(slug) => out.missing_platform.push((game.clone(), slug)),
            None => out.unresolvable.push(game.clone()),
        }
    }
    out
}

/// False for ES-DE layout artifacts (`.m3u`, `.txt`, case-insensitive). These are never uploaded.
pub fn is_real_rom_file(file_name: &str) -> bool {
    let ext = Path::new(file_name)
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase());
    !matches!(ext.as_deref(), Some("m3u") | Some("txt"))
}

/// `roms_root/system/fname` if that exists, else `roms_root/system/game_name/fname` (subfolder games).
pub fn game_file_path(game: &LocalGame, roms_root: &Path, fname: &str) -> PathBuf {
    let flat = roms_root.join(&game.system).join(fname);
    if flat.exists() {
        return flat;
    }
    roms_root
        .join(&game.system)
        .join(&game.game_name)
        .join(fname)
}
