use std::collections::BTreeSet;
use std::path::Path;

use crate::model::{Overrides, Rom};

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

/// Walk the ES-DE tree, one LocalGame per game (flat file, or `<game>/` subfolder with optional `.m3u`/`.cue` parsing).
pub fn index_local_library(roms_root: &Path, overrides: &Overrides, system: Option<&str>) -> Vec<LocalGame> { todo!("local-index") }
/// Exact, normalized, platform-scoped pairing; a game matches only if exactly one rom sits at (system, key).
pub fn match_to_roms(local_games: &[LocalGame], roms: &[Rom], overrides: &Overrides) -> MatchResult { todo!("local-index") }
/// Ids of roms already present in the local tree.
pub fn downloaded_rom_ids(roms: &[Rom], roms_root: &Path, overrides: &Overrides) -> BTreeSet<i64> { todo!("local-index") }
