//! Covers on disk: `<cache_dir>/covers/<rom id>.img`, the full-size source as RomM serves it.
use std::path::Path;

use crate::romm_client::RommClient;
use crate::{Error, Rom, paths};

/// Cover of `rom`, from disk when cached, else downloaded and cached. `None` when the rom has no cover.
/// `connect` runs only on a cache miss, so cached covers show without a login or a reachable server.
pub fn cover_bytes<E: From<Error>>(
    cache_dir: &Path,
    rom: &Rom,
    connect: impl FnOnce() -> Result<RommClient, E>,
) -> Result<Option<Vec<u8>>, E> {
    let Some(url) = rom.url_cover.as_deref().filter(|u| !u.is_empty()) else {
        return Ok(None);
    };
    let dest = paths::covers_dir(cache_dir).join(format!("{}.img", rom.id));
    // A zero-byte file is a truncated earlier write: refetch instead of serving it forever.
    if let Ok(bytes) = std::fs::read(&dest)
        && !bytes.is_empty()
    {
        return Ok(Some(bytes));
    }
    let bytes = connect()?.download_cover(url)?;
    if let Some(dir) = dest.parent() {
        // Caching is best effort: a read-only cache dir MUST NOT hide the cover.
        let _ = std::fs::create_dir_all(dir).and_then(|_| std::fs::write(&dest, &bytes));
    }
    Ok(Some(bytes))
}
