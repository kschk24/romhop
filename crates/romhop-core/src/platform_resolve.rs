use serde_json::Value;

use crate::model::Overrides;
use crate::platform_map::DEFAULT_PLATFORM_OVERRIDES;

/// Candidate RomM slugs for an ES-DE system dir, priority order: override > default > identity.
pub fn invert_to_slugs(system: &str, overrides: &Overrides) -> Vec<String> {
    let mut slugs: Vec<String> = Vec::new();
    let mut add = |slug: &str| {
        if !slugs.iter().any(|s| s == slug) {
            slugs.push(slug.to_owned());
        }
    };
    for (slug, esde_dir) in overrides {
        if esde_dir == system {
            add(slug);
        }
    }
    for (slug, esde_dir) in DEFAULT_PLATFORM_OVERRIDES {
        if *esde_dir == system {
            add(slug);
        }
    }
    add(system); // identity: system dir name == RomM slug for most platforms
    slugs
}

/// First platform whose `fs_slug` or `slug` matches a candidate, else None.
pub fn resolve_platform(
    system: &str,
    romm_platforms: &[Value],
    overrides: &Overrides,
) -> Option<Value> {
    for slug in invert_to_slugs(system, overrides) {
        for p in romm_platforms {
            let matches = |key: &str| p.get(key).and_then(Value::as_str) == Some(slug.as_str());
            if matches("fs_slug") || matches("slug") {
                return Some(p.clone());
            }
        }
    }
    None
}
