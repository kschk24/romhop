//! Port of `upload_session.py`: crash-safe bookkeeping so a killed upload leaves reapable orphans.
//! File `upload_session.json`, same schema as Python: `{"in_progress": bool, "active_uploads": [{"upload_id","platform_id","file_name"}]}`.
//! Writes are atomic (`fsutil::write_atomic`); read errors/missing file = empty.
use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use crate::error::{Error, Result};
use crate::fsutil::{to_json_ascii_compact, write_atomic};
use crate::romm_client::RommClient;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RecoveryInfo {
    pub was_dirty: bool,
    /// Orphan upload ids the server confirmed cancelled.
    pub reaped: usize,
}

pub struct UploadSession {
    pub path: PathBuf,
}

impl UploadSession {
    pub fn new(path: &Path) -> Self {
        UploadSession {
            path: path.to_path_buf(),
        }
    }
    /// `upload_session.json` next to the mapping cache (the one place both frontends derive it from).
    pub fn beside(mapping_cache_path: &Path) -> Self {
        Self::new(&crate::paths::sibling_data_file(
            mapping_cache_path,
            "upload_session.json",
        ))
    }
    /// `<paths::data_dir()>/upload_session.json`.
    pub fn at_default_path() -> Self {
        UploadSession {
            path: crate::paths::data_dir().join("upload_session.json"),
        }
    }
    /// Write `{"in_progress": true, "active_uploads": []}`.
    pub fn set_in_progress(&self) -> Result<()> {
        self.save(&json!({"in_progress": true, "active_uploads": []}))
    }
    /// Append an in-flight upload (right after `/start`) and set `in_progress`.
    pub fn add_upload(&self, upload_id: &str, platform_id: i64, file_name: &str) -> Result<()> {
        let mut data = self.load();
        let mut uploads = data["active_uploads"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        uploads.push(
            json!({"upload_id": upload_id, "platform_id": platform_id, "file_name": file_name}),
        );
        data["active_uploads"] = Value::Array(uploads);
        data["in_progress"] = Value::Bool(true);
        self.save(&data)
    }
    /// Drop `upload_id` from `active_uploads`.
    pub fn remove_upload(&self, upload_id: &str) -> Result<()> {
        let mut data = self.load();
        let uploads: Vec<Value> = data["active_uploads"]
            .as_array()
            .cloned()
            .unwrap_or_default()
            .into_iter()
            .filter(|u| u["upload_id"].as_str() != Some(upload_id))
            .collect();
        data["active_uploads"] = Value::Array(uploads);
        self.save(&data)
    }
    /// Delete the file; missing is fine.
    pub fn clear(&self) -> Result<()> {
        match std::fs::remove_file(&self.path) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(Error::io(&self.path, e)),
        }
    }
    /// Cancel every leftover upload id via `client.cancel_upload` (best effort: failures are skipped), clear the file, report only confirmed cancels.
    /// Idempotent: a second call finds nothing.
    pub fn recover(&self, client: &RommClient) -> Result<RecoveryInfo> {
        let data = self.load();
        let was_dirty = data["in_progress"].as_bool().unwrap_or(false);
        let mut reaped = 0;
        for entry in data["active_uploads"].as_array().into_iter().flatten() {
            if let Some(id) = entry["upload_id"].as_str().filter(|i| !i.is_empty()) {
                // A failed cancel (404, expired session, unreachable) must not stop recovery.
                if client.cancel_upload(id).is_ok() {
                    reaped += 1;
                }
            }
        }
        self.clear()?;
        Ok(RecoveryInfo { was_dirty, reaped })
    }
}

impl UploadSession {
    fn load(&self) -> Value {
        std::fs::read_to_string(&self.path)
            .ok()
            .and_then(|t| serde_json::from_str::<Value>(&t).ok())
            .filter(Value::is_object)
            .unwrap_or_else(|| json!({}))
    }
    fn save(&self, data: &Value) -> Result<()> {
        write_atomic(&self.path, to_json_ascii_compact(data)?.as_bytes())
    }
}
