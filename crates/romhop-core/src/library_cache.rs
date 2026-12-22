//! The last rom list on disk, so a launch can show the library before the server has answered.
use std::path::Path;

use crate::fsutil::write_atomic;
use crate::{Result, Rom};

#[derive(serde::Serialize, serde::Deserialize)]
struct Cache {
    /// Server the list came from: another server's games must not show up.
    url: String,
    roms: Vec<Rom>,
}

/// `None` when there is no readable list of this server.
pub fn load(path: &Path, url: &str) -> Option<Vec<Rom>> {
    let cache: Cache = serde_json::from_slice(&std::fs::read(path).ok()?).ok()?;
    (cache.url == url).then_some(cache.roms)
}

/// Written atomically: a kill mid-write must not leave half a list.
pub fn save(path: &Path, url: &str, roms: &[Rom]) -> Result<()> {
    let cache = Cache {
        url: url.to_owned(),
        roms: roms.to_vec(),
    };
    write_atomic(path, &serde_json::to_vec(&cache)?)
}
