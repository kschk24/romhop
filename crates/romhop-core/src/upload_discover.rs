//! Port of `upload.discover_uploadable` and the file helpers of `upload.py`.
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::local_index::LocalGame;
use crate::model::Overrides;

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
    _local_games: &[LocalGame],
    _romm_platforms: &[Value],
    _overrides: &Overrides,
) -> UploadCandidates {
    todo!("upload-discover: discover_uploadable")
}

/// False for ES-DE layout artifacts (`.m3u`, `.txt`, case-insensitive). These are never uploaded.
pub fn is_real_rom_file(_file_name: &str) -> bool {
    todo!("upload-discover: is_real_rom_file")
}

/// `roms_root/system/fname` if that exists, else `roms_root/system/game_name/fname` (subfolder games).
pub fn game_file_path(_game: &LocalGame, _roms_root: &Path, _fname: &str) -> PathBuf {
    todo!("upload-discover: game_file_path")
}
