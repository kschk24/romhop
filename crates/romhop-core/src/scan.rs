use crate::config::Settings;
use crate::error::Result;
use crate::local_index::{index_local_library, match_to_roms, MatchResult};
use crate::mapping_cache::{seed_entry, MappingCache};
use crate::platform_map::esde_system_for_slug;
use crate::platform_names::PlatformNames;
use crate::romm_client::RommClient;

/// list roms -> `names.update_from_roms` -> index local -> match -> one `seed_entry` per match -> `cache.save()`.
/// No printing, no prompts. Persists `names` too.
pub fn run_scan(client: &RommClient, cache: &mut MappingCache, names: &mut PlatformNames, settings: &Settings) -> Result<MatchResult> {
    let roms = client.list_roms(None)?;
    names.update_from_roms(&roms);
    let locals = index_local_library(&settings.roms_root, &settings.platform_overrides, None);
    let result = match_to_roms(&locals, &roms, &settings.platform_overrides);
    for (local, rom) in &result.matched {
        let system = esde_system_for_slug(&rom.platform_slug, &settings.platform_overrides);
        cache.add(seed_entry(rom.id, &system, &rom.fs_name_no_ext, &local.file_names));
    }
    cache.save()?;
    names.save()?;
    Ok(result)
}
