//! Saves and states endpoints of `RommClient` (port of `list_saves`, `upload_save`, `download_save_content`, and the state twins).
//! Same `impl RommClient` split as `romm_content.rs`; helpers `send_get`, `url`, `auth_header`, `agent` are `pub(crate)`.
use crate::error::Result;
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

impl RommClient {
    /// GET /api/saves?rom_id=
    pub fn list_saves(&self, _rom_id: i64) -> Result<Vec<RemoteFile>> {
        todo!("saves-client: list_saves")
    }
    /// GET /api/states?rom_id=
    pub fn list_states(&self, _rom_id: i64) -> Result<Vec<RemoteFile>> {
        todo!("saves-client: list_states")
    }
    /// POST /api/saves?rom_id=&emulator= (emulator omitted when `None`/empty), multipart field `saveFile`, type application/octet-stream.
    pub fn upload_save(&self, _rom_id: i64, _emulator: Option<&str>, _file_name: &str, _data: &[u8]) -> Result<()> {
        todo!("saves-client: upload_save")
    }
    /// Same as `upload_save` for POST /api/states, multipart field `stateFile`.
    pub fn upload_state(&self, _rom_id: i64, _emulator: Option<&str>, _file_name: &str, _data: &[u8]) -> Result<()> {
        todo!("saves-client: upload_state")
    }
    /// GET /api/saves/{id}/content. 404 -> `Error::Http{status:404,..}` (pull counts it as `missing`).
    pub fn download_save_content(&self, _save_id: i64) -> Result<Vec<u8>> {
        todo!("saves-client: download_save_content")
    }
    /// GET /api/states/{id}/content.
    pub fn download_state_content(&self, _state_id: i64) -> Result<Vec<u8>> {
        todo!("saves-client: download_state_content")
    }
}
