//! Saves and states endpoints of `RommClient` (port of `list_saves`, `upload_save`, `download_save_content`, and the state twins).
//! Same `impl RommClient` split as `romm_content.rs`; helpers `send_get`, `url`, `auth_header`, `agent` are `pub(crate)`.
use std::io::Write;

use serde::Deserialize;

use crate::error::{Error, Result};
use crate::romm_client::RommClient;

/// One row of `GET /api/saves?rom_id=` or `/api/states?rom_id=`.
#[derive(Debug, Clone, PartialEq)]
pub struct RemoteFile {
    pub id: i64,
    pub file_name: String,
    /// RetroArch core folder, may be absent.
    pub emulator: Option<String>,
    /// ISO timestamp as sent by RomM.
    pub updated_at: Option<String>,
}

/// Wire shape of one list row. Optional keys mirror the Python `.get(...)` lookups.
#[derive(Deserialize)]
struct RawRemote {
    id: i64,
    file_name: String,
    emulator: Option<String>,
    updated_at: Option<String>,
}

impl From<RawRemote> for RemoteFile {
    fn from(raw: RawRemote) -> RemoteFile {
        RemoteFile {
            id: raw.id,
            file_name: raw.file_name,
            emulator: raw.emulator,
            updated_at: raw.updated_at,
        }
    }
}

/// Body cap for one save or state file. Saves are small; states can be a few MiB.
const FILE_BODY_LIMIT: u64 = 256 << 20;
/// Fixed multipart boundary. Only used for save/state uploads, never inside file content.
const BOUNDARY: &str = "----romhop-saves-boundary-8f1c2a7e";

impl RommClient {
    /// GET /api/saves?rom_id=
    pub fn list_saves(&self, rom_id: i64) -> Result<Vec<RemoteFile>> {
        self.list_files("/api/saves", rom_id)
    }
    /// GET /api/states?rom_id=
    pub fn list_states(&self, rom_id: i64) -> Result<Vec<RemoteFile>> {
        self.list_files("/api/states", rom_id)
    }
    /// POST /api/saves?rom_id=&emulator= (emulator omitted when `None`/empty), multipart field `saveFile`, type application/octet-stream.
    pub fn upload_save(
        &self,
        rom_id: i64,
        emulator: Option<&str>,
        file_name: &str,
        data: &[u8],
    ) -> Result<()> {
        self.upload_file("/api/saves", "saveFile", rom_id, emulator, file_name, data)
    }
    /// Same as `upload_save` for POST /api/states, multipart field `stateFile`.
    pub fn upload_state(
        &self,
        rom_id: i64,
        emulator: Option<&str>,
        file_name: &str,
        data: &[u8],
    ) -> Result<()> {
        self.upload_file(
            "/api/states",
            "stateFile",
            rom_id,
            emulator,
            file_name,
            data,
        )
    }
    /// GET /api/saves/{id}/content. 404 -> `Error::Http{status:404,..}` (pull counts it as `missing`).
    pub fn download_save_content(&self, save_id: i64) -> Result<Vec<u8>> {
        self.download_bytes(&format!("/api/saves/{save_id}/content"))
    }
    /// GET /api/states/{id}/content.
    pub fn download_state_content(&self, state_id: i64) -> Result<Vec<u8>> {
        self.download_bytes(&format!("/api/states/{state_id}/content"))
    }

    fn list_files(&self, path: &str, rom_id: i64) -> Result<Vec<RemoteFile>> {
        let rom = rom_id.to_string();
        let mut resp = self.send_get(path, &[("rom_id", rom.as_str())])?;
        let text = resp
            .body_mut()
            .with_config()
            .limit(FILE_BODY_LIMIT)
            .read_to_string()
            .map_err(transport)?;
        let rows: Vec<RawRemote> = serde_json::from_str(&text)?;
        Ok(rows.into_iter().map(RemoteFile::from).collect())
    }

    fn download_bytes(&self, path: &str) -> Result<Vec<u8>> {
        let resp = self.send_get(path, &[])?;
        resp.into_body()
            .into_with_config()
            .limit(FILE_BODY_LIMIT)
            .read_to_vec()
            .map_err(transport)
    }

    /// Multipart POST with one file part. `emulator` goes in the query only when non-empty.
    fn upload_file(
        &self,
        path: &str,
        field: &str,
        rom_id: i64,
        emulator: Option<&str>,
        file_name: &str,
        data: &[u8],
    ) -> Result<()> {
        let rom = rom_id.to_string();
        let mut query = vec![("rom_id", rom.as_str())];
        if let Some(emu) = emulator.filter(|e| !e.is_empty()) {
            query.push(("emulator", emu));
        }

        // httpx escapes `"` in the filename too; keep the same quoting.
        let quoted_name = file_name.replace('"', "%22");
        let mut body = Vec::with_capacity(data.len() + 256);
        write!(
            body,
            "--{BOUNDARY}\r\nContent-Disposition: form-data; name=\"{field}\"; filename=\"{quoted_name}\"\r\nContent-Type: application/octet-stream\r\n\r\n"
        )
        .expect("write to Vec cannot fail");
        body.extend_from_slice(data);
        write!(body, "\r\n--{BOUNDARY}--\r\n").expect("write to Vec cannot fail");

        let mut req = self.agent.post(&self.url(path));
        for (key, value) in &query {
            req = req.query(*key, *value);
        }
        if let Some(header) = self.auth_header() {
            req = req.header("Authorization", header.as_str());
        }
        let content_type = format!("multipart/form-data; boundary={BOUNDARY}");
        let mut resp = req
            .header("Content-Type", content_type.as_str())
            .send(&body[..])
            .map_err(transport)?;
        let status = resp.status().as_u16();
        if status >= 400 {
            let snippet = resp
                .body_mut()
                .with_config()
                .limit(4096)
                .read_to_string()
                .unwrap_or_default();
            return Err(Error::Http {
                status,
                body: snippet.chars().take(200).collect(),
            });
        }
        Ok(())
    }
}

fn transport(err: ureq::Error) -> Error {
    Error::Network(err.to_string())
}
