use crate::config::{Settings, check_roms_root};
use crate::error::Result;
use crate::local_index::{MatchResult, index_local_library, match_to_roms};
use crate::mapping_cache::{MappingCache, seed_entry, update};
use crate::platform_map::esde_system_for_slug;
use crate::platform_names::PlatformNames;
use crate::romm_client::RommClient;

/// Read-only half of a scan: list roms -> `names.update_from_roms` (persisted) -> index local -> match.
/// Nothing is written to the mapping cache; show the result, then call [`apply_scan`].
/// An unusable ROMs folder is `Error::RomsRoot`, raised before any request.
pub fn preview_scan(client: &RommClient, names: &mut PlatformNames, settings: &Settings) -> Result<MatchResult> {
    check_roms_root(settings)?;
    let roms = client.list_roms(None)?;
    names.update_from_roms(&roms);
    names.save()?;
    let locals = index_local_library(&settings.roms_root, &settings.platform_overrides, None);
    Ok(match_to_roms(&locals, &roms, &settings.platform_overrides))
}

/// Write half: one `seed_entry` per match, added to the cache file as it is now; `cache` becomes what was saved.
pub fn apply_scan(cache: &mut MappingCache, settings: &Settings, result: &MatchResult) -> Result<()> {
    *cache = update(&cache.path, |fresh| {
        for (local, rom) in &result.matched {
            let system = esde_system_for_slug(&rom.platform_slug, &settings.platform_overrides);
            fresh.add(seed_entry(rom.id, &system, &rom.fs_name_no_ext, &local.file_names));
        }
    })?;
    Ok(())
}

/// [`preview_scan`] + [`apply_scan`]. No printing, no prompts.
pub fn run_scan(
    client: &RommClient,
    cache: &mut MappingCache,
    names: &mut PlatformNames,
    settings: &Settings,
) -> Result<MatchResult> {
    let result = preview_scan(client, names, settings)?;
    apply_scan(cache, settings, &result)?;
    Ok(result)
}
