//! ES-DE on-disk layout (spec §3). Port of `library.py`.
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use crate::error::Result;
use crate::model::{Overrides, Rom};

/// Match key: whitespace-collapse + casefold ONLY (`(Rev 1)`/`(USA)` stay distinct).
pub fn norm(s: &str) -> String { todo!("library") }
/// `.m3u` body: one disc file name per line, natural sort order, as Python `build_m3u`.
pub fn build_m3u(game_name: &str, file_names: &[String]) -> String { todo!("library") }
/// Save-basename candidates (stems + name-without-ext); shared by download and scan.
pub fn candidate_basenames(game_name: &str, file_names: &[String]) -> BTreeSet<String> { todo!("library") }
/// `<roms_root>/<system>/<game_name>/` files + `<game_name>.m3u` + `noload.txt`; returns the .m3u path.
/// Err(UnsafeName) for empty/`.`/`..`/names with separators; every file key is reduced to its basename.
pub fn write_game(roms_root: &Path, system: &str, game_name: &str, files: &[(String, Vec<u8>)]) -> Result<PathBuf> { todo!("library") }
/// Flat cartridge rom `<roms_root>/<system>/<file_name>` (basename only); returns its path.
pub fn write_single_file(roms_root: &Path, system: &str, file_name: &str, data: &[u8]) -> Result<PathBuf> { todo!("library") }
/// Folder (or system dir) holding the game on disk, None if absent.
pub fn local_game_dir(rom: &Rom, roms_root: Option<&Path>, overrides: &Overrides) -> Option<PathBuf> { todo!("library") }
