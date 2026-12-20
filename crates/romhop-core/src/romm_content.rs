use crate::error::Result;
use crate::model::RomStream;
use crate::romm_client::RommClient;

impl RommClient {
    /// GET /api/roms/{rom_id}/content/{percent-encoded out_name}; streamed, no body-size cap.
    pub fn stream_rom_content(&self, rom_id: i64, out_name: &str) -> Result<RomStream> { todo!("romm-content") }
    /// GET a relative cover url, whole body (raise the cap for images).
    pub fn download_cover(&self, url_cover: &str) -> Result<Vec<u8>> { todo!("romm-content") }
}
