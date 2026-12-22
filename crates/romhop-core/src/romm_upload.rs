//! Platform creation and chunked rom upload on `RommClient` (port of `create_platform`, `upload_rom`, `_cancel_upload`).
use std::fs::File;
use std::io::Read;
use std::path::Path;

use serde_json::Value;

use crate::cancel::CancelToken;
use crate::error::{Error, Result};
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
        UploadRomOptions {
            cancel: None,
            chunk_size: UPLOAD_CHUNK_SIZE,
            progress: None,
            on_session_start: None,
            on_session_end: None,
        }
    }
}

impl RommClient {
    /// Existing platform whose `fs_slug` or `slug` equals `fs_slug` (via `list_platforms`), else POST /api/platforms `{"fs_slug":..}`.
    /// 403 -> `Error::InsufficientScope{scope:"platforms.read"|"platforms.write"}`.
    pub fn create_platform(&self, fs_slug: &str) -> Result<Value> {
        let platforms = match self.list_platforms() {
            Err(Error::Http { status: 403, .. }) => return Err(scope_error("platforms.read")),
            other => other?,
        };
        let same = |p: &Value, key: &str| p.get(key).and_then(Value::as_str) == Some(fs_slug);
        if let Some(found) = platforms.into_iter().find(|p| same(p, "fs_slug") || same(p, "slug")) {
            return Ok(found);
        }
        let mut req = self.agent.post(&self.url("/api/platforms"));
        if let Some(h) = self.auth_header() {
            req = req.header("Authorization", h.as_str());
        }
        let mut resp = req.send_json(serde_json::json!({ "fs_slug": fs_slug })).map_err(net)?;
        check(&mut resp, "platforms.write")?;
        read_json(&mut resp)
    }

    /// Chunked start -> PUT chunks -> complete (headers x-upload-platform / -filename / -total-size / -total-chunks, then x-chunk-index).
    /// `file_name` is a bare leaf. A 400 whose `detail` contains "already exists" -> `Error::AlreadyExists(file_name)`;
    /// 403 -> `Error::InsufficientScope{scope:"roms.write"}`; cancel set between chunks -> cancel the session, `on_session_end`, `Error::Cancelled`;
    /// `/complete` unanswered (or 502/504) -> `Error::Unconfirmed(file_name)` without a cancel;
    /// any other failure cancels the session, calls `on_session_end`, returns the error.
    pub fn upload_rom(
        &self,
        platform_id: i64,
        file_path: &Path,
        file_name: &str,
        opts: &mut UploadRomOptions<'_>,
    ) -> Result<()> {
        let chunk_size = opts.chunk_size.max(1);
        let mut file = File::open(file_path).map_err(|e| Error::io(file_path, e))?;
        let file_size = file.metadata().map_err(|e| Error::io(file_path, e))?.len();
        let total_chunks = file_size.div_ceil(chunk_size).max(1);

        let mut req = self
            .agent
            .post(&self.url("/api/roms/upload/start"))
            .header("x-upload-platform", platform_id.to_string().as_str())
            .header("x-upload-filename", file_name)
            .header("x-upload-total-size", file_size.to_string().as_str())
            .header("x-upload-total-chunks", total_chunks.to_string().as_str());
        if let Some(h) = self.auth_header() {
            req = req.header("Authorization", h.as_str());
        }
        let mut resp = req.send_empty().map_err(net)?;
        if resp.status().as_u16() == 400 {
            let body = read_text(&mut resp);
            let detail = serde_json::from_str::<Value>(&body)
                .ok()
                .and_then(|v| v.get("detail").and_then(Value::as_str).map(str::to_string))
                .unwrap_or_default();
            if detail.contains("already exists") {
                return Err(Error::AlreadyExists(file_name.to_string()));
            }
            return Err(Error::Http {
                status: 400,
                body: body.chars().take(200).collect(),
            });
        }
        check(&mut resp, "roms.write")?;
        let upload_id = read_json::<Value>(&mut resp)?
            .get("upload_id")
            .and_then(Value::as_str)
            .map(str::to_string)
            .ok_or_else(|| Error::Config("RomM upload/start returned no upload_id".into()))?;

        if let Some(cb) = opts.on_session_start.as_mut() {
            cb(&upload_id);
        }

        let sent = self.send_chunks(&upload_id, &mut file, file_path, total_chunks, chunk_size, opts);
        let outcome = sent.and_then(|()| {
            let mut req = self
                .agent
                .post(&self.url(&format!("/api/roms/upload/{upload_id}/complete")));
            if let Some(h) = self.auth_header() {
                req = req.header("Authorization", h.as_str());
            }
            let limit = Some(self.complete_timeout);
            let req = req
                .config()
                .timeout_recv_response(limit)
                .timeout_per_read(limit)
                .timeout_per_write(limit)
                .build();
            // No answer, or a proxy giving up on RomM: the server may still finish, so never cancel on these.
            let unknown = || Error::Unconfirmed(file_name.to_string());
            let mut resp = req.send_empty().map_err(|e| match net(e) {
                Error::Network(_) => unknown(),
                other => other,
            })?;
            if matches!(resp.status().as_u16(), 502 | 504) {
                return Err(unknown());
            }
            check_status(&mut resp)
        });
        if matches!(&outcome, Err(e) if !matches!(e, Error::Unconfirmed(_))) {
            let _ = self.cancel_upload(&upload_id); // best effort; keep the original error
        }
        if let Some(cb) = opts.on_session_end.as_mut() {
            cb(&upload_id);
        }
        outcome
    }

    fn send_chunks(
        &self,
        upload_id: &str,
        file: &mut File,
        file_path: &Path,
        total_chunks: u64,
        chunk_size: u64,
        opts: &mut UploadRomOptions<'_>,
    ) -> Result<()> {
        let mut buf = Vec::new();
        for index in 0..total_chunks {
            if opts.cancel.is_some_and(CancelToken::is_cancelled) {
                return Err(Error::Cancelled);
            }
            buf.clear();
            file.by_ref()
                .take(chunk_size)
                .read_to_end(&mut buf)
                .map_err(|e| Error::io(file_path, e))?;
            let mut req = self
                .agent
                .put(&self.url(&format!("/api/roms/upload/{upload_id}")))
                .header("x-chunk-index", index.to_string().as_str());
            if let Some(h) = self.auth_header() {
                req = req.header("Authorization", h.as_str());
            }
            let mut resp = req.send(&buf[..]).map_err(net)?;
            check_status(&mut resp)?;
            if let Some(cb) = opts.progress.as_mut() {
                cb(buf.len() as u64);
            }
        }
        Ok(())
    }

    /// POST /api/roms/upload/{id}/cancel. Returns the failure (network or HTTP >= 400) so callers can decide.
    pub fn cancel_upload(&self, upload_id: &str) -> Result<()> {
        let mut req = self
            .agent
            .post(&self.url(&format!("/api/roms/upload/{upload_id}/cancel")));
        if let Some(h) = self.auth_header() {
            req = req.header("Authorization", h.as_str());
        }
        let mut resp = req.send_empty().map_err(net)?;
        check_status(&mut resp)
    }
}

fn scope_error(scope: &str) -> Error {
    Error::InsufficientScope {
        scope: scope.to_string(),
    }
}

fn net(err: ureq::Error) -> Error {
    match err {
        ureq::Error::StatusCode(status) => Error::Http {
            status,
            body: String::new(),
        },
        other => Error::Network(other.to_string()),
    }
}

fn read_text(resp: &mut ureq::http::Response<ureq::Body>) -> String {
    resp.body_mut()
        .with_config()
        .limit(1 << 20)
        .read_to_string()
        .unwrap_or_default()
}

fn read_json<T: serde::de::DeserializeOwned>(resp: &mut ureq::http::Response<ureq::Body>) -> Result<T> {
    let text = resp
        .body_mut()
        .with_config()
        .limit(64 << 20)
        .read_to_string()
        .map_err(net)?;
    Ok(serde_json::from_str(&text)?)
}

/// 403 -> `InsufficientScope`, other >= 400 -> `Http`.
fn check(resp: &mut ureq::http::Response<ureq::Body>, scope: &str) -> Result<()> {
    if resp.status().as_u16() == 403 {
        return Err(scope_error(scope));
    }
    check_status(resp)
}

fn check_status(resp: &mut ureq::http::Response<ureq::Body>) -> Result<()> {
    let status = resp.status().as_u16();
    if status >= 400 {
        let body = read_text(resp);
        return Err(Error::Http {
            status,
            body: body.chars().take(200).collect(),
        });
    }
    Ok(())
}
