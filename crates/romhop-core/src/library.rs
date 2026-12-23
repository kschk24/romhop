//! ES-DE on-disk layout (spec §3). Port of `library.py`.
use std::cmp::Ordering;
use std::collections::BTreeSet;
use std::ffi::OsStr;
use std::fs;
use std::io::{ErrorKind, Read, Write};
use std::path::{Path, PathBuf};

use crate::error::{Error, Result};
use crate::fsutil::{base_name, safe_component, sync_dir, write_atomic};
use crate::model::{Overrides, Rom};
use crate::platform_map::esde_system_for_slug;

/// Disc descriptor extensions: when present, only these go in the .m3u
/// (avoids invalid raw .bin track entries, matches RomM's own m3u logic).
const DESCRIPTOR_EXTS: &[&str] = &[".cue", ".gdi", ".ccd", ".m3u8", ".chd", ".iso", ".pbp"];
const NOLOAD_SENTINEL: &str = "noload.txt";
const COPY_CHUNK: usize = 64 * 1024;

/// Match key: whitespace-collapse + casefold ONLY (`(Rev 1)`/`(USA)` stay distinct).
///
/// Rust has no `casefold()` in std. `to_lowercase` plus the two folds that differ
/// for common names (`ß`/`ẞ` -> `ss`, final sigma -> sigma) matches Python for those.
pub fn norm(s: &str) -> String {
    let collapsed = s.split_whitespace().collect::<Vec<_>>().join(" ");
    collapsed.to_lowercase().replace('ß', "ss").replace('ς', "σ")
}

/// Digit run, compared numerically without parsing (leading zeros stripped).
#[derive(PartialEq, Eq)]
struct Num(String);

impl Ord for Num {
    fn cmp(&self, other: &Self) -> Ordering {
        self.0.len().cmp(&other.0.len()).then_with(|| self.0.cmp(&other.0))
    }
}

impl PartialOrd for Num {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// Alternating text / number chunks, same shape as Python `re.split(r"(\d+)")`.
#[derive(PartialEq, Eq, PartialOrd, Ord)]
enum Chunk {
    Text(String),
    Num(Num),
}

fn natural_key(name: &str) -> Vec<Chunk> {
    let mut key = Vec::new();
    let mut buf = String::new();
    let mut buf_digits = false;
    for c in name.chars() {
        let is_digit = c.is_ascii_digit();
        if is_digit != buf_digits {
            push_chunk(&mut key, buf_digits, &buf);
            buf.clear();
            buf_digits = is_digit;
        }
        buf.push(c);
    }
    push_chunk(&mut key, buf_digits, &buf);
    if buf_digits {
        // Python split ends with an empty text chunk after a trailing number.
        key.push(Chunk::Text(String::new()));
    }
    key
}

fn push_chunk(key: &mut Vec<Chunk>, digits: bool, buf: &str) {
    if digits {
        key.push(Chunk::Num(Num(buf.trim_start_matches('0').to_string())));
    } else {
        key.push(Chunk::Text(buf.to_lowercase()));
    }
}

/// Lower-cased extension with the dot (`.cue`), empty if none. Same as Python `Path.suffix`.
fn suffix_lower(name: &str) -> String {
    Path::new(name)
        .extension()
        .and_then(OsStr::to_str)
        .map(|e| format!(".{}", e.to_lowercase()))
        .unwrap_or_default()
}

fn descriptors(sorted: &[&String]) -> Vec<String> {
    let cues: Vec<String> = sorted
        .iter()
        .filter(|f| suffix_lower(f) == ".cue")
        .map(|f| f.to_string())
        .collect();
    if !cues.is_empty() {
        return cues;
    }
    let descs: Vec<String> = sorted
        .iter()
        .filter(|f| DESCRIPTOR_EXTS.contains(&suffix_lower(f).as_str()))
        .map(|f| f.to_string())
        .collect();
    if !descs.is_empty() {
        return descs;
    }
    sorted.iter().map(|f| f.to_string()).collect()
}

/// `.m3u` body: one disc file name per line, natural sort order, as Python `build_m3u`.
pub fn build_m3u(game_name: &str, file_names: &[String]) -> String {
    let mut sorted: Vec<&String> = file_names.iter().collect();
    sorted.sort_by_key(|a| natural_key(a));
    descriptors(&sorted)
        .iter()
        .map(|name| format!("{game_name}/{name}\n"))
        .collect()
}

/// Save-basename candidates (stems + name-without-ext); shared by download and scan.
pub fn candidate_basenames(game_name: &str, file_names: &[String]) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    names.insert(game_name.to_string());
    for f in file_names {
        names.insert(f.clone());
        let stem = Path::new(f).file_stem().and_then(OsStr::to_str).unwrap_or_default();
        names.insert(stem.to_string());
    }
    names
}

/// Reduce a file key to its basename. Err(UnsafeName) if nothing usable is left.
fn basename(name: &str) -> Result<String> {
    let base = base_name(name);
    if !safe_component(base) {
        return Err(Error::UnsafeName(name.to_string()));
    }
    Ok(base.to_owned())
}

/// Builds `<roms_root>/<system>/<game_name>/` files + `<game_name>.m3u` + `noload.txt`.
///
/// Files are streamed into a staging folder next to the target and only moved into place by
/// [`finish`](Self::finish), so dropping the writer (a failed extraction) leaves an existing game untouched.
/// The staging name ends in `.part`, which `local_index` ignores if a killed process leaves it behind.
pub struct GameWriter {
    system_dir: PathBuf,
    game_name: String,
    staging: PathBuf,
    names: Vec<String>,
}

impl GameWriter {
    /// Err(UnsafeName) for empty/`.`/`..`/names with separators, before anything touches the disk.
    pub fn new(roms_root: &Path, system: &str, game_name: &str) -> Result<Self> {
        if !safe_component(game_name) {
            return Err(Error::UnsafeName(game_name.to_string()));
        }
        let system_dir = roms_root.join(system);
        let staging = system_dir.join(format!("{game_name}.staging.part"));
        if staging.exists() {
            fs::remove_dir_all(&staging).map_err(|e| Error::io(&staging, e))?;
        }
        fs::create_dir_all(&staging).map_err(|e| Error::io(&staging, e))?;
        Ok(Self {
            system_dir,
            game_name: game_name.to_owned(),
            staging,
            names: Vec::new(),
        })
    }

    /// Copy one file in; the name is reduced to its basename. A repeated name replaces the data and keeps its
    /// first position (dict semantics).
    pub fn add(&mut self, name: &str, data: &mut dyn Read) -> Result<()> {
        let name = basename(name)?;
        let path = self.staging.join(&name);
        let mut out = fs::File::create(&path).map_err(|e| Error::io(&path, e))?;
        let mut buf = vec![0u8; COPY_CHUNK];
        loop {
            // Not `io::copy`: a bad source and a full disk need different errors.
            let n = match data.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => n,
                Err(e) if e.kind() == ErrorKind::Interrupted => continue,
                Err(e) => return Err(Error::Config(format!("invalid zip bundle: {name}: {e}"))),
            };
            out.write_all(&buf[..n]).map_err(|e| Error::io(&path, e))?;
        }
        out.sync_all().map_err(|e| Error::io(&path, e))?;
        if !self.names.contains(&name) {
            self.names.push(name);
        }
        Ok(())
    }

    /// File names added so far (without `noload.txt`).
    pub fn names(&self) -> &[String] {
        &self.names
    }

    /// Move the files into place and write the `.m3u`; returns its path. An existing game folder keeps
    /// files that are not part of this game (saves some cores put next to the discs).
    pub fn finish(self) -> Result<PathBuf> {
        let noload = self.staging.join(NOLOAD_SENTINEL);
        fs::write(&noload, b"").map_err(|e| Error::io(&noload, e))?;
        let game_dir = self.system_dir.join(&self.game_name);
        if game_dir.is_dir() {
            for name in self.names.iter().map(String::as_str).chain([NOLOAD_SENTINEL]) {
                let target = game_dir.join(name);
                fs::rename(self.staging.join(name), &target).map_err(|e| Error::io(&target, e))?;
            }
        } else {
            fs::rename(&self.staging, &game_dir).map_err(|e| Error::io(&game_dir, e))?;
        }
        sync_dir(&game_dir);
        sync_dir(&self.system_dir);
        let m3u_path = self.system_dir.join(format!("{}.m3u", self.game_name));
        write_atomic(&m3u_path, build_m3u(&self.game_name, &self.names).as_bytes())?;
        Ok(m3u_path)
    }
}

impl Drop for GameWriter {
    fn drop(&mut self) {
        // Already gone when `finish` renamed the whole folder.
        let _ = fs::remove_dir_all(&self.staging);
    }
}

/// Folder (or system dir) holding the game on disk, None if absent.
pub fn local_game_dir(rom: &Rom, roms_root: Option<&Path>, overrides: &Overrides) -> Option<PathBuf> {
    let roms_root = roms_root?;
    let system = esde_system_for_slug(&rom.platform_slug, overrides);
    let system_dir = roms_root.join(system);
    // Multi-disc: the downloader created a named subfolder.
    let game_dir = system_dir.join(&rom.fs_name_no_ext);
    if game_dir.is_dir() {
        return Some(game_dir);
    }
    // Single-file: the rom sits flat in the system dir.
    let flat_name = Path::new(&rom.fs_name).file_name().unwrap_or(OsStr::new(""));
    if system_dir.join(flat_name).exists() {
        return Some(system_dir);
    }
    None
}

/// Flat cartridge rom `<roms_root>/<system>/<file_name>` (basename only); returns its path.
pub fn write_single_file(roms_root: &Path, system: &str, file_name: &str, data: &[u8]) -> Result<PathBuf> {
    let safe_name = basename(file_name)?;
    let system_dir = roms_root.join(system);
    fs::create_dir_all(&system_dir).map_err(|e| Error::io(&system_dir, e))?;
    let target = system_dir.join(safe_name);
    fs::write(&target, data).map_err(|e| Error::io(&target, e))?;
    Ok(target)
}
