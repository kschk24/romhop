//! Port of `romm_client.py` (list/ping/platforms). Sync, `ureq` 3. Content streaming lives in `romm_content.rs`.
use crate::error::Result;
use crate::model::Rom;

pub struct RommClient {
    pub(crate) agent: ureq::Agent,
    pub(crate) base_url: String,
    pub(crate) token: String,
}

impl RommClient {
    /// Agent does NOT turn HTTP status into errors (`http_status_as_error(false)`): callers map status to `Error::Http`.
    /// Trailing `/` of `base_url` is trimmed. Empty `token` sends no Authorization header.
    pub fn new(base_url: &str, token: &str) -> Self {
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .http_status_as_error(false)
            .timeout_global(Some(std::time::Duration::from_secs(60)))
            .build()
            .into();
        RommClient { agent, base_url: base_url.trim_end_matches('/').to_string(), token: token.to_string() }
    }
    pub fn set_token(&mut self, token: &str) {
        self.token = token.to_string();
    }
    /// `base_url + path`.
    pub(crate) fn url(&self, path: &str) -> String {
        format!("{}{}", self.base_url, path)
    }
    /// `Some("Bearer <token>")` when a token is set.
    pub(crate) fn auth_header(&self) -> Option<String> {
        (!self.token.is_empty()).then(|| format!("Bearer {}", self.token))
    }

    /// GET /api/roms?limit=1&offset=0; any HTTP error -> Err.
    pub fn ping(&self) -> Result<()> { todo!("romm-client") }
    /// Paginated GET /api/roms (<=100 per page, raise ureq body cap above 10 MiB for JSON), optional `search_term`.
    pub fn list_roms(&self, search_term: Option<&str>) -> Result<Vec<Rom>> { todo!("romm-client") }
    /// GET /api/platforms (needs scope platforms.read; 403 -> Err(Http)).
    pub fn list_platforms(&self) -> Result<Vec<serde_json::Value>> { todo!("romm-client") }
}
