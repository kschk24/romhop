//! Port of `upload_game` and `run_upload_batch`.
use std::path::Path;
use std::time::Duration;

use crate::cancel::CancelToken;
use crate::error::Result;
use crate::local_index::LocalGame;
use crate::mapping_cache::MappingCache;
use crate::romm_client::RommClient;
use crate::upload_session::UploadSession;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UploadResult {
    pub game_name: String,
    pub system: String,
    pub uploaded_files: Vec<String>,
    /// Files RomM already had (`Error::AlreadyExists`) - skipped, not errors.
    pub skipped_files: Vec<String>,
    pub seeded: bool,
    /// Always false for now: the list endpoint does not expose `is_identified`.
    pub pending_metadata: bool,
    /// Scan connect/timeout failed (or `scan_timeout` is zero); a basic cache entry was seeded instead.
    pub fallback: bool,
}

/// User-visible activity line (Python `ActivityEvent`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UploadEvent {
    pub is_error: bool,
    pub message: String,
}

pub struct UploadOptions<'a> {
    /// Zero = skip the scan and use the fallback path.
    pub scan_timeout: Duration,
    pub chunk_size: u64,
    pub cancel: Option<&'a CancelToken>,
    /// `(file_name, bytes_sent_for_whole_game, total_bytes_of_game)`.
    pub progress: Option<&'a mut dyn FnMut(&str, u64, u64)>,
    pub on_event: Option<&'a mut dyn FnMut(UploadEvent)>,
    /// Batch only: `(index_1_based, total, game_name)`.
    pub on_item_started: Option<&'a mut dyn FnMut(usize, usize, &str)>,
    /// Batch only: `(game_name, message)`.
    pub on_item_error: Option<&'a mut dyn FnMut(&str, &str)>,
}

impl Default for UploadOptions<'_> {
    fn default() -> Self {
        UploadOptions {
            scan_timeout: Duration::from_secs(120),
            chunk_size: crate::romm_upload::UPLOAD_CHUNK_SIZE,
            cancel: None,
            progress: None,
            on_event: None,
            on_item_started: None,
            on_item_error: None,
        }
    }
}

/// Upload every real rom file (`upload_discover::is_real_rom_file`, path via `game_file_path`), then quick-scan, then
/// `find_roms_by_fs_names`, then seed `cache` (`mapping_cache::seed_entry`, saved) so saves sync at once; if the scan failed seed
/// a `rom_id: 0` entry keyed by `game_name` with `library::candidate_basenames`. `Err(Error::Cancelled)` when `cancel` fires.
/// Messages exactly as Python (`Uploaded <g> (<n> file(s))`, `, <k> already existed`, `Already in RomM: ...`,
/// `... - run a Scan in RomM to finish importing`, `Upload skipped: <g> - no real rom files found`).
#[allow(clippy::too_many_arguments)]
pub fn upload_game(
    _game: &LocalGame,
    _client: &RommClient,
    _platform_id: i64,
    _platform_slug: &str,
    _roms_root: &Path,
    _cache: &mut MappingCache,
    _session: &UploadSession,
    _opts: &mut UploadOptions<'_>,
) -> Result<UploadResult> {
    todo!("upload-client-upload-game: upload_game")
}

/// `jobs` = `(game, platform_id, platform_slug)`. `session.set_in_progress()` first, bracket every upload id with
/// `add_upload`/`remove_upload` (via `UploadRomOptions` hooks), `session.clear()` unless cancelled. A per-game error goes to
/// `on_item_error` + an error `UploadEvent`; the batch continues. Returns `Ok(true)` when not cancelled.
pub fn run_upload_batch(
    _jobs: &[(LocalGame, i64, String)],
    _client: &RommClient,
    _roms_root: &Path,
    _cache: &mut MappingCache,
    _session: &UploadSession,
    _opts: &mut UploadOptions<'_>,
) -> Result<bool> {
    todo!("upload-client-upload-game: run_upload_batch")
}
