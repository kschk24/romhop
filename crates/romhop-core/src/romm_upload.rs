//! Platform creation and chunked rom upload on `RommClient` (port of `create_platform`, `upload_rom`, `_cancel_upload`).
use std::path::Path;

use serde_json::Value;

use crate::cancel::CancelToken;
use crate::error::Result;
use crate::romm_client::RommClient;

/// Default chunk size, 1 MiB (`Settings.upload_chunk_size_mb` overrides, in MiB).
pub const UPLOAD_CHUNK_SIZE: u64 = 1 << 20;

pub struct UploadRomOptions<'a> {
    pub cancel: Option<&'a CancelToken>,
    pub chunk_size: u64,
    /// Bytes of each chunk after it was PUT.
    pub progress: Option<&'a mut dyn FnMut(u64)>,
    /// Called with the `upload_id` right after `/start`.
    pub on_session_start: Option<&'a mut dyn FnMut(&str)>,
    /// Called after `/complete`, after a cancel, or after a failure.
    pub on_session_end: Option<&'a mut dyn FnMut(&str)>,
}

impl Default for UploadRomOptions<'_> {
    fn default() -> Self {
        UploadRomOptions { cancel: None, chunk_size: UPLOAD_CHUNK_SIZE, progress: None, on_session_start: None, on_session_end: None }
    }
}

impl RommClient {
    /// Existing platform whose `fs_slug` or `slug` equals `fs_slug` (via `list_platforms`), else POST /api/platforms `{"fs_slug":..}`.
    /// 403 -> `Error::InsufficientScope{scope:"platforms.read"|"platforms.write"}`.
    pub fn create_platform(&self, _fs_slug: &str) -> Result<Value> {
        todo!("upload-client: create_platform")
    }

    /// Chunked start -> PUT chunks -> complete (headers x-upload-platform / -filename / -total-size / -total-chunks, then x-chunk-index).
    /// `file_name` is a bare leaf. A 400 whose `detail` contains "already exists" -> `Error::AlreadyExists(file_name)`;
    /// 403 -> `Error::InsufficientScope{scope:"roms.write"}`; cancel set between chunks -> cancel the session, `on_session_end`, `Error::Cancelled`;
    /// any other failure cancels the session, calls `on_session_end`, returns the error.
    pub fn upload_rom(&self, _platform_id: i64, _file_path: &Path, _file_name: &str, _opts: &mut UploadRomOptions<'_>) -> Result<()> {
        todo!("upload-client: upload_rom")
    }

    /// POST /api/roms/upload/{id}/cancel. Best effort: every error is swallowed.
    pub fn cancel_upload(&self, _upload_id: &str) {
        todo!("upload-client: cancel_upload")
    }
}
