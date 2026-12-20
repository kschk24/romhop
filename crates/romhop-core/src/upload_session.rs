//! Port of `upload_session.py`: crash-safe bookkeeping so a killed upload leaves reapable orphans.
//! File `upload_session.json`, same schema as Python: `{"in_progress": bool, "active_uploads": [{"upload_id","platform_id","file_name"}]}`.
//! Writes are atomic (`fsutil::write_atomic`); read errors/missing file = empty.
use std::path::{Path, PathBuf};

use crate::error::Result;
use crate::romm_client::RommClient;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RecoveryInfo {
    pub was_dirty: bool,
    /// Orphan upload ids cancelled.
    pub reaped: usize,
}

pub struct UploadSession {
    pub path: PathBuf,
}

impl UploadSession {
    pub fn new(path: &Path) -> Self {
        UploadSession { path: path.to_path_buf() }
    }
    /// `<paths::data_dir()>/upload_session.json`.
    pub fn at_default_path() -> Self {
        UploadSession { path: crate::paths::data_dir().join("upload_session.json") }
    }
    /// Write `{"in_progress": true, "active_uploads": []}`.
    pub fn set_in_progress(&self) -> Result<()> {
        todo!("upload-session: set_in_progress")
    }
    /// Append an in-flight upload (right after `/start`) and set `in_progress`.
    pub fn add_upload(&self, _upload_id: &str, _platform_id: i64, _file_name: &str) -> Result<()> {
        todo!("upload-session: add_upload")
    }
    /// Drop `upload_id` from `active_uploads`.
    pub fn remove_upload(&self, _upload_id: &str) -> Result<()> {
        todo!("upload-session: remove_upload")
    }
    /// Delete the file; missing is fine.
    pub fn clear(&self) -> Result<()> {
        todo!("upload-session: clear")
    }
    /// Cancel every leftover upload id via `client.cancel_upload` (infallible, best effort), clear the file, report.
    /// Idempotent: a second call finds nothing.
    pub fn recover(&self, _client: &RommClient) -> Result<RecoveryInfo> {
        todo!("upload-session: recover")
    }
}
