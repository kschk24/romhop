//! Port of `romm_client.py` (list/ping/platforms). Sync, `ureq` 3. Content streaming lives in `romm_content.rs`.
use crate::error::Result;
use crate::model::Rom;

pub struct RommClient {
    pub(crate) agent: ureq::Agent,
    pub(crate) base_url: String,
    pub(crate) token: String,
}

impl RommClient {
    /// Trailing `/` of `base_url` is trimmed. Empty `token` sends no Authorization header.
    pub fn new(base_url: &str, token: &str) -> Self { todo!("seam: client ctor") }
    pub fn set_token(&mut self, token: &str) { todo!("seam: client ctor") }
    /// `base_url + path`.
    pub(crate) fn url(&self, path: &str) -> String { todo!("seam: client ctor") }
    /// `Some("Bearer <token>")` when a token is set.
    pub(crate) fn auth_header(&self) -> Option<String> { todo!("seam: client ctor") }

    /// GET /api/roms?limit=1&offset=0; any HTTP error -> Err.
    pub fn ping(&self) -> Result<()> { todo!("romm-client") }
    /// Paginated GET /api/roms (<=100 per page, raise ureq body cap above 10 MiB for JSON), optional `search_term`.
    pub fn list_roms(&self, search_term: Option<&str>) -> Result<Vec<Rom>> { todo!("romm-client") }
    /// GET /api/platforms (needs scope platforms.read; 403 -> Err(Http)).
    pub fn list_platforms(&self) -> Result<Vec<serde_json::Value>> { todo!("romm-client") }
}
