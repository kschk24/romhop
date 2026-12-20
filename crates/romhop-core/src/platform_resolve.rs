use serde_json::Value;

use crate::model::Overrides;

/// Candidate RomM slugs for an ES-DE system dir, priority order: override > default > identity.
pub fn invert_to_slugs(system: &str, overrides: &Overrides) -> Vec<String> { todo!("platform-resolve") }
/// First platform whose `fs_slug` or `slug` matches a candidate, else None.
pub fn resolve_platform(system: &str, romm_platforms: &[Value], overrides: &Overrides) -> Option<Value> { todo!("platform-resolve") }
