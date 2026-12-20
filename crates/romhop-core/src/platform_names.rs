use std::collections::BTreeMap;
use std::path::PathBuf;

use crate::error::{Error, Result};
use crate::model::Rom;

/// Persisted `platform_names.json`: RomM slug -> display name (plain JSON object).
pub struct PlatformNames {
    pub path: PathBuf,
    pub(crate) names: BTreeMap<String, String>,
}

impl PlatformNames {
    /// Missing file -> empty map.
    pub fn load(path: PathBuf) -> Result<Self> {
        let names = match std::fs::read_to_string(&path) {
            Ok(text) => serde_json::from_str(&text)?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => BTreeMap::new(),
            Err(e) => return Err(Error::io(&path, e)),
        };
        Ok(Self { path, names })
    }

    /// Records every non-empty `platform_name` seen on the roms, then saves when something changed.
    /// Save failures are ignored here (signature has no `Result`); call `save` to see them.
    pub fn update_from_roms(&mut self, roms: &[Rom]) {
        let mut changed = false;
        for rom in roms {
            let Some(name) = rom.platform_name.as_deref().filter(|n| !n.is_empty()) else {
                continue;
            };
            if self.names.get(&rom.platform_slug).map(String::as_str) != Some(name) {
                self.names.insert(rom.platform_slug.clone(), name.to_owned());
                changed = true;
            }
        }
        if changed {
            let _ = self.save();
        }
    }

    /// Stored name, else the slug.
    pub fn name_for(&self, slug: &str) -> String {
        self.names.get(slug).cloned().unwrap_or_else(|| slug.to_owned())
    }

    /// Atomic write: JSON to `<path>.tmp`, then rename over `path`.
    pub fn save(&self) -> Result<()> {
        if let Some(parent) = self.path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| Error::io(parent, e))?;
        }
        let mut tmp = self.path.clone().into_os_string();
        tmp.push(".tmp");
        let tmp = PathBuf::from(tmp);
        let text = serde_json::to_string_pretty(&self.names)?;
        std::fs::write(&tmp, text).map_err(|e| Error::io(&tmp, e))?;
        std::fs::rename(&tmp, &self.path).map_err(|e| Error::io(&self.path, e))
    }
}

/// Display name for a rom's platform (Python `display_name`).
/// Order: the rom's own `platform_name` (non-empty), else the cache, else the slug.
pub fn display_name(rom: &Rom, names: Option<&PlatformNames>) -> String {
    if let Some(name) = rom.platform_name.as_deref().filter(|n| !n.is_empty()) {
        return name.to_owned();
    }
    match names {
        Some(names) => names.name_for(&rom.platform_slug),
        None => rom.platform_slug.clone(),
    }
}
