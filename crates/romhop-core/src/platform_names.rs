use std::collections::BTreeMap;
use std::path::PathBuf;

use crate::error::Result;
use crate::model::Rom;

/// Persisted `platform_names.json`: RomM slug -> display name (plain JSON object).
pub struct PlatformNames {
    pub path: PathBuf,
    pub(crate) names: BTreeMap<String, String>,
}

impl PlatformNames {
    /// Missing file -> empty map.
    pub fn load(path: PathBuf) -> Result<Self> { todo!("platform-names") }
    pub fn update_from_roms(&mut self, roms: &[Rom]) { todo!("platform-names") }
    /// Stored name, else the slug.
    pub fn name_for(&self, slug: &str) -> String { todo!("platform-names") }
    pub fn save(&self) -> Result<()> { todo!("platform-names") }
}

/// Display name for a rom's platform (Python `display_name`).
pub fn display_name(rom: &Rom, names: Option<&PlatformNames>) -> String { todo!("platform-names") }
