use crate::config::Settings;
use crate::error::Result;
use crate::local_index::MatchResult;
use crate::mapping_cache::MappingCache;
use crate::platform_names::PlatformNames;
use crate::romm_client::RommClient;

/// list roms -> `names.update_from_roms` -> index local -> match -> one `seed_entry` per match -> `cache.save()`.
/// No printing, no prompts. Persists `names` too.
pub fn run_scan(client: &RommClient, cache: &mut MappingCache, names: &mut PlatformNames, settings: &Settings) -> Result<MatchResult> { todo!("scan") }
