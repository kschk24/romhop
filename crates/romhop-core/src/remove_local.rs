//! Remove a downloaded game from the local library (TASK-074). Core owns the whole operation.
use crate::config::Settings;
use crate::mapping_cache::MappingCache;
use crate::model::Rom;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RemoveOptions {
    /// Also delete the game's save files and savestates (matched via the mapping cache basenames). Default off.
    pub delete_saves: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RemoveReport {
    pub files_removed: usize,
    pub saves_removed: usize,
    /// One user-facing line per failure (permission denied, ...). Never panics, never aborts the rest.
    pub errors: Vec<String>,
}

/// Delete the local ROM file(s) / game folder (.m3u + noload.txt included) of `rom` under `settings.roms_root`
/// and drop its mapping-cache entry (the caller saves `cache`). A file that is already gone is not an error.
pub fn remove_local(_settings: &Settings, _cache: &mut MappingCache, _rom: &Rom, _opts: &RemoveOptions) -> RemoveReport {
    todo!("remove-core")
}
