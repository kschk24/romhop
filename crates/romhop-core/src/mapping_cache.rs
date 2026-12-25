use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};
use crate::fsutil::{to_json_ascii_pretty, write_atomic};
use crate::library::{candidate_basenames, norm};

/// JSON schema MUST match Python: a list of `{rom_id, system, game_name, candidate_basenames: [sorted...]}`, indent 2.
#[derive(Debug, Clone, PartialEq)]
pub struct RomEntry {
    pub rom_id: i64,
    pub system: String,
    pub game_name: String,
    pub candidate_basenames: BTreeSet<String>,
}

/// On-disk shape. Its keys MUST match the Python dict keys exactly.
#[derive(Serialize, Deserialize)]
struct DiskEntry {
    rom_id: i64,
    system: String,
    game_name: String,
    candidate_basenames: BTreeSet<String>,
}

pub struct MappingCache {
    pub path: PathBuf,
    pub(crate) entries: Vec<RomEntry>,
}

impl MappingCache {
    /// Missing file -> empty. Corrupt file -> empty too, with a warning and a copy in `<path>.bak`: a scan fills it
    /// again. A file that cannot be read is an error, as it may be fine.
    /// Drops `rom_id: 0` placeholders written by earlier versions: 0 is no rom.
    pub fn load(path: &Path) -> Result<Self> {
        let entries = match std::fs::read(path) {
            Ok(bytes) => {
                let raw: Vec<DiskEntry> = serde_json::from_slice(&bytes).unwrap_or_else(|e| {
                    log::warn!("corrupt mapping cache, starting empty: {}: {e}", path.display());
                    // The next save overwrites `path`, so keep the user's file (best effort).
                    let _ = std::fs::write(backup_path(path), &bytes);
                    Vec::new()
                });
                raw.into_iter()
                    .filter(|e| e.rom_id != 0)
                    .map(|e| RomEntry {
                        rom_id: e.rom_id,
                        system: e.system,
                        game_name: e.game_name,
                        candidate_basenames: e.candidate_basenames,
                    })
                    .collect()
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Vec::new(),
            Err(e) => return Err(Error::io(path, e)),
        };
        Ok(Self {
            path: path.to_path_buf(),
            entries,
        })
    }

    /// Replaces any entry with the same rom_id.
    pub fn add(&mut self, entry: RomEntry) {
        self.entries.retain(|e| e.rom_id != entry.rom_id);
        self.entries.push(entry);
    }

    /// Entries whose candidate basenames match `norm(basename)`.
    pub fn candidates_for(&self, basename: &str) -> Vec<&RomEntry> {
        let key = norm(basename);
        self.entries
            .iter()
            .filter(|e| e.candidate_basenames.iter().any(|b| norm(b) == key))
            .collect()
    }

    pub fn entries(&self) -> Vec<RomEntry> {
        self.entries.clone()
    }

    /// Unique match, or (if several) the unique one in `system`; else None.
    pub fn find_by_basename(&self, basename: &str, system: Option<&str>) -> Option<&RomEntry> {
        let candidates = self.candidates_for(basename);
        if let [only] = candidates.as_slice() {
            return Some(only);
        }
        let system = system?;
        let mut scoped = candidates.into_iter().filter(|e| e.system == system);
        match (scoped.next(), scoped.next()) {
            (Some(one), None) => Some(one),
            _ => None,
        }
    }

    /// Atomic: write tmp file in the same dir, then rename. Creates parent dirs.
    /// One writer at a time, as they share the temp file.
    pub fn save(&self) -> Result<()> {
        let _writing = writing();
        self.write()
    }

    fn write(&self) -> Result<()> {
        let disk: Vec<DiskEntry> = self
            .entries
            .iter()
            .map(|e| DiskEntry {
                rom_id: e.rom_id,
                system: e.system.clone(),
                game_name: e.game_name.clone(),
                candidate_basenames: e.candidate_basenames.clone(),
            })
            .collect();
        write_atomic(&self.path, to_json_ascii_pretty(&disk)?.as_bytes())
    }
}

fn backup_path(path: &Path) -> PathBuf {
    let mut bak = path.as_os_str().to_owned();
    bak.push(".bak");
    PathBuf::from(bak)
}

/// Held while the file is written. [`update`] and [`update_entry`] hold it from their read on, so they do not
/// lose each other's entries within this process.
/// [`MappingCache::save`] holds it for the write only, so saving a copy loaded long before can still undo what others
/// saved meanwhile.
static WRITING: Mutex<()> = Mutex::new(());

fn writing() -> MutexGuard<'static, ()> {
    WRITING.lock().unwrap_or_else(|e| e.into_inner())
}

/// Load the cache at `path`, `change` it and save it, one writer at a time. Returns what was saved.
/// Call it when the change is known. What was read long before the write would undo what others saved meanwhile.
pub fn update(path: &Path, change: impl FnOnce(&mut MappingCache)) -> Result<MappingCache> {
    let _writing = writing();
    let mut cache = MappingCache::load(path)?;
    change(&mut cache);
    cache.write()?;
    Ok(cache)
}

/// [`update`] that adds one entry, without a write when the file has it already.
pub fn update_entry(path: &Path, entry: RomEntry) -> Result<MappingCache> {
    let _writing = writing();
    let mut cache = MappingCache::load(path)?;
    if !cache.entries.contains(&entry) {
        cache.add(entry);
        cache.write()?;
    }
    Ok(cache)
}

/// Shared by download and scan so both produce identical entries (uses `library::candidate_basenames`).
pub fn seed_entry(rom_id: i64, system: &str, game_name: &str, file_names: &[String]) -> RomEntry {
    RomEntry {
        rom_id,
        system: system.to_string(),
        game_name: game_name.to_string(),
        candidate_basenames: candidate_basenames(game_name, file_names),
    }
}
