//! When to show "What's new": once after the running version became newer than the last one seen.
use std::fs;
use std::path::Path;

use semver::Version;

use crate::error::Result;
use crate::{fsutil, paths};

/// Whether the dialog should open by itself. Call at startup, before anything can write settings:
/// without a stored version, existing settings mean an upgrade from the Python app (show it), and no
/// settings mean a fresh install (only store the version).
pub fn due(settings_path: &Path, seen_path: &Path, current: &str) -> bool {
    match fs::read_to_string(seen_path) {
        Ok(seen) => match (Version::parse(seen.trim()), Version::parse(current)) {
            (Ok(seen), Ok(current)) => current > seen,
            // A damaged file: show it once, marking rewrites it.
            _ => true,
        },
        Err(_) => {
            let upgrade = settings_path.exists() || paths::legacy_settings_path(settings_path).exists();
            if !upgrade && let Err(e) = mark_seen(seen_path, current) {
                log::warn!("storing the seen version failed: {e}");
            }
            upgrade
        }
    }
}

/// Remember that the changelog up to `current` was shown.
pub fn mark_seen(seen_path: &Path, current: &str) -> Result<()> {
    fsutil::write_atomic(seen_path, current.as_bytes())
}
