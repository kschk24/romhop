use std::path::{Path, PathBuf};

use crate::cancel::CancelToken;
use crate::error::Result;
use crate::mapping_cache::MappingCache;
use crate::model::{Overrides, Rom};
use crate::romm_client::RommClient;

/// Paces a download to a max rate. `kbps` is KiB/s (0 = unlimited), re-read on every tick so it can change mid-download.
/// `now`/`sleep` injectable for tests.
pub struct RateLimiter {
    pub(crate) kbps: Box<dyn Fn() -> u64 + Send>,
    pub(crate) now: Box<dyn Fn() -> std::time::Duration + Send>,
    pub(crate) sleep: Box<dyn Fn(std::time::Duration) + Send>,
    pub(crate) last_total: u64,
    pub(crate) last_time: std::time::Duration,
}

impl RateLimiter {
    pub fn new(kbps: Box<dyn Fn() -> u64 + Send>) -> Self { todo!("download") }
    pub fn with_clock(kbps: Box<dyn Fn() -> u64 + Send>, now: Box<dyn Fn() -> std::time::Duration + Send>, sleep: Box<dyn Fn(std::time::Duration) + Send>) -> Self { todo!("download") }
    /// Call after each chunk with the cumulative byte count; sleeps the shortfall (token-bucket style).
    pub fn tick(&mut self, downloaded_total: u64) { todo!("download") }
}

pub struct DownloadOptions<'a> {
    pub roms_root: &'a Path,
    pub cache: &'a mut MappingCache,
    pub overrides: &'a Overrides,
    /// None = decide from the rom (`has_multiple_files`) and the payload head (zip/7z single-file vs server bundle).
    pub is_multi_file: Option<bool>,
    /// (downloaded, total)
    pub on_progress: Option<&'a mut dyn FnMut(u64, Option<u64>)>,
    pub cancel: Option<&'a CancelToken>,
    pub rate_limit_kbps: u64,
}

/// Stream to `<system>/<name>.part`, then finalize (rename single file / extract multi-disc bundle via
/// `library::write_game`), add a `mapping_cache::seed_entry` and save the cache. Cancel -> Err(Cancelled), `.part` removed.
/// Returns the final path (single file) or the .m3u path.
pub fn download_rom(rom: &Rom, client: &RommClient, opts: DownloadOptions<'_>) -> Result<PathBuf> { todo!("download") }
