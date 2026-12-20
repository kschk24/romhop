use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};
use crate::library::{candidate_basenames, norm};

/// JSON schema identical to Python: list of `{rom_id, system, game_name, candidate_basenames: [sorted...]}`, indent 2.
#[derive(Debug, Clone, PartialEq)]
pub struct RomEntry {
    pub rom_id: i64,
    pub system: String,
    pub game_name: String,
    pub candidate_basenames: BTreeSet<String>,
}

/// On-disk shape. Mirrors the Python dict keys exactly.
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
    /// Missing file -> empty.
    pub fn load(path: &Path) -> Result<Self> {
        let entries = match std::fs::read_to_string(path) {
            Ok(text) => {
                let raw: Vec<DiskEntry> = serde_json::from_str(&text)?;
                raw.into_iter()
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
        Ok(Self { path: path.to_path_buf(), entries })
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

    /// Atomic: write tmp file in the same dir, then rename (TASK-059). Creates parent dirs.
    pub fn save(&self) -> Result<()> {
        let parent = self.path.parent().filter(|p| !p.as_os_str().is_empty());
        if let Some(parent) = parent {
            std::fs::create_dir_all(parent).map_err(|e| Error::io(parent, e))?;
        }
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
        let text = serde_json::to_string_pretty(&disk)?;

        let mut tmp_name = self.path.file_name().unwrap_or_default().to_os_string();
        tmp_name.push(".tmp");
        let tmp = self.path.with_file_name(tmp_name);
        std::fs::write(&tmp, text).map_err(|e| Error::io(&tmp, e))?;
        std::fs::rename(&tmp, &self.path).map_err(|e| Error::io(&self.path, e))
    }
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
