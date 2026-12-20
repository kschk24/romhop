//! Port of `sync.py` (matching + push of one file). Watching lives in `sync_watch.rs`.
use std::collections::HashMap;
use std::path::Path;

use crate::error::Result;
use crate::mapping_cache::{MappingCache, RomEntry};
use crate::model::Overrides;
use crate::romm_client::RommClient;

/// Extensions of RetroArch save files, lowercase, with dot: `.srm`, `.sav`.
pub const SAVE_EXTS: [&str; 2] = [".srm", ".sav"];

/// True for RetroArch savestates: `.state` plus any digit run (`.state`, `.state1`, `.state995`), case-insensitive.
pub fn is_state_file(_name: &str) -> bool {
    todo!("sync-match: is_state_file")
}

/// Save file (`SAVE_EXTS`, case-insensitive) or savestate.
pub fn is_watched_file(_name: &str) -> bool {
    todo!("sync-match: is_watched_file")
}

/// Last-uploaded content digest (lowercase md5 hex via the `md5` crate) per file path string. Skips no-op rewrites.
pub type Seen = HashMap<String, String>;

/// Called with the file and the colliding cache entries when a save cannot be tied to exactly one rom.
pub type OnAmbiguous<'a> = &'a mut dyn FnMut(&Path, &[RomEntry]);

/// Match a save/state file to a rom and upload it. `Ok(true)` = uploaded.
/// Core = parent dir name (RomM `emulator`). Candidates from `cache.candidates_for(file stem)`: one -> use it; several ->
/// keep those whose `system == system_for_core(core, core_overrides)`, exactly one -> use it, else call `on_ambiguous` and return `Ok(false)`.
/// Not watched / no candidate / unreadable file / unchanged digest in `seen` -> `Ok(false)`.
/// Route by extension: `.state*` -> `client.upload_state`, else `client.upload_save`. Record digest in `seen` after upload.
pub fn push_save_file(
    _path: &Path,
    _cache: &MappingCache,
    _client: &RommClient,
    _seen: &mut Seen,
    _core_overrides: &Overrides,
    _on_ambiguous: Option<OnAmbiguous<'_>>,
) -> Result<bool> {
    todo!("sync-match: push_save_file")
}
