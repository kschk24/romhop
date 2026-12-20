//! Port of `sync.py` (matching + push of one file). Watching lives in `sync_watch.rs`.
use std::collections::HashMap;
use std::path::Path;

use crate::error::Result;
use crate::mapping_cache::{MappingCache, RomEntry};
use crate::model::Overrides;
use crate::platform_map::system_for_core;
use crate::romm_client::RommClient;

/// Extensions of RetroArch save files, lowercase, with dot: `.srm`, `.sav`.
pub const SAVE_EXTS: [&str; 2] = [".srm", ".sav"];

/// True for RetroArch savestates: `.state` plus any digit run (`.state`, `.state1`, `.state995`), case-insensitive.
pub fn is_state_file(name: &str) -> bool {
    let lower = name.to_lowercase();
    // Strip the slot index, then require `.state` right before it.
    lower
        .trim_end_matches(|c: char| c.is_ascii_digit())
        .ends_with(".state")
}

/// Save file (`SAVE_EXTS`, case-insensitive) or savestate.
pub fn is_watched_file(name: &str) -> bool {
    let ext = Path::new(name)
        .extension()
        .map(|e| format!(".{}", e.to_string_lossy().to_lowercase()));
    ext.is_some_and(|e| SAVE_EXTS.contains(&e.as_str())) || is_state_file(name)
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
    path: &Path,
    cache: &MappingCache,
    client: &RommClient,
    seen: &mut Seen,
    core_overrides: &Overrides,
    on_ambiguous: Option<OnAmbiguous<'_>>,
) -> Result<bool> {
    let Some(name) = path.file_name().map(|n| n.to_string_lossy().into_owned()) else {
        return Ok(false);
    };
    if !is_watched_file(&name) {
        return Ok(false);
    }
    let core = path
        .parent()
        .and_then(|p| p.file_name())
        .map(|c| c.to_string_lossy().into_owned())
        .unwrap_or_default();
    let stem = path
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let candidates = cache.candidates_for(&stem);
    let entry: &RomEntry = match candidates.as_slice() {
        [] => return Ok(false),
        [only] => only,
        many => {
            let scoped: Vec<&RomEntry> = match system_for_core(&core, core_overrides) {
                Some(system) => many
                    .iter()
                    .copied()
                    .filter(|c| c.system == system)
                    .collect(),
                None => Vec::new(),
            };
            match scoped.as_slice() {
                [one] => one,
                _ => {
                    if let Some(report) = on_ambiguous {
                        let owned: Vec<RomEntry> = many.iter().map(|e| (*e).clone()).collect();
                        report(path, &owned);
                    }
                    return Ok(false);
                }
            }
        }
    };
    // Unreadable (vanished or locked between detection and read): skip this event, like Python.
    let Ok(data) = std::fs::read(path) else {
        return Ok(false);
    };
    let digest = format!("{:x}", md5::compute(&data));
    let key = path.to_string_lossy().into_owned();
    if seen.get(&key) == Some(&digest) {
        return Ok(false);
    }
    // Route by extension: savestates go to /api/states, save files to /api/saves.
    if is_state_file(&name) {
        client.upload_state(entry.rom_id, Some(&core), &name, &data)?;
    } else {
        client.upload_save(entry.rom_id, Some(&core), &name, &data)?;
    }
    seen.insert(key, digest);
    Ok(true)
}
