use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use crate::error::Result;

/// JSON schema identical to Python: list of `{rom_id, system, game_name, candidate_basenames: [sorted...]}`, indent 2.
#[derive(Debug, Clone, PartialEq)]
pub struct RomEntry {
    pub rom_id: i64,
    pub system: String,
    pub game_name: String,
    pub candidate_basenames: BTreeSet<String>,
}

pub struct MappingCache {
    pub path: PathBuf,
    pub(crate) entries: Vec<RomEntry>,
}

impl MappingCache {
    /// Missing file -> empty.
    pub fn load(path: &Path) -> Result<Self> { todo!("mapping-cache") }
    /// Replaces any entry with the same rom_id.
    pub fn add(&mut self, entry: RomEntry) { todo!("mapping-cache") }
    /// Entries whose candidate basenames match `norm(basename)`.
    pub fn candidates_for(&self, basename: &str) -> Vec<&RomEntry> { todo!("mapping-cache") }
    pub fn entries(&self) -> Vec<RomEntry> { todo!("mapping-cache") }
    /// Unique match, or (if several) the unique one in `system`; else None.
    pub fn find_by_basename(&self, basename: &str, system: Option<&str>) -> Option<&RomEntry> { todo!("mapping-cache") }
    /// Atomic: write tmp file in the same dir, then rename (TASK-059). Creates parent dirs.
    pub fn save(&self) -> Result<()> { todo!("mapping-cache") }
}

/// Shared by download and scan so both produce identical entries (uses `library::candidate_basenames`).
pub fn seed_entry(rom_id: i64, system: &str, game_name: &str, file_names: &[String]) -> RomEntry { todo!("mapping-cache") }
